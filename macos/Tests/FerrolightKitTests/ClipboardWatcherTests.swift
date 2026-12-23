import XCTest

@testable import FerrolightKit

/// The clipboard watcher: given a pasteboard in memory and a made-up app in
/// front, what it hands on to be recorded for each change. The real pasteboard
/// is checked on a real Mac.
@MainActor
final class ClipboardWatcherTests: XCTestCase {
    private let pasteboard = MemoryPasteboard()
    private var recorded: [Copied] = []
    private let mail = ClipboardSourceApp(identifier: "com.apple.mail", name: "Mail")
    private let now = Date(timeIntervalSince1970: 1_800_000_000)

    private func makeWatcher() -> ClipboardWatcher {
        let mail = self.mail
        let now = self.now
        return ClipboardWatcher(
            pasteboard: pasteboard, frontmostApp: { mail }, now: { now },
            record: { [unowned self] in self.recorded.append($0) })
    }

    private func data(_ text: String) -> Data { Data(text.utf8) }

    private func fileURL(_ path: String) -> Data {
        Data(URL(fileURLWithPath: path).absoluteString.utf8)
    }

    func testWhatIsOnThePasteboardWhenWatchingStartsIsNotRecorded() {
        pasteboard.copy(text: "copied before Ferrolight watched")
        let watcher = makeWatcher()

        XCTAssertNil(watcher.check())
        watcher.start()
        XCTAssertTrue(watcher.isWatching)
        XCTAssertNil(watcher.check())
        watcher.stop()

        XCTAssertFalse(watcher.isWatching)
        XCTAssertEqual(recorded, [])
    }

    func testCopiedPlainTextIsRecordedOnceWithTheAppInFrontAndTheTime() {
        let watcher = makeWatcher()
        pasteboard.copy(text: "Meet at the north entrance")

        watcher.check()
        watcher.check()

        XCTAssertEqual(
            recorded,
            [Copied(content: .text("Meet at the north entrance"), sourceApp: mail, copiedAt: now)])
    }

    func testEachChangeIsRecordedEvenWhenTheSameIsCopiedAgain() {
        let watcher = makeWatcher()

        pasteboard.copy(text: "again")
        watcher.check()
        pasteboard.copy(text: "again")
        watcher.check()

        XCTAssertEqual(recorded.map(\.content), [.text("again"), .text("again")])
    }

    func testCopiedFilesAreRecordedByTheirPathsBeforeTheirNamesAndIcons() throws {
        let watcher = makeWatcher()
        let icon = try pngImage(width: 2, height: 2)
        pasteboard.copy([
            [
                PasteboardTypes.fileURL: fileURL("/Users/ana/Documents/report 2024.pdf"),
                PasteboardTypes.plainText: data("report 2024.pdf"),
                PasteboardTypes.tiff: icon,
            ],
            [PasteboardTypes.fileURL: fileURL("/Users/ana/Pictures/Café")],
        ])

        watcher.check()

        XCTAssertEqual(
            recorded.map(\.content),
            [.files(["/Users/ana/Documents/report 2024.pdf", "/Users/ana/Pictures/Café"])])
    }

    func testAnImageIsRecordedWithItsFormatAndSizeInPixelsPreferringPng() throws {
        let watcher = makeWatcher()
        let png = try pngImage(width: 3, height: 2)
        pasteboard.copy([
            [
                PasteboardTypes.tiff: Data("some tiff".utf8), PasteboardTypes.png: png,
                PasteboardTypes.plainText: data("alt text"),
            ]
        ])

        watcher.check()

        XCTAssertEqual(recorded.map(\.content), [.image(png, format: .png, width: 3, height: 2)])
    }

    func testImagesAreReadAsTiffThenJpegThenHeicWhenThereIsNoPng() {
        let watcher = makeWatcher()
        let cases: [([String], ClipboardImageFormat)] = [
            ([PasteboardTypes.tiff, PasteboardTypes.jpeg, PasteboardTypes.heic], .tiff),
            ([PasteboardTypes.jpeg, PasteboardTypes.heic], .jpeg),
            ([PasteboardTypes.heic], .heic),
        ]

        for (types, _) in cases {
            pasteboard.copy([Dictionary(uniqueKeysWithValues: types.map { ($0, Data($0.utf8)) })])
            watcher.check()
        }

        let formats: [ClipboardImageFormat?] = recorded.map { copy in
            guard case .image(let data, let format, let width, let height)? = copy.content,
                data == Data(format.typeIdentifier.utf8), width == 0, height == 0
            else { return nil }
            return format
        }
        let expected: [ClipboardImageFormat?] = cases.map { $0.1 }
        XCTAssertEqual(formats, expected)
    }

    func testRichTextIsRecordedWithItsPlainTextAndItsRtfAndHtml() {
        let watcher = makeWatcher()
        let rtf = data("{\\rtf1 {\\b Quarterly} summary}")
        let html = data("<b>Quarterly</b> summary")
        pasteboard.copy([
            [
                PasteboardTypes.rtf: rtf, PasteboardTypes.html: html,
                PasteboardTypes.plainText: data("Quarterly summary"),
            ]
        ])
        watcher.check()
        pasteboard.copy([
            [PasteboardTypes.html: html, PasteboardTypes.plainText: data("Quarterly summary")]
        ])
        watcher.check()

        XCTAssertEqual(
            recorded.map(\.content),
            [
                .richText(plain: "Quarterly summary", html: html, rtf: rtf),
                .richText(plain: "Quarterly summary", html: html, rtf: nil),
            ])
    }

    func testFormattedTextWithoutPlainTextAndUnknownTypesAreNotRecorded() {
        let watcher = makeWatcher()

        pasteboard.copy([[PasteboardTypes.rtf: data("{\\rtf1 only}")]])
        XCTAssertNil(watcher.check())
        pasteboard.copy([["com.example.private-format": data("whatever")]])
        XCTAssertNil(watcher.check())
        pasteboard.copy([])
        XCTAssertNil(watcher.check())

        XCTAssertEqual(recorded, [])
    }

    func testAConcealedCopyIsHandedOnAsConcealedWithoutItsContentBeingRead() {
        let watcher = makeWatcher()

        for mark in [
            PasteboardTypes.concealed, PasteboardTypes.onePassword,
            PasteboardTypes.peterMaurerTransient,
        ] {
            pasteboard.copy([[mark: Data(), PasteboardTypes.plainText: data("hunter2")]])
            watcher.check()
        }

        XCTAssertEqual(
            recorded,
            Array(
                repeating: Copied(content: nil, sourceApp: mail, copiedAt: now, isConcealed: true),
                count: 3))
        XCTAssertEqual(pasteboard.reads, 0, "a concealed copy's content is never read")
    }

    func testATransientOrAutoGeneratedCopyIsHandedOnAsTransientWithoutItsContentBeingRead() {
        let watcher = makeWatcher()

        for mark in [PasteboardTypes.transient, PasteboardTypes.autoGenerated] {
            pasteboard.copy([[PasteboardTypes.plainText: data("481 516")], [mark: Data()]])
            watcher.check()
        }

        XCTAssertEqual(
            recorded,
            Array(
                repeating: Copied(content: nil, sourceApp: mail, copiedAt: now, isTransient: true),
                count: 2))
        XCTAssertEqual(pasteboard.reads, 0)
    }

    func testWhatFerrolightWroteToPasteAnEntryIsNotRecorded() {
        let watcher = makeWatcher()
        pasteboard.copy([
            [PasteboardTypes.plainText: data("pasted from the history"), PasteboardTypes.ferrolight: Data()]
        ])

        XCTAssertNil(watcher.check())

        XCTAssertEqual(recorded, [])
        pasteboard.copy(text: "copied after")
        watcher.check()
        XCTAssertEqual(recorded.map(\.content), [.text("copied after")])
    }

    func testWhenReadingThePasteboardIsDeniedWatchingStopsAndSaysSoOnce() {
        let watcher = makeWatcher()
        var denials = 0
        watcher.onDenied = { denials += 1 }
        watcher.start()
        pasteboard.isAccessDenied = true

        pasteboard.copy(text: "not read")
        watcher.check()
        pasteboard.copy(text: "not read either")
        watcher.check()
        watcher.start()

        XCTAssertEqual(recorded, [])
        XCTAssertEqual(pasteboard.reads, 0)
        XCTAssertTrue(watcher.isDenied)
        XCTAssertFalse(watcher.isWatching)
        XCTAssertEqual(denials, 1)
    }

    func testWhatTheWatcherHandsOnIsKeptByTheCoreAndRefusedWhenMarked() throws {
        let folder = try TempFolder("watcher-core")
        let core = try coreWithClipboardHistory(in: folder)
        let watcher = ClipboardWatcher(
            pasteboard: pasteboard, frontmostApp: { ClipboardSourceApp(name: "Notes") },
            record: { _ = core.recordClipboard($0) })

        pasteboard.copy(text: "kept")
        watcher.check()
        pasteboard.copy([[PasteboardTypes.concealed: Data(), PasteboardTypes.plainText: data("hunter2")]])
        watcher.check()

        XCTAssertEqual(core.search("/clipboard ", limit: 50).map(\.name), ["kept"])
        XCTAssertEqual(core.search("/clipboard ", limit: 50).first?.clipboard?.sourceApp, "Notes")
    }
}
