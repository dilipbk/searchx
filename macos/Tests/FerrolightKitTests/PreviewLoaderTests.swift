import AppKit
import ImageIO
import XCTest

@testable import FerrolightKit

extension PreviewLoader.Content {
    /// The text of a file.
    static func file(_ text: String) -> Self { .text(LongText(text, isFixedWidth: true)) }
}

/// What the Preview has loaded for the Result it shows (ADR 0012), with the
/// disk and Quick Look replaced by stand-ins the tests answer for.
@MainActor
final class PreviewLoaderTests: XCTestCase {
    private var folders: [TempFolder] = []
    private let disk = Disk()
    private let quickLook = QuickLook()

    /// What the core is said to read, by path; safe on any thread.
    private final class Disk: @unchecked Sendable {
        private let lock = NSLock()
        private var previews: [String: Core.Preview] = [:]
        private var asked: [String] = []
        /// Holds every read until it is signalled, if set.
        var gate: DispatchSemaphore?

        func set(_ path: String, _ shows: Core.Preview.Shows) {
            lock.withLock {
                previews[path] = Core.Preview(
                    shows: shows, size: 14, modified: Date(timeIntervalSince1970: 0))
            }
        }
        func read(_ path: String) -> PreviewLoader.Read {
            lock.withLock { asked.append(path) }
            gate?.wait()
            return lock.withLock {
                PreviewLoader.Read(
                    preview: previews[path] ?? Core.Preview(shows: .icon, size: nil, modified: nil),
                    type: "Made-up document")
            }
        }
        var reads: [String] { lock.withLock { asked } }
    }

    /// Pictures asked for and not answered yet, by path.
    @MainActor
    private final class QuickLook {
        private var waiting: [String: CheckedContinuation<NSImage?, Never>] = [:]
        private(set) var asked: [String] = []
        private(set) var cancelled: [String] = []

        func picture(_ path: String) async -> NSImage? {
            asked.append(path)
            return await withTaskCancellationHandler {
                await withCheckedContinuation { waiting[path] = $0 }
            } onCancel: {
                Task { @MainActor in self.cancelled.append(path) }
            }
        }
        func answer(_ path: String, _ image: NSImage?) {
            waiting.removeValue(forKey: path)?.resume(returning: image)
        }
        func answerAll() { for path in waiting.keys { answer(path, nil) } }
    }

    override func tearDown() async throws {
        disk.gate?.signal()
        quickLook.answerAll()
    }

    /// A model with the Preview on over the apps given, and its loader, begun
    /// as when the panel is shown.
    private func make(
        _ names: [String], iconAfter: Duration = .milliseconds(20),
        giveUpAfter: Duration = .seconds(5)
    ) throws -> (SearchModel, PreviewLoader) {
        let core = try XCTUnwrap(Core())
        core.replaceItems(kind: .app, items: names.map { Item(name: $0, locator: "/\($0)") })
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        model.togglePreview()
        let disk = self.disk
        let quickLook = self.quickLook
        let loader = PreviewLoader(
            model: model, read: { disk.read($0) }, picture: { path, _, _ in await quickLook.picture(path) },
            iconAfter: iconAfter, giveUpAfter: giveUpAfter)
        loader.begin()
        return (model, loader)
    }

    private func wait(
        _ what: String, file: StaticString = #filePath, line: UInt = #line,
        until met: () -> Bool
    ) async throws {
        let deadline = Date().addingTimeInterval(5)
        while !met() {
            guard Date() < deadline else {
                return XCTFail("after 5 s, not yet: \(what)", file: file, line: line)
            }
            try await Task.sleep(for: .milliseconds(2))
        }
    }

    func testTextIsShownWithItsDetailsAndNoPictureIsAskedFor() async throws {
        disk.set("/a", .text("# Café"))
        let (model, loader) = try make(["a"])

        model.query = "a"

        try await wait("the text") { loader.loaded?.content == .file("# Café") }
        XCTAssertEqual(loader.loaded?.result.locator, "/a")
        XCTAssertEqual(loader.loaded?.details?.type, "Made-up document")
        XCTAssertEqual(loader.loaded?.details?.preview.size, 14)
        XCTAssertEqual(quickLook.asked, [])
    }

    func testAnImagesPixelsAreReadAsItIsSeenAndNothingElseHasAny() throws {
        let folder = try TempFolder("pixels")
        folders.append(folder)
        let bitmap = try XCTUnwrap(
            NSBitmapImageRep(
                bitmapDataPlanes: nil, pixelsWide: 60, pixelsHigh: 40, bitsPerSample: 8,
                samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
                bytesPerRow: 0, bitsPerPixel: 0))
        let image = try XCTUnwrap(bitmap.cgImage)
        func write(_ name: String, turned: Int) throws -> String {
            let path = folder.path + "/" + name
            let file = try XCTUnwrap(
                CGImageDestinationCreateWithURL(
                    URL(fileURLWithPath: path) as CFURL, "public.jpeg" as CFString, 1, nil))
            CGImageDestinationAddImage(
                file, image, [kCGImagePropertyOrientation: turned] as CFDictionary)
            XCTAssertTrue(CGImageDestinationFinalize(file))
            return path
        }

        let flat = try write("flat.jpg", turned: 1)
        XCTAssertEqual(
            PreviewLoader.readFromDisk(flat).pixels, CGSize(width: 60, height: 40))
        XCTAssertEqual(
            PreviewLoader.readFromDisk(try write("turned.jpg", turned: 6)).pixels,
            CGSize(width: 40, height: 60))
        try FileManager.default.copyItem(atPath: flat, toPath: folder.path + "/a.pdf")
        XCTAssertNil(PreviewLoader.readFromDisk(folder.path + "/a.pdf").pixels)
        XCTAssertNil(PreviewLoader.readFromDisk(folder.path + "/gone.jpg").pixels)
    }

    func testAPicturesPlaceIsEmptyThenShowsTheIconUntilThePictureIsReady() async throws {
        disk.set("/a", .picture)
        let (model, loader) = try make(["a"])
        var shown: [PreviewLoader.Content] = []
        let watching = loader.$loaded.sink { if let content = $0?.content { shown.append(content) } }
        defer { watching.cancel() }

        model.query = "a"
        try await wait("the icon") { loader.loaded?.content == .icon }
        let picture = NSImage(size: NSSize(width: 4, height: 4))
        quickLook.answer("/a", picture)
        try await wait("the picture") { loader.loaded?.content == .picture(picture) }

        XCTAssertEqual(shown.first, .nothingYet)
    }

    func testAQuickPictureNeverShowsTheIcon() async throws {
        disk.set("/a", .picture)
        let (model, loader) = try make(["a"], iconAfter: .seconds(5))
        var shown: [PreviewLoader.Content] = []
        let watching = loader.$loaded.sink { if let content = $0?.content { shown.append(content) } }
        defer { watching.cancel() }
        let picture = NSImage(size: NSSize(width: 4, height: 4))

        model.query = "a"
        try await wait("the picture is asked for") { self.quickLook.asked == ["/a"] }
        quickLook.answer("/a", picture)

        try await wait("the picture") { loader.loaded?.content == .picture(picture) }
        XCTAssertFalse(shown.contains(.icon))
    }

    func testWithNoPictureTheIconStaysAtOnce() async throws {
        disk.set("/a", .picture)
        let (model, loader) = try make(["a"], iconAfter: .seconds(5))

        model.query = "a"
        try await wait("the picture is asked for") { self.quickLook.asked == ["/a"] }
        quickLook.answer("/a", nil)

        try await wait("the icon") { loader.loaded?.content == .icon }
    }

    func testAPictureThatTakesTooLongIsCancelledAndTheIconStays() async throws {
        disk.set("/a", .picture)
        let (model, loader) = try make(["a"], giveUpAfter: .milliseconds(60))

        model.query = "a"

        try await wait("the request is cancelled") { self.quickLook.cancelled == ["/a"] }
        quickLook.answer("/a", NSImage(size: NSSize(width: 4, height: 4)))
        try await Task.sleep(for: .milliseconds(30))
        XCTAssertEqual(loader.loaded?.content, .icon)
    }

    func testMovingOnCancelsThePictureAndDropsItWhenItComesLate() async throws {
        disk.set("/a 1", .picture)
        disk.set("/a 2", .text("two"))
        let (model, loader) = try make(["a 1", "a 2"])
        model.query = "a"
        try await wait("the first picture is asked for") { self.quickLook.asked == ["/a 1"] }

        model.selectNext()

        try await wait("the text") { loader.loaded?.content == .file("two") }
        try await wait("the request is cancelled") { self.quickLook.cancelled == ["/a 1"] }
        quickLook.answer("/a 1", NSImage(size: NSSize(width: 4, height: 4)))
        try await Task.sleep(for: .milliseconds(30))
        XCTAssertEqual(loader.loaded?.content, .file("two"))
    }

    // Holding an arrow key down over a slow disk must not queue a read for
    // every file passed.
    func testAReadOutOfDateBeforeItStartsIsSkipped() async throws {
        let gate = DispatchSemaphore(value: 0)
        disk.gate = gate
        disk.set("/a 4", .text("four"))
        let (model, loader) = try make(["a 1", "a 2", "a 3", "a 4"])
        model.query = "a"
        try await wait("the first read") { self.disk.reads == ["/a 1"] }

        for _ in 0..<3 {
            model.selectNext()
            try await Task.sleep(for: .milliseconds(5))
        }
        for _ in 0..<4 { gate.signal() }

        try await wait("the last text") { loader.loaded?.content == .file("four") }
        XCTAssertEqual(disk.reads, ["/a 1", "/a 4"])
    }

    func testAnIconOnlyFileNeverAsksForAPicture() async throws {
        disk.set("/a", .icon)
        let (model, loader) = try make(["a"], iconAfter: .seconds(5))

        model.query = "a"

        try await wait("the icon") { loader.loaded?.content == .icon }
        XCTAssertEqual(quickLook.asked, [])
    }

    func testAnyOtherResultShowsItsIconAndReadsNothing() async throws {
        let (model, loader) = try make([])

        model.query = "zqxw"

        XCTAssertEqual(model.previewedResult?.kind, .webSearch)
        try await wait("the icon") { loader.loaded?.content == .icon }
        XCTAssertNil(loader.loaded?.details)
        XCTAssertEqual(disk.reads, [])
    }

    func testAskingAgainForTheSameResultLoadsNothingAgain() async throws {
        disk.set("/a", .text("one"))
        let (model, loader) = try make(["a"])
        model.query = "a"
        try await wait("the text") { loader.loaded?.content == .file("one") }

        model.refresh()
        model.toggleActions()
        model.selectNext()
        try await Task.sleep(for: .milliseconds(30))

        XCTAssertEqual(disk.reads, ["/a"])
        XCTAssertEqual(loader.loaded?.content, .file("one"))
    }

    func testEverythingIsForgottenWhenThePanelHidesAndReadAgainWhenItShows() async throws {
        disk.set("/a", .text("one"))
        let (model, loader) = try make(["a"])
        model.query = "a"
        try await wait("the text") { loader.loaded != nil && loader.loaded?.content != .nothingYet }

        loader.forget()

        XCTAssertNil(loader.loaded)
        model.refresh()
        try await Task.sleep(for: .milliseconds(30))
        XCTAssertNil(loader.loaded)
        disk.set("/a", .text("two"))
        loader.begin()
        try await wait("the new text") { loader.loaded?.content == .file("two") }
    }

    func testTurningThePreviewOffForgetsWhatWasRead() async throws {
        disk.set("/a", .text("one"))
        let (model, loader) = try make(["a"])
        model.query = "a"
        try await wait("the text") { loader.loaded?.content == .file("one") }

        model.togglePreview()

        try await wait("nothing") { loader.loaded == nil }
    }

    // What was copied (ADR 0016).

    /// A model with the Preview on over a history of `contents`, the last copied
    /// first, and its loader.
    private func make(copied contents: [ClipboardContent]) throws -> (SearchModel, PreviewLoader) {
        let folder = try TempFolder("preview-copied")
        folders.append(folder)
        let core = try coreWithClipboardHistory(in: folder)
        for (index, content) in contents.enumerated() {
            let recorded = core.recordClipboard(
                copying(content, in: "Notes", secondsAgo: Double(contents.count - index) * 60))
            guard case .added = recorded else {
                XCTFail("not kept: \(recorded)")
                continue
            }
        }
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        model.togglePreview()
        let disk = self.disk
        let quickLook = self.quickLook
        let loader = PreviewLoader(
            model: model, read: { disk.read($0) },
            picture: { path, _, _ in await quickLook.picture(path) })
        loader.begin()
        model.query = SearchModel.clipboardHistoryQuery
        return (model, loader)
    }

    private func copiedText(_ loader: PreviewLoader) -> LongText? {
        if case .text(let text)? = loader.loaded?.content { return text }
        return nil
    }

    func testALongTextIsShownWhole() async throws {
        let text = String(repeating: "one line of it\n", count: 5_000) + "the end"
        let (_, loader) = try make(copied: [.text(text)])

        try await wait("the text") { self.copiedText(loader) != nil }

        XCTAssertEqual(copiedText(loader)?.text, text)
        XCTAssertEqual(copiedText(loader)?.isFixedWidth, false)
        XCTAssertEqual(loader.loaded?.heading, "Text · \(75_007.formatted()) characters")
        XCTAssertEqual(disk.reads, [])
    }

    func testACopiedLinkAndCodeAreNamedAndOnlyCodeIsFixedWidth() async throws {
        let (model, loader) = try make(
            copied: [.text("let total = items.map(\\.price).reduce(0, +)"), .text("https://a.io/b")])

        try await wait("the link") { self.copiedText(loader) != nil }
        XCTAssertEqual(loader.loaded?.heading, "Link · 14 characters")
        XCTAssertEqual(copiedText(loader)?.isFixedWidth, false)
        model.selectNext()
        try await wait("the code") { self.copiedText(loader)?.isFixedWidth == true }
        XCTAssertEqual(loader.loaded?.heading, "Code · 43 characters")
        XCTAssertEqual(
            copiedText(loader)?.code,
            [part(.keyword, 0, 3), part(.number, 38, 1)])
    }

    private func part(_ kind: Core.CodePart.Kind, _ start: Int, _ length: Int) -> Core.CodePart {
        Core.CodePart(kind: kind, range: NSRange(location: start, length: length))
    }

    func testAFileOfCodeHasItsPartsAndOneOfProseHasNone() async throws {
        let text = "/* 😀 */ let a = \"b\""
        for name in ["/a/one.swift", "/a/one.md"] {
            disk.set(name, .text(text))
            let (_, loader) = try make(copied: [.files([name])])
            try await wait("the text") { self.copiedText(loader) != nil }

            XCTAssertEqual(
                copiedText(loader)?.code,
                name == "/a/one.md"
                    ? [] : [part(.comment, 0, 8), part(.keyword, 9, 3), part(.string, 17, 3)])
        }
    }

    func testThePartsOfAPieceAreCutToIt() {
        let code = [part(.comment, 0, 10), part(.string, 12, 6), part(.number, 20, 1)]
        func parts(_ start: Int, _ length: Int) -> [Core.CodePart] {
            LongText.parts(of: code, in: NSRange(location: start, length: length))
        }

        XCTAssertEqual(parts(0, 30), code)
        XCTAssertEqual(parts(4, 10), [part(.comment, 0, 6), part(.string, 8, 2)])
        XCTAssertEqual(parts(10, 2), [])
        XCTAssertEqual(parts(20, 5), [part(.number, 0, 1)])
        XCTAssertEqual(parts(21, 5), [])
        XCTAssertEqual(LongText.parts(of: [], in: NSRange(location: 0, length: 5)), [])
    }

    func testEachPartOfALongCodeIsDrawnInItsColourInWhicheverPieceItIs() throws {
        let line = "let é = \"😀\" // why\n"
        let text = String(repeating: line, count: 400)
        let scroller = LongTextScroller()
        scroller.frame = NSRect(x: 0, y: 0, width: 300, height: 260)
        scroller.show(
            LongText(text, isFixedWidth: true, code: Core.codeParts(of: text, path: "a.swift")))
        for _ in 0..<200 where scroller.hasMoreBelow { _ = scroller.scrollPage(down: true) }

        let words = try XCTUnwrap((scroller.documentView as? NSTextView)?.textStorage)
        var drawn: [NSColor: Set<String>] = [:]
        words.enumerateAttribute(
            .foregroundColor, in: NSRange(location: 0, length: words.length)
        ) { colour, range, _ in
            guard let colour = colour as? NSColor else { return }
            drawn[colour, default: []].insert((words.string as NSString).substring(with: range))
        }
        XCTAssertGreaterThan(words.length, 2 * LongText.mostOfAPiece)
        XCTAssertEqual(drawn[Legibility.color(ofCode: .keyword)], ["let"])
        XCTAssertEqual(drawn[Legibility.color(ofCode: .string)], ["\"😀\""])
        XCTAssertEqual(drawn[Legibility.color(ofCode: .comment)], ["// why"])
    }

    func testTheFrameOfAKeyIsReadyBeforeThePreviewFollowsTheSelection() async throws {
        let (model, loader) = try make(copied: [.text("#F5A524"), .text("#000000")])
        try await wait("the first color") { loader.loaded?.content == .colour(0xFF) }

        model.selectNext()
        let waited = await withCheckedContinuation { done in
            RunLoop.whenFrameReady { _ in
                done.resume(returning: loader.loaded?.content == .colour(0xFF))
            }
        }

        XCTAssertTrue(waited)
        try await wait("the next color") { loader.loaded?.content == .colour(0xF5A5_24FF) }
    }

    func testMovingTheSelectionDrawsNothingAnewUntilTheLoaderFollows() async throws {
        let (model, loader) = try make(copied: [.text("#F5A524"), .text("#000000")])
        try await wait("the first color") { loader.loaded?.content == .colour(0xFF) }
        func view(_ row: Int) -> PreviewView {
            PreviewView(selected: model.results[row], loader: loader, icons: .placeholder)
        }

        XCTAssertTrue(view(0) == view(1))
        loader.forget()
        XCTAssertFalse(view(0) == view(1))
    }

    func testAColourIsShownAtOnce() throws {
        let (_, loader) = try make(copied: [.text("#F5A524")])
        loader.forget()
        loader.begin()

        XCTAssertEqual(loader.loaded?.content, .colour(0xF5A5_24FF))
        XCTAssertEqual(loader.loaded?.heading, "Color")
    }

    func testACopiedImageShowsItsSmallPictureUntilTheLargeOneIsMade() async throws {
        let image = try pngImage(width: 1200, height: 600)
        let (_, loader) = try make(
            copied: [.image(image, format: .png, width: 1200, height: 600)])
        loader.forget()
        loader.begin()
        XCTAssertEqual(loader.loaded?.content, .icon)

        try await wait("the picture") { loader.loaded?.heading != nil }

        guard case .picture(let picture)? = loader.loaded?.content else {
            return XCTFail("\(String(describing: loader.loaded?.content))")
        }
        XCTAssertEqual(picture.size.width, 308, accuracy: 1)
        XCTAssertEqual(picture.size.height, 154, accuracy: 1)
        let size = Int64(image.count).formatted(.byteCount(style: .file))
        XCTAssertEqual(loader.loaded?.heading, "Image · 1200 × 600 · \(size)")
    }

    func testOneCopiedFileIsPreviewedAsInASearch() async throws {
        disk.set("/a/Notes.md", .text("# Café"))
        let (_, loader) = try make(copied: [.files(["/a/Notes.md"])])

        try await wait("the text") { loader.loaded?.content == .file("# Café") }

        XCTAssertEqual(loader.loaded?.heading, "Notes.md")
        XCTAssertEqual(loader.loaded?.details?.type, "Made-up document")
    }

    func testSeveralCopiedFilesAreListedByNameAndNotRead() async throws {
        let (_, loader) = try make(copied: [.files(["/a/Notes.md", "/b/Trip.mp4"])])

        try await wait("the names") { self.copiedText(loader) != nil }

        XCTAssertEqual(copiedText(loader)?.text, "Notes.md\nTrip.mp4")
        XCTAssertEqual(loader.loaded?.heading, "2 items")
        XCTAssertEqual(disk.reads, [])
    }

    func testALongTextIsLaidOutInPiecesThatEndWithALineOrAWord() {
        func pieces(_ text: String) -> [String] {
            var (pieces, next) = ([String](), text.startIndex)
            repeat {
                let (piece, following) = LongText.piece(of: text, from: next)
                pieces.append(String(piece))
                next = following
            } while next < text.endIndex
            return pieces
        }
        let lines = Array(repeating: "a line", count: 2_000).joined(separator: "\n")
        let words = String(repeating: "word ", count: 2_000)
        let most = LongText.mostOfAPiece
        let solid = String(repeating: "é", count: 2 * most + 7)

        XCTAssertGreaterThan(pieces(lines).count, 1)
        XCTAssertEqual(pieces(lines).joined(separator: "\n"), lines)
        XCTAssertEqual(pieces(words).joined(), words)
        XCTAssertTrue(pieces(words).allSatisfy { $0.hasSuffix("word ") })
        XCTAssertEqual(pieces(solid).map(\.count), [most, most, 7])
        XCTAssertEqual(pieces(String(repeating: "é", count: most) + "\r\nnext").last, "next")
        XCTAssertEqual(pieces(""), [""])
        XCTAssertEqual(pieces("\n"), ["\n"])
    }

    // The real disk and the real Quick Look.

    func testQuickLookMakesAPictureOfAnImageAndNoneOfAFileItCannotRead() async throws {
        let folder = try TempFolder("quick-look")
        try pngImage(width: 600, height: 300).write(
            to: URL(fileURLWithPath: folder.at("wide.png")))
        try Data([0, 1, 2]).write(to: URL(fileURLWithPath: folder.at("broken.png")))
        let box = CGSize(width: 300, height: 300)

        let made = await PreviewLoader.quickLookPicture(folder.at("wide.png"), box, 2)
        let picture = try XCTUnwrap(made)
        let broken = await PreviewLoader.quickLookPicture(folder.at("broken.png"), box, 2)

        XCTAssertEqual(picture.size.width / picture.size.height, 2, accuracy: 0.05)
        XCTAssertLessThanOrEqual(picture.size.width, 300)
        XCTAssertNil(broken)
    }

    // Otherwise every file the arrow keys pass would leave a task waiting.
    // Cancelling while Quick Look works promises only that the request ends:
    // Quick Look may finish the picture first, so whether one comes back is
    // not checked here.
    func testACancelledPictureStillEnds() async throws {
        let folder = try TempFolder("quick-look-cancelled")
        let large = try pngImage(width: 8000, height: 8000)
        for delay in [0, 1, 4] {
            // A file of its own: Quick Look keeps the pictures it has made.
            let path = folder.at("large \(delay).png")
            try large.write(to: URL(fileURLWithPath: path))
            let ended = expectation(description: "ended after \(delay) ms")
            let making = Task.detached {
                _ = await PreviewLoader.quickLookPicture(path, CGSize(width: 300, height: 300), 2)
                ended.fulfill()
            }
            try await Task.sleep(for: .milliseconds(delay))
            making.cancel()
            await fulfillment(of: [ended], timeout: 5)
        }
    }

    // What cancelling does promise a picture: none is asked for once the
    // Result it was for is no longer shown.
    func testAPictureCancelledBeforeItIsAskedForIsNeverMade() async throws {
        let folder = try TempFolder("quick-look-cancelled-first")
        let path = folder.at("wide.png")
        // An image Quick Look pictures at once when it is asked.
        try pngImage(width: 600, height: 300).write(to: URL(fileURLWithPath: path))

        let isMade = await Task.detached {
            withUnsafeCurrentTask { $0?.cancel() }
            return await PreviewLoader.quickLookPicture(path, CGSize(width: 300, height: 300), 2)
                != nil
        }.value

        XCTAssertFalse(isMade)
    }

    func testTheTypeIsNamedAsFinderNamesIt() throws {
        let folder = try TempFolder("preview-type")
        try pngImage(width: 2, height: 2).write(to: URL(fileURLWithPath: folder.at("a.png")))

        XCTAssertEqual(PreviewLoader.readFromDisk(folder.at("a.png")).type, "PNG image")
        XCTAssertNil(PreviewLoader.readFromDisk(folder.at("gone.png")).type)
    }
}
