import AppKit
import SwiftUI

/// The Preview beside the Results: what the Result it is about holds, its
/// name, and for an app, file or folder its details (ADR 0012); for a clipboard
/// entry, what was copied, and from where (ADR 0016); for a Quicklink, its full
/// address, never the page (ADR 0019); for a Snippet, its whole text (ADR 0021). It only draws; it takes no
/// clicks and no keys, though a text scrolls under the pointer. It alone watches the loader, so that a
/// picture arriving never draws the Results again.
struct PreviewView: View {
    static let padding = Tokens.Panel.previewPadding
    static let iconSide = Tokens.Panel.previewIcon
    static let symbolSide = Tokens.Panel.previewSymbol
    /// The most lines a Quicklink's address takes: about 350 characters.
    static let addressLines = 8

    /// The Result its row shows as selected, which the loader follows a frame later.
    let selected: SearchResult
    @ObservedObject var loader: PreviewLoader
    let icons: IconProvider
    /// Counts the pictures made of copied files, to draw one once it is ready.
    @State private var picturesMade = 0

    private var result: SearchResult { Self.drawn(loader.loaded, whileSelected: selected) }

    /// The Result to draw: the one loaded until the loader follows the
    /// selection, so that the frame of a key draws nothing of the Preview anew.
    static func drawn(
        _ loaded: PreviewLoader.Loaded?, whileSelected selected: SearchResult
    ) -> SearchResult {
        guard let loaded, !loaded.result.isSame(as: selected) else { return selected }
        return loaded.result
    }

    /// What `loaded` gives to draw for `result`, if it was loaded for it.
    static func content(
        _ loaded: PreviewLoader.Loaded?, for result: SearchResult
    ) -> PreviewLoader.Content {
        if let loaded, loaded.result.isSame(as: result) { return loaded.content }
        return PreviewLoader.first(for: result)
    }

    /// Whether `result` has details to read: an app, file or folder, and not a
    /// notice that names one that is gone.
    nonisolated static func isFile(_ result: SearchResult) -> Bool {
        [.app, .file, .folder].contains(result.kind) && result.isChoosable
    }

    /// Its name, in the words of its row.
    static func name(of result: SearchResult) -> String {
        ResultRows.title(of: result, question: nil).text
    }

    /// The lines under the name: the type, an image's pixels and the size, then when it last changed.
    static func details(_ read: PreviewLoader.Read, for result: SearchResult) -> [String] {
        // Only what was copied is known to have been there.
        if result.kind == .clipboard, read.preview.isGone { return ["File no longer there"] }
        // An app can be a link, as Safari is, which Finder calls an alias.
        let type = read.type.map { result.kind == .app ? "Application" : $0 }
        let size = read.preview.size.map { Int64(clamping: $0).formatted(.byteCount(style: .file)) }
        let pixels = read.pixels.map { "\(Int($0.width)) × \(Int($0.height))" }
        let first = [type, pixels, size].compactMap { $0 }.joined(separator: " · ")
        let changed = read.preview.modified.map {
            "Changed " + $0.formatted(date: .abbreviated, time: .shortened)
        }
        return [first, changed ?? ""].filter { !$0.isEmpty }
    }

    /// Where a clipboard entry was copied from, if known, and how long before
    /// `now`: "Copied from Notes · 1 min ago".
    static func origin(of entry: ClipboardDetails, now: Date) -> String {
        let ago = SearchView.timeAgo(entry.copiedAt, now: now)
        return entry.sourceApp.map { "Copied from \($0) · \(ago)" } ?? "Copied \(ago)"
    }

    /// The lines under the heading, and how many keep their room while they are
    /// read, so that what is above them does not move.
    static func lines(
        _ loaded: PreviewLoader.Loaded?, for result: SearchResult, now: Date = Date()
    ) -> (lines: [String], room: Int) {
        if result.kind == .quicklink { return ([result.locator], 1) }
        let details = loaded?.details.map { Self.details($0, for: result) } ?? []
        guard let entry = result.clipboard else { return (details, isFile(result) ? 2 : 0) }
        let lines = details + [origin(of: entry, now: now)]
        return (lines, lines.count)
    }

    /// What VoiceOver reads after the name: the lines, and a colour each way it
    /// is written.
    static func spoken(
        _ content: PreviewLoader.Content, heading: String?, lines: [String]
    ) -> String {
        var parts = [heading].compactMap { $0 }
        if case .colour(let colour) = content {
            parts += ColourNotation.allCases.map { $0.text(of: colour) }
        }
        return (parts + lines).joined(separator: ", ")
    }

    var body: some View {
        let result = self.result
        let loaded = loader.loaded
        let content = Self.content(loaded, for: result)
        let (details, room) = Self.lines(loaded, for: result)
        let heading = result.clipboard == nil ? Self.name(of: result) : loaded?.heading
        let scrolls = if case .text = content { true } else { false }
        VStack(alignment: .leading, spacing: Tokens.Panel.lineGap) {
            large(content)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .padding(.bottom, Tokens.Panel.previewGap - Tokens.Panel.lineGap)
            // A name is the same size wherever it is shown (rule T1).
            HStack(alignment: .firstTextBaseline, spacing: Tokens.Panel.previewGap) {
                Text(heading ?? " ")
                    .font(
                        .system(size: Tokens.Font.body, weight: Font.Weight(Tokens.Weight.emphasis))
                    )
                    .lineLimit(2)
                    .truncationMode(.middle)
                if scrolls, loader.hasMoreToRead {
                    Spacer(minLength: 0)
                    line("⌥↓ Scroll").fixedSize()
                }
            }
            ForEach(0..<room, id: \.self) { index in
                line(
                    index < details.count ? details[index] : " ",
                    most: result.kind == .quicklink ? Self.addressLines : 1)
            }
        }
        .padding(Self.padding)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .overlay(alignment: .leading) {
            Rectangle()
                .fill(Color(nsColor: .separatorColor))
                .frame(width: SearchView.separatorHeight)
        }
        .allowsHitTesting(scrolls)
        .onReceive(NotificationCenter.default.publisher(for: ClipboardPictures.made)) { _ in
            picturesMade += 1
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Preview of \(Self.name(of: result))")
        .accessibilityValue(
            Self.spoken(
                content, heading: result.clipboard == nil ? nil : heading, lines: details))
    }

    /// `text` in secondary, on at most `most` lines.
    private func line(_ text: String, most: Int = 1) -> some View {
        Text(text)
            .font(.system(size: Tokens.Font.secondary))
            .foregroundStyle(Legibility.secondary)
            .lineLimit(most)
            .fixedSize(horizontal: false, vertical: true)
    }

    @ViewBuilder private func large(_ content: PreviewLoader.Content) -> some View {
        switch content {
        case .nothingYet: Color.clear
        case .icon: icon
        case .picture(let picture):
            // Never larger than it was made.
            Image(nsImage: picture)
                .resizable()
                .interpolation(.high)
                .scaledToFit()
                .frame(maxWidth: picture.size.width, maxHeight: picture.size.height)
        case .text(let text):
            LongTextView(text: text, loader: loader)
                .mask {
                    VStack(spacing: 0) {
                        Rectangle()
                        LinearGradient(
                            colors: [.black, loader.hasMoreToRead ? .clear : .black],
                            startPoint: .top, endPoint: .bottom
                        )
                        .frame(height: Tokens.Panel.previewFade)
                    }
                }
        case .colour(let colour): swatch(colour)
        }
    }

    /// A copied colour, as large as there is room for, over each way it is written.
    private func swatch(_ colour: UInt32) -> some View {
        VStack(alignment: .leading, spacing: Tokens.Panel.previewGap) {
            RoundedRectangle(cornerRadius: Tokens.Radius.control)
                .fill(Color(nsColor: NSColor(rgba: colour)))
                .strokeBorder(Legibility.secondary, lineWidth: Tokens.Panel.edge)
            Grid(
                alignment: .leadingFirstTextBaseline, horizontalSpacing: Tokens.Panel.previewGap,
                verticalSpacing: Tokens.Panel.previewGap / 2
            ) {
                ForEach(ColourNotation.allCases, id: \.self) { notation in
                    GridRow {
                        line(notation.label)
                        Text(notation.text(of: colour))
                            .font(.system(size: Tokens.Font.secondary, design: .monospaced))
                            .lineLimit(1)
                            .minimumScaleFactor(0.8)
                    }
                }
            }
        }
    }

    /// The icon or symbol of its row, large.
    @ViewBuilder private var icon: some View {
        switch ResultRows.icon(of: result) {
        case .workspace: picture(icons.icon(for: result))
        case .clipboard(let entry, let fallback):
            // Read so that a picture made later is drawn.
            let _ = picturesMade
            if let image = entry.flatMap(icons.clipboardIcon(for:)) {
                picture(image)
            } else {
                symbol(fallback)
            }
        case .swatch(let colour):
            let square = RoundedRectangle(cornerRadius: Tokens.Radius.control)
            square.fill(Color(nsColor: NSColor(rgba: colour)))
                .strokeBorder(Legibility.secondary, lineWidth: Tokens.Panel.edge)
                .frame(width: Self.symbolSide, height: Self.symbolSide)
        case .answerSymbol: symbol(ResultRows.answerSymbol)
        case .suggestionSymbol: symbol(ResultRows.suggestionSymbol)
        case .symbol(let name): symbol(name)
        }
    }

    private func picture(_ image: NSImage) -> some View {
        Image(nsImage: image)
            .resizable()
            .interpolation(.high)
            .scaledToFit()
            .frame(width: Self.iconSide, height: Self.iconSide)
    }

    private func symbol(_ name: String) -> some View {
        Image(systemName: name)
            .resizable()
            .scaledToFit()
            .frame(width: Self.symbolSide, height: Self.symbolSide)
            .foregroundStyle(Legibility.secondary)
    }
}

extension PreviewView: Equatable {
    /// Whether both draw the same, so that a key which only moves the selection
    /// does not work out again what is drawn. SwiftUI cannot tell by itself, as
    /// `icons` holds closures. What the loader loads is drawn all the same.
    nonisolated static func == (one: PreviewView, other: PreviewView) -> Bool {
        MainActor.assumeIsolated { one.loader === other.loader && one.result == other.result }
    }
}
