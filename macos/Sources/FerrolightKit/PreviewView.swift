import AppKit
import SwiftUI

/// The Preview beside the Results: what the Result it is about holds, its
/// name, and for an app, file or folder its details (ADR 0012). It only draws;
/// it takes no clicks and no keys. It alone watches the loader, so that a
/// picture arriving never draws the Results again.
struct PreviewView: View {
    static let padding = Tokens.Panel.previewPadding
    static let iconSide = Tokens.Panel.previewIcon
    static let symbolSide = Tokens.Panel.previewSymbol

    let result: SearchResult
    @ObservedObject var loader: PreviewLoader
    let icons: IconProvider
    /// Counts the pictures made of copied files, to draw one once it is ready.
    @State private var picturesMade = 0

    /// What `loaded` gives to draw for `result`, if it was loaded for it.
    static func content(
        _ loaded: PreviewLoader.Loaded?, for result: SearchResult
    ) -> PreviewLoader.Content {
        if let loaded, loaded.result.isSame(as: result) { return loaded.content }
        return isFile(result) ? .nothingYet : .icon
    }

    /// Whether `result` has details to read: an app, file or folder.
    static func isFile(_ result: SearchResult) -> Bool {
        [.app, .file, .folder].contains(result.kind)
    }

    /// Its name, in the words of its row.
    static func name(of result: SearchResult) -> String {
        ResultRows.title(of: result, question: nil).text
    }

    /// The lines under the name: the type and size, then when it last changed.
    static func details(_ read: PreviewLoader.Read, for result: SearchResult) -> [String] {
        // An app can be a link, as Safari is, which Finder calls an alias.
        let type = read.type.map { result.kind == .app ? "Application" : $0 }
        let size = read.preview.size.map { Int64(clamping: $0).formatted(.byteCount(style: .file)) }
        let first = [type, size].compactMap { $0 }.joined(separator: " · ")
        let changed = read.preview.modified.map {
            "Changed " + $0.formatted(date: .abbreviated, time: .shortened)
        }
        return [first, changed ?? ""].filter { !$0.isEmpty }
    }

    var body: some View {
        let loaded = loader.loaded.flatMap { $0.result.isSame(as: result) ? $0 : nil }
        let details = loaded?.details.map { Self.details($0, for: result) } ?? []
        VStack(alignment: .leading, spacing: Tokens.Panel.lineGap) {
            large(Self.content(loaded, for: result))
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .padding(.bottom, Tokens.Panel.previewGap - Tokens.Panel.lineGap)
            // A name is the same size wherever it is shown (rule T1).
            Text(Self.name(of: result))
                .font(.system(size: Tokens.Font.body, weight: Font.Weight(Tokens.Weight.emphasis)))
                .lineLimit(2)
                .truncationMode(.middle)
            if Self.isFile(result) {
                // Both lines keep their room while they are read, so that what
                // is above them does not move.
                ForEach(0..<2, id: \.self) { line in
                    Text(line < details.count ? details[line] : " ")
                        .font(.system(size: Tokens.Font.secondary))
                        .foregroundStyle(Legibility.secondary)
                        .lineLimit(1)
                }
            }
        }
        .padding(Self.padding)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .overlay(alignment: .leading) {
            Rectangle()
                .fill(Color(nsColor: .separatorColor))
                .frame(width: SearchView.separatorHeight)
        }
        .allowsHitTesting(false)
        .onReceive(NotificationCenter.default.publisher(for: ClipboardPictures.made)) { _ in
            picturesMade += 1
        }
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Preview of \(Self.name(of: result))")
        .accessibilityValue(details.joined(separator: ", "))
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
            Text(text)
                .font(.system(size: Tokens.Font.secondary, design: .monospaced))
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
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
