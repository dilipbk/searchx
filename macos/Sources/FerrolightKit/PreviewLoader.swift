import AppKit
import Combine
import QuickLookThumbnailing
import os

/// Loads what the Preview shows of the Result it is about (ADR 0012): the core
/// says which of text, a picture and an icon that is and reads the text, and
/// Quick Look makes the picture. Nothing is read on the main thread, a picture
/// for a Result no longer shown is cancelled, and everything is forgotten when
/// the panel hides.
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
        case text(String)
    }

    /// What was read of an app, file or folder.
    public struct Read: Sendable {
        public let preview: Core.Preview
        /// What Finder calls its type, such as "PDF document"; nil if it is gone.
        public let type: String?

        public init(preview: Core.Preview, type: String?) {
            self.preview = preview
            self.type = type
        }
    }

    /// What is loaded, and for which Result.
    public struct Loaded {
        public let result: SearchResult
        public fileprivate(set) var content: Content
        /// Nil until it is read, and for a Result that is no file.
        public fileprivate(set) var details: Read?
    }

    /// Makes a picture of the file at a path that fits a size in points, at a
    /// scale; nil if there is none.
    public typealias PictureMaker = (String, CGSize, CGFloat) async -> NSImage?

    /// The most of a text that is drawn: more than fits, and little enough to
    /// lay out within a keystroke.
    static let mostLines = 40
    static let mostCharacters = 2_000

    /// The room for the picture, in points.
    static let pictureBox = CGSize(width: 308, height: 264)

    @Published public private(set) var loaded: Loaded?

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

    private func updateSoon() {
        guard isShowing, !isUpdateDue else { return }
        isUpdateDue = true
        DispatchQueue.main.async { [weak self] in
            MainActor.assumeIsolated {
                self?.isUpdateDue = false
                self?.update()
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
        switch result.kind {
        case .app, .file, .folder:
            loaded = Loaded(result: result, content: .nothingYet)
            after(iconAfter) { [weak self] in
                if self?.loaded?.content == .nothingYet { self?.loaded?.content = .icon }
            }
            tasks.append(Task { [weak self] in await self?.read(result.locator, load: load) })
        case .settingsPage, .command, .answer, .suggestion, .webSearch, .clipboard, .scope:
            loaded = Loaded(result: result, content: .icon)
        }
    }

    /// Runs `act` after `time`, unless another Result is shown by then.
    private func after(_ time: Duration, _ act: @escaping @MainActor () -> Void) {
        tasks.append(
            Task {
                try? await Task.sleep(for: time)
                if !Task.isCancelled { act() }
            })
    }

    private func read(_ path: String, load: Int) async {
        let found = await withCheckedContinuation { (done: CheckedContinuation<Read?, Never>) in
            queue.async { [newest, read] in
                let isNewest = newest.withLock { $0 == load }
                done.resume(returning: isNewest ? read(path) : nil)
            }
        }
        guard !Task.isCancelled, let found, var shown = loaded else { return }
        shown.details = found
        switch found.preview.shows {
        case .text(let text): shown.content = .text(Self.start(of: text))
        case .icon: shown.content = .icon
        case .picture: makePicture(path)
        }
        loaded = shown
    }

    /// Asks for the picture of the file at `path`; the icon stays if there is
    /// none, or it takes too long.
    private func makePicture(_ path: String) {
        let scale = NSScreen.screens.map(\.backingScaleFactor).max() ?? 2
        let making = Task { [weak self, picture] in
            let made = await picture(path, Self.pictureBox, scale)
            guard !Task.isCancelled else { return }
            self?.loaded?.content = made.map(Content.picture) ?? .icon
        }
        tasks.append(making)
        after(giveUpAfter) { making.cancel() }
    }

    /// The start of `text`: as much of it as is ever drawn.
    static func start(of text: String) -> String {
        let start = text.prefix(mostCharacters)
        let lines = start.split(
            maxSplits: mostLines, omittingEmptySubsequences: false, whereSeparator: \.isNewline)
        return String(lines.count > mostLines ? start[..<lines[mostLines - 1].endIndex] : start)
    }

    /// Reads the app, file or folder at `path`, as the core decides.
    nonisolated public static func readFromDisk(_ path: String) -> Read {
        let values = try? URL(fileURLWithPath: path).resourceValues(
            forKeys: [.localizedTypeDescriptionKey])
        return Read(preview: Core.preview(of: path), type: values?.localizedTypeDescription)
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
