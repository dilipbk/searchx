import AppKit
import Combine
import ImageIO
import QuickLookThumbnailing
import UniformTypeIdentifiers
import os

/// A text shown in the Preview and scrolled in place: a copied one, the names
/// of several copied files, one on each line, or the start of a file.
public final class LongText: Equatable, Sendable {
    let text: String
    let isFixedWidth: Bool
    /// The parts of it drawn in the colours of code, in order.
    let code: [Core.CodePart]

    init(_ text: String, isFixedWidth: Bool, code: [Core.CodePart] = []) {
        self.text = text
        self.isFixedWidth = isFixedWidth
        self.code = code
    }

    public static func == (first: LongText, second: LongText) -> Bool {
        first === second
            || (first.isFixedWidth == second.isFixedWidth && first.text == second.text
                && first.code == second.code)
    }

    /// The parts of `code` in `range` of the text, each cut to it and counted
    /// from its start.
    static func parts(of code: [Core.CodePart], in range: NSRange) -> [Core.CodePart] {
        // The first that ends after the range starts, looked for by halves.
        var (low, high) = (0, code.count)
        while low < high {
            let middle = (low + high) / 2
            if code[middle].range.upperBound <= range.location {
                low = middle + 1
            } else {
                high = middle
            }
        }
        return code[low...].prefix { $0.range.location < range.upperBound }.map { part in
            let cut = NSIntersectionRange(part.range, range)
            return Core.CodePart(
                kind: part.kind,
                range: NSRange(location: cut.location - range.location, length: cut.length))
        }
    }

    /// The most characters laid out at once: a few times what fits, and little
    /// enough to lay out within a keystroke.
    static let mostOfAPiece = 2_000

    /// The next piece of `text` from `start`, at most `mostOfAPiece` long, and
    /// where the one after it starts. It ends with a line, or else after a word,
    /// so that a piece is laid out without the ones before it.
    static func piece(of text: String, from start: String.Index) -> (Substring, String.Index) {
        guard
            let limit = text.unicodeScalars.index(
                start, offsetBy: mostOfAPiece, limitedBy: text.endIndex), limit < text.endIndex
        else { return (text[start...], text.endIndex) }
        let most = text[start..<limit]
        if let line = most.lastIndex(where: \.isNewline) {
            return (most[..<line], text.index(after: line))
        }
        let end = most.lastIndex(where: \.isWhitespace).map(text.index(after:)) ?? limit
        // A line that ends just where the piece does is not begun again by its line break.
        return (text[start..<end], text[end].isNewline ? text.index(after: end) : end)
    }
}

/// Loads what the Preview shows of the Result it is about (ADR 0012, ADR 0016):
/// the core says which of text, a picture and an icon that is and reads the
/// text, and Quick Look makes the picture; what a clipboard entry holds is asked
/// of the core. Nothing is read on the main thread, a picture for a Result no
/// longer shown is cancelled, and everything is forgotten when the panel hides.
@MainActor
public final class PreviewLoader: ObservableObject {
    /// What fills the large part of the Preview.
    public enum Content: Equatable {
        /// Left empty for a moment, so that a quick picture does not flash the
        /// icon first.
        case nothingYet
        /// The Result's icon or symbol.
        case icon
        case picture(NSImage)
        /// A text, scrolled in place.
        case text(LongText)
        /// A copied colour, as `0xRRGGBBAA`.
        case colour(UInt32)
    }

    /// What was read of an app, file or folder.
    public struct Read: Sendable {
        public let preview: Core.Preview
        /// What Finder calls its type, such as "PDF document"; nil if it is gone.
        public let type: String?
        /// How large an image is, in pixels, as it is turned to be seen; nil
        /// for anything else.
        public let pixels: CGSize?

        public init(preview: Core.Preview, type: String?, pixels: CGSize? = nil) {
            self.preview = preview
            self.type = type
            self.pixels = pixels
        }
    }

    /// What is loaded, and for which Result.
    public struct Loaded {
        public let result: SearchResult
        public fileprivate(set) var content: Content
        /// Nil until it is read, and for a Result that is no file.
        public fileprivate(set) var details: Read?
        /// For a clipboard entry, what it is in a line, such as
        /// "Text · 1,284 characters"; nil until it is read.
        public fileprivate(set) var heading: String?
    }

    /// Makes a picture of the file at a path that fits a size in points, at a
    /// scale; nil if there is none.
    public typealias PictureMaker = (String, CGSize, CGFloat) async -> NSImage?

    /// The room for the picture, in points.
    nonisolated static let pictureBox = CGSize(width: 308, height: 264)

    @Published public private(set) var loaded: Loaded?
    /// Whether there is more of the text shown below what is seen.
    @Published var hasMoreToRead = false
    /// The text drawn, which Option-Down and Option-Up scroll.
    weak var scroller: LongTextScroller?

    private let model: SearchModel
    private let read: @Sendable (String) -> Read
    private let picture: PictureMaker
    private let iconAfter: Duration
    private let giveUpAfter: Duration
    private var changes: AnyCancellable?
    private var isUpdateDue = false
    /// Whether the panel is showing.
    private var isShowing = false
    /// What loads the Result shown; all cancelled when it is no longer shown.
    private var tasks: [Task<Void, Never>] = []
    /// One read at a time: a disk that never answers holds one thread, not one
    /// for every file the arrow keys pass.
    private let queue = DispatchQueue(
        label: "io.github.dilipbk.ferrolight.preview", qos: .userInitiated)
    /// Clipboard entries are read apart, so that a copied file on a disk that
    /// never answers holds up no text.
    private let copies = DispatchQueue(
        label: "io.github.dilipbk.ferrolight.preview-copies", qos: .userInitiated)
    /// The number of the newest load: a read for an older one is skipped.
    private let newest = OSAllocatedUnfairLock(initialState: 0)

    /// A loader following `model`, reading files with `read`, on a thread of
    /// its own, and making pictures with `picture`.
    public init(
        model: SearchModel,
        read: @escaping @Sendable (String) -> Read = { PreviewLoader.readFromDisk($0) },
        picture: @escaping PictureMaker = PreviewLoader.quickLookPicture,
        iconAfter: Duration = .milliseconds(100), giveUpAfter: Duration = .seconds(2)
    ) {
        self.model = model
        self.read = read
        self.picture = picture
        self.iconAfter = iconAfter
        self.giveUpAfter = giveUpAfter
        // Announced before each change lands, and often several at once.
        changes = model.objectWillChange.sink { [weak self] in self?.updateSoon() }
    }

    /// The panel is showing: loads what its Preview shows, now and as the
    /// selection moves.
    public func begin() {
        isShowing = true
        update()
    }

    /// The panel is hidden: forgets everything read, and stops reading.
    public func forget() {
        isShowing = false
        update()
    }

    /// Follows the model once the frame of the key that changed it is ready, so
    /// that no key waits for the Preview to be drawn.
    private func updateSoon() {
        guard isShowing, !isUpdateDue else { return }
        isUpdateDue = true
        RunLoop.whenFrameReady { [weak self] _ in
            // A turn of its own: this one's frame has been handed over.
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    self?.isUpdateDue = false
                    self?.update()
                }
            }
        }
    }

    private func update() {
        let result = isShowing ? model.previewedResult : nil
        if let result, let loaded, loaded.result.isSame(as: result) { return }
        tasks.forEach { $0.cancel() }
        tasks = []
        let load = newest.withLock {
            $0 += 1
            return $0
        }
        guard let result else {
            if loaded != nil { loaded = nil }
            return
        }
        let first = Self.first(for: result)
        let isColour = if case .colour = first { true } else { false }
        loaded = Loaded(result: result, content: first, heading: isColour ? "Color" : nil)
        if first == .nothingYet {
            after(iconAfter) { [weak self] in
                if self?.loaded?.content == .nothingYet { self?.loaded?.content = .icon }
            }
        }
        if isColour { return }
        if result.kind == .snippet, result.isChoosable {
            // In memory already. `{clipboard}` stays as written: it is read only to paste.
            if let filled = model.core.fillSnippet(named: result.locator, with: SnippetFilling()) {
                loaded?.content = .text(LongText(filled.text, isFixedWidth: false))
            }
            return
        }
        if let entry = result.clipboard {
            tasks.append(Task { [weak self] in await self?.read(entry, load: load) })
        } else if PreviewView.isFile(result) {
            tasks.append(Task { [weak self] in await self?.read(result.locator, load: load) })
        }
    }

    /// What is shown of `result` before anything of it is read: a colour, which
    /// its row holds; the small picture of an image; nothing for what is read
    /// in a moment; and the icon of every other Result.
    static func first(for result: SearchResult) -> Content {
        if let entry = result.clipboard {
            if case .colour(let colour) = entry.type { return .colour(colour) }
            return entry.content == .image ? .icon : .nothingYet
        }
        let isSnippet = result.kind == .snippet && result.isChoosable
        return PreviewView.isFile(result) || isSnippet ? .nothingYet : .icon
    }

    /// Scrolls the text shown by a page, down or up; false when none is
    /// shown or all of it is seen.
    func scroll(down: Bool) -> Bool {
        guard case .text? = loaded?.content else { return false }
        return scroller?.scrollPage(down: down) ?? false
    }

    /// Runs `act` after `time`, unless another Result is shown by then.
    private func after(_ time: Duration, _ act: @escaping @MainActor () -> Void) {
        tasks.append(
            Task {
                try? await Task.sleep(for: time)
                if !Task.isCancelled { act() }
            })
    }

    /// What `work` gives on `queue`; nil if another Result is shown by the time
    /// it is its turn.
    private func on<Found>(
        _ queue: DispatchQueue, load: Int, _ work: @escaping @Sendable () -> Found?
    ) async -> Found? {
        await withCheckedContinuation { (done: CheckedContinuation<Found?, Never>) in
            queue.async { [newest] in
                let isNewest = newest.withLock { $0 == load }
                done.resume(returning: isNewest ? work() : nil)
            }
        }
    }

    /// What a clipboard entry was found to hold.
    private struct Copy {
        var heading: String
        /// What to show; nil to leave what is shown.
        var content: Content?
        /// The one file, folder or app it holds, whose Preview is shown.
        var path: String?
    }

    private func read(_ entry: ClipboardDetails, load: Int) async {
        let scale = Self.screenScale
        let found = await on(copies, load: load) { [core = model.core] in
            core.clipboardEntry(entry.entryID).map {
                Self.copy($0.content, type: entry.type, scale: scale)
            }
        }
        guard !Task.isCancelled, let found, var shown = loaded else { return }
        shown.heading = found.heading
        if let content = found.content { shown.content = content }
        loaded = shown
        if let path = found.path { await read(path, load: load) }
    }

    /// What is shown of `content`, whose type is `type`, on a screen of `scale`.
    nonisolated private static func copy(
        _ content: ClipboardContent, type: ClipboardEntryType, scale: CGFloat
    ) -> Copy {
        switch content {
        case .text(let text), .richText(let text, _, _):
            let count = text.count
            return Copy(
                heading: "\(name(ofText: type)) · \(count.formatted()) "
                    + (count == 1 ? "character" : "characters"),
                content: .text(
                    LongText(
                        text, isFixedWidth: type == .code,
                        code: type == .code ? Core.codeParts(of: text, path: nil) : [])))
        case .image(let data, _, let width, let height):
            let size = Int64(data.count).formatted(.byteCount(style: .file))
            let pixels = width > 0 && height > 0 ? ["\(width) × \(height)"] : []
            let side = max(pictureBox.width, pictureBox.height) * scale
            return Copy(
                heading: (["Image"] + pixels + [size]).joined(separator: " · "),
                content: ClipboardPictures.thumbnail(
                    of: data, maxPixels: Int(side), scale: scale
                ).map(Content.picture))
        case .files(let paths):
            let names = paths.map { ($0 as NSString).lastPathComponent }
            if paths.count == 1 { return Copy(heading: names[0], path: paths[0]) }
            return Copy(
                heading: "\(paths.count.formatted()) items",
                content: .text(LongText(names.joined(separator: "\n"), isFixedWidth: false)))
        }
    }

    nonisolated private static func name(ofText type: ClipboardEntryType) -> String {
        switch type {
        case .link: return "Link"
        case .email: return "Email"
        case .code: return "Code"
        default: return "Text"
        }
    }

    private static var screenScale: CGFloat {
        NSScreen.screens.map(\.backingScaleFactor).max() ?? 2
    }

    private func read(_ path: String, load: Int) async {
        let file = await on(queue, load: load) { [read] () -> (Read, [Core.CodePart])? in
            let found = read(path)
            guard case .text(let text) = found.preview.shows else { return (found, []) }
            return (found, Core.codeParts(of: text, path: path))
        }
        guard !Task.isCancelled, let (found, code) = file, var shown = loaded else { return }
        shown.details = found
        switch found.preview.shows {
        case .text(let text):
            shown.content = .text(LongText(text, isFixedWidth: true, code: code))
        case .icon: shown.content = .icon
        case .picture: makePicture(path)
        }
        loaded = shown
    }

    /// Asks for the picture of the file at `path`; the icon stays if there is
    /// none, or it takes too long.
    private func makePicture(_ path: String) {
        let scale = Self.screenScale
        let making = Task { [weak self, picture] in
            let made = await picture(path, Self.pictureBox, scale)
            guard !Task.isCancelled else { return }
            self?.loaded?.content = made.map(Content.picture) ?? .icon
        }
        tasks.append(making)
        after(giveUpAfter) { making.cancel() }
    }

    /// Reads the app, file or folder at `path`, as the core decides.
    nonisolated public static func readFromDisk(_ path: String) -> Read {
        let url = URL(fileURLWithPath: path)
        let values = try? url.resourceValues(forKeys: [.localizedTypeDescriptionKey])
        let preview = Core.preview(of: path)
        return Read(
            preview: preview, type: values?.localizedTypeDescription,
            pixels: preview.shows == .picture ? pixels(of: url) : nil)
    }

    /// How large the image at `url` is, as its header says, turned as its
    /// camera noted; nil if it is no image, or one with no pixels, as an SVG.
    nonisolated static func pixels(of url: URL) -> CGSize? {
        guard UTType(filenameExtension: url.pathExtension)?.conforms(to: .image) == true,
            let source = CGImageSourceCreateWithURL(url as CFURL, nil),
            let found = CGImageSourceCopyPropertiesAtIndex(source, 0, nil) as? [CFString: Any],
            let width = found[kCGImagePropertyPixelWidth] as? Int,
            let height = found[kCGImagePropertyPixelHeight] as? Int
        else { return nil }
        // Orientations 5 to 8 are on their side.
        let isTurned = (found[kCGImagePropertyOrientation] as? Int ?? 1) >= 5
        return isTurned ? CGSize(width: height, height: width) : CGSize(width: width, height: height)
    }

    /// Quick Look's picture of the file at `path`, never just its icon.
    nonisolated public static func quickLookPicture(
        _ path: String, _ size: CGSize, _ scale: CGFloat
    ) async -> NSImage? {
        guard !Task.isCancelled else { return nil }
        let request = QLThumbnailGenerator.Request(
            fileAt: URL(fileURLWithPath: path), size: size, scale: scale,
            representationTypes: .thumbnail)
        return await withTaskCancellationHandler {
            await withCheckedContinuation { done in
                QLThumbnailGenerator.shared.generateBestRepresentation(for: request) { made, _ in
                    done.resume(returning: made?.nsImage)
                }
            }
        } onCancel: {
            QLThumbnailGenerator.shared.cancel(request)
        }
    }
}

extension RunLoop {
    /// Calls `done` once, with the time, when the main run loop has handed over
    /// the frame being made: after all else that it does before it waits.
    @MainActor static func whenFrameReady(_ done: @escaping (CFTimeInterval) -> Void) {
        let observer = CFRunLoopObserverCreateWithHandler(
            nil, CFRunLoopActivity.beforeWaiting.rawValue, false, CFIndex.max
        ) { _, _ in
            done(CACurrentMediaTime())
        }
        CFRunLoopAddObserver(CFRunLoopGetMain(), observer, .commonModes)
    }
}
