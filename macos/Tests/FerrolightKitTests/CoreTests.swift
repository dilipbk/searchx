import XCTest

@testable import FerrolightKit

/// The boundary between Swift and the core, seen through the Swift wrapper. The
/// ranking rules themselves are specified in Rust; these only prove that data
/// crosses the boundary intact in both directions.
final class CoreTests: XCTestCase {
    func testLinkedCoreReportsTheExpectedABIVersion() {
        XCTAssertEqual(Core.abiVersion, Core.expectedABIVersion)
        XCTAssertEqual(Core.abiVersion, 27)
    }

    func testAppsGivenToTheCoreComeBackAsResultsWithNameLocatorKindAndTier() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: [
                Item(name: "Safari", locator: "/Applications/Safari.app"),
                Item(name: "Notes", locator: "/System/Applications/Notes.app"),
            ])

        XCTAssertEqual(
            core.search("saf", limit: 50),
            [
                SearchResult(
                    name: "Safari", locator: "/Applications/Safari.app", kind: .app,
                    tier: .namePrefix)
            ])
    }

    func testResultsKeepTheOrderTheCoreRanksThemIn() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: [
                Item(name: "Notes Helper", locator: "/Applications/Notes Helper.app"),
                Item(name: "Notes", locator: "/Applications/Notes.app"),
            ])

        XCTAssertEqual(
            core.search("notes", limit: 50),
            [
                SearchResult(
                    name: "Notes", locator: "/Applications/Notes.app", kind: .app,
                    tier: .exactName),
                SearchResult(
                    name: "Notes Helper", locator: "/Applications/Notes Helper.app", kind: .app,
                    tier: .namePrefix),
            ])
    }

    func testANonASCIINameLocatorAndQueryCrossIntact() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: [Item(name: "Café Ünïcode 東京", locator: "/Applications/Café 東京.app")])

        XCTAssertEqual(
            core.search("café", limit: 50),
            [
                SearchResult(
                    name: "Café Ünïcode 東京", locator: "/Applications/Café 東京.app", kind: .app,
                    tier: .namePrefix)
            ])
        XCTAssertEqual(core.search("東京", limit: 50).map(\.name), ["Café Ünïcode 東京"])
    }

    func testReplacingTheAppsForgetsTheOldOnes() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(kind: .app, items: [Item(name: "Safari", locator: "/Applications/Safari.app")])

        core.replaceItems(kind: .app, items: [Item(name: "Notes", locator: "/Applications/Notes.app")])

        // Nothing on this Mac is found; only the web is offered.
        XCTAssertEqual(core.search("safari", limit: 50).map(\.kind), [.webSearch])
        XCTAssertEqual(core.search("notes", limit: 50).map(\.locator), ["/Applications/Notes.app"])
    }

    func testTheLimitCapsTheNumberOfResults() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: ["Notes", "Notes Two", "Notes Three"].map { Item(name: $0, locator: "/\($0)") })

        XCTAssertEqual(core.search("notes", limit: 2).count, 2)
    }

    func testAnEmptyQueryHasNoResultsUntilSomethingWasOpened() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(kind: .app, items: [Item(name: "Safari", locator: "/Applications/Safari.app")])

        XCTAssertEqual(core.search("", limit: 50), [])
    }

    func testFilesAndFoldersOfAnIndexedFolderComeBackWithTheirKindAndFullPath() throws {
        let tree = try TempFolder("found")
        let receipt = try tree.file("Documents/Taxes/receipt 2024.pdf")
        let core = try XCTUnwrap(Core())

        XCTAssertEqual(core.indexFolder(tree.path, dataDirectory: nil), .started)
        waitUntilWatching(core)

        XCTAssertEqual(
            core.search("receipt", limit: 50),
            [
                SearchResult(
                    name: "receipt 2024.pdf", locator: receipt, kind: .file, tier: .namePrefix)
            ])
        XCTAssertEqual(
            core.search("taxes", limit: 50),
            [
                SearchResult(
                    name: "Taxes", locator: tree.at("Documents/Taxes"), kind: .folder,
                    tier: .exactName)
            ])
    }

    func testTheFoldersTheSettingsNameAreIndexedLeavingOutExcludedOnes() throws {
        let home = try TempFolder("settings-home")
        let kept = try home.file("Work/plan.txt")
        _ = try home.file("Archive/plan old.txt")
        let data = try TempFolder("settings-data")
        try "[files]\nexcluded_folders = [\"~/Archive\"]\n".write(
            toFile: data.at("settings.toml"), atomically: true, encoding: .utf8)
        let core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(data.path))

        XCTAssertEqual(core.indexFolders(home: home.path, dataDirectory: nil), .started)
        waitUntilWatching(core)

        XCTAssertEqual(core.search("plan", limit: 50).map(\.locator), [kept])
        XCTAssertEqual(core.indexFolders(home: home.at("missing"), dataDirectory: nil), .notAFolder)
    }

    func testABuiltInDriveIsIndexedWithTheHomeFolder() throws {
        // A folder stands in for the drive.
        let home = try TempFolder("drive-home")
        let drive = try TempFolder("drive")
        let image = try drive.file("Sayusha/imagebaby.jpg")
        let core = try XCTUnwrap(Core())

        XCTAssertTrue(core.setDrives([drive.path]))
        XCTAssertEqual(core.indexFolders(home: home.path, dataDirectory: nil), .started)
        waitUntilWatching(core)

        XCTAssertEqual(core.search("imagebaby", limit: 50).map(\.locator), [image])
        XCTAssertEqual(core.search("sayusha", limit: 50).map(\.locator), [drive.at("Sayusha")])
    }

    func testIndexingAPathThatIsNotAFolderIsRefused() throws {
        let tree = try TempFolder("notafolder")
        let plain = try tree.file("plain.txt")
        let core = try XCTUnwrap(Core())

        XCTAssertEqual(core.indexFolder(tree.at("missing"), dataDirectory: nil), .notAFolder)
        XCTAssertEqual(core.indexFolder(plain, dataDirectory: nil), .notAFolder)
        XCTAssertEqual(core.indexStatus().state, .idle)
    }

    func testACoreThatIndexesNoFolderReportsAnIdleEmptyIndex() throws {
        let core = try XCTUnwrap(Core())

        XCTAssertEqual(
            core.indexStatus(),
            IndexStatus(
                files: 0, folders: 0, unreadableFolders: 0, nonUnicodeNames: 0, state: .idle,
                loadedSavedIndex: false))
    }

    func testTheStatusCountsTheIndexedFilesAndFoldersAndSaysWhenTheIndexIsWatching() throws {
        let tree = try TempFolder("status")
        try tree.file("a/one.txt")
        try tree.file("a/b/two.txt")
        try tree.file("three.txt")
        let core = try XCTUnwrap(Core())

        XCTAssertEqual(core.indexFolder(tree.path, dataDirectory: nil), .started)
        waitUntilWatching(core)

        XCTAssertEqual(
            core.indexStatus(),
            IndexStatus(
                files: 3, folders: 2, unreadableFolders: 0, nonUnicodeNames: 0, state: .watching,
                loadedSavedIndex: false))
    }

    func testASavedIndexIsWrittenToTheDataDirectoryAndSearchedAtOnceByTheNextCore() throws {
        let tree = try TempFolder("saved")
        let receipt = try tree.file("receipt.pdf")
        let data = try TempFolder("saved-data")
        do {
            let core = try XCTUnwrap(Core())
            XCTAssertEqual(core.indexFolder(tree.path, dataDirectory: data.path), .started)
            waitUntilWatching(core)

            XCTAssertTrue(core.saveIndex())

            XCTAssertFalse(data.isEmpty, "the data directory holds the saved index")
        }
        let core = try XCTUnwrap(Core())

        XCTAssertEqual(core.indexFolder(tree.path, dataDirectory: data.path), .started)

        XCTAssertTrue(core.indexStatus().loadedSavedIndex)
        XCTAssertEqual(core.search("receipt", limit: 50).map(\.locator), [receipt])
    }

    func testSavingFailsWithoutADataDirectory() throws {
        let tree = try TempFolder("nosave")
        let core = try XCTUnwrap(Core())
        XCTAssertFalse(core.saveIndex())

        XCTAssertEqual(core.indexFolder(tree.path, dataDirectory: nil), .started)

        XCTAssertFalse(core.saveIndex())
    }

    func testSearchesMayRunWhileTheAppsAreReplacedOnOtherThreads() throws {
        let core = try XCTUnwrap(Core())

        DispatchQueue.concurrentPerform(iterations: 6) { thread in
            for n in 0..<100 {
                if thread == 0 {
                    core.replaceItems(
                        kind: .app, items: [Item(name: "Note Taker \(n)", locator: "/a")])
                } else {
                    XCTAssertLessThanOrEqual(core.search("note", limit: 50).count, 1)
                }
            }
        }

        XCTAssertEqual(core.search("note taker", limit: 50).map(\.name), ["Note Taker 99"])
    }
}

// Instant Answers, the exchange rates and the calculation history.
extension CoreTests {
    func testACalculableQueryHasItsInstantAnswerFirstAheadOfTheApps() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app, items: [Item(name: "Budget 120 + 15%", locator: "/Applications/Budget.app")])

        XCTAssertEqual(
            core.search("120 + 15%", limit: 50),
            [
                SearchResult(
                    name: "138", locator: "120 + 15%", kind: .answer, tier: nil, copied: "138",
                    note: nil, mayShowInField: true),
                SearchResult(
                    name: "Budget 120 + 15%", locator: "/Applications/Budget.app", kind: .app,
                    tier: .substring),
            ])
        XCTAssertEqual(Kind.answer.label, "Answer")
    }

    func testAQueryThatIsNotACalculationHasNoAnswer() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(kind: .app, items: [Item(name: "Safari", locator: "/Applications/Safari.app")])

        XCTAssertEqual(core.search("saf", limit: 50).map(\.kind), [.app])
    }

    func testAnswersAreNotGivenToTheCoreAsItems() throws {
        let core = try XCTUnwrap(Core())

        XCTAssertFalse(core.replaceItems(kind: .answer, items: [Item(name: "2", locator: "1 + 1")]))
    }

    func testExchangeRatesHandedToTheCoreConvertCurrenciesAndNameTheirDate() throws {
        let data = try TempFolder("core-rates")
        let core = try XCTUnwrap(Core())
        XCTAssertFalse(core.exchangeRatesAreDue(), "nowhere to keep them yet")
        XCTAssertTrue(core.setDataDirectory(data.path))
        XCTAssertTrue(core.exchangeRatesAreDue())
        XCTAssertEqual(
            Core.exchangeRatesURL?.absoluteString,
            "https://api.frankfurter.dev/v2/rates?base=EUR")

        XCTAssertTrue(core.acceptExchangeRates(try sampleExchangeRates()))

        XCTAssertFalse(core.exchangeRatesAreDue())
        XCTAssertEqual(
            core.search("100 usd to eur", limit: 50),
            [
                SearchResult(
                    name: "91.87 EUR", locator: "100 usd to eur", kind: .answer, tier: nil,
                    copied: "91.87 EUR", note: "Exchange rates from 3 Dec 2026 · Frankfurter",
                    mayShowInField: true)
            ])
        XCTAssertEqual(core.search("100 usd to npr", limit: 50).first?.name, "14,849.79 NPR")
    }

    func testTheCoreKeepsAnAnswerAtAnOldExchangeRateAsARow() throws {
        let data = try TempFolder("core-rates-old")
        let core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(data.path))
        // The rupee's rate is eight days older than the dollar's.
        let response = """
            [{"date":"2026-12-03","base":"EUR","quote":"USD","rate":1.0885},
            {"date":"2026-11-25","base":"EUR","quote":"NPR","rate":160.0}]
            """
        XCTAssertTrue(core.acceptExchangeRates(Data(response.utf8)))

        let old = try XCTUnwrap(core.search("100 usd to npr", limit: 50).first)

        XCTAssertEqual(old.kind, .answer)
        XCTAssertTrue(old.isChoosable)
        XCTAssertFalse(old.mayShowInField)
    }

    func testTheRegionGivenToTheCoreChoosesWhichRupeeRsMeans() throws {
        let data = try TempFolder("core-region")
        let core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(data.path))
        XCTAssertTrue(core.acceptExchangeRates(try sampleExchangeRates()))
        // Without a region, the Indian rupee: 100 / 100.8 × 1.0885 = 1.0798…
        XCTAssertEqual(core.search("100 rs to usd", limit: 50).first?.name, "1.08 USD")

        XCTAssertTrue(core.setRegion("NP"))

        // In Nepal, the Nepalese rupee: 100 / 161.64 × 1.0885 = 0.6734…
        XCTAssertEqual(core.search("100 rs to usd", limit: 50).first?.name, "0.67 USD")
        XCTAssertFalse(core.setRegion("419"), "a region made of several countries")
        XCTAssertEqual(core.search("100 rs to usd", limit: 50).first?.name, "0.67 USD")
    }

    func testAResponseThatIsNotExchangeRatesIsRefused() throws {
        let data = try TempFolder("core-rates-refused")
        let core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(data.path))

        XCTAssertFalse(core.acceptExchangeRates(Data("<html>502 Bad Gateway</html>".utf8)))
        XCTAssertFalse(core.acceptExchangeRates(Data()))

        XCTAssertTrue(core.exchangeRatesAreDue())
        XCTAssertFalse(core.search("100 usd to eur", limit: 50).contains { $0.kind == .answer })
    }

    func testARecordedCalculationIsRecalledByEqualsAndForgottenWhenCleared() throws {
        let data = try TempFolder("core-history")
        let core = try XCTUnwrap(Core())
        XCTAssertFalse(core.recordCalculation(query: "1 + 1", answer: "2"), "nowhere to keep it")
        XCTAssertTrue(core.setDataDirectory(data.path))

        XCTAssertTrue(core.recordCalculation(query: "120 + 15%", answer: "138"))
        XCTAssertTrue(core.recordCalculation(query: "2^10", answer: "1024"))

        XCTAssertEqual(
            core.search("=", limit: 50),
            [
                SearchResult(
                    name: "1024", locator: "2^10", kind: .answer, tier: nil, copied: "1024",
                    lead: "2^10 ="),
                SearchResult(
                    name: "138", locator: "120 + 15%", kind: .answer, tier: nil, copied: "138",
                    lead: "120 + 15% ="),
            ])
        XCTAssertTrue(core.clearCalculations())
        // With nothing kept, one notice that cannot be chosen says how to keep one.
        let notice = try XCTUnwrap(core.search("=", limit: 50).first)
        XCTAssertEqual(
            core.search("=", limit: 50),
            [
                SearchResult(
                    name: "No calculations yet", locator: "=", kind: .answer, tier: nil,
                    copied: "", note: "Press Return on an answer to keep it here",
                    isChoosable: false)
            ])
        XCTAssertFalse(notice.isChoosable)
    }
}

// The clipboard history: opened with a key, recorded into, listed by the
// clipboard Scope, given back whole and managed.
extension CoreTests {
    /// A clipboard entry as a Result lists it.
    private func entry(
        _ name: String, id: Int64, app: String?, at time: Date, content: ClipboardContentKind,
        type: ClipboardEntryType? = nil, pinned: Bool = false
    ) -> SearchResult {
        SearchResult(
            name: name, locator: "", kind: .clipboard, tier: nil,
            clipboard: ClipboardDetails(
                entryID: id, copiedAt: time, sourceApp: app, content: content,
                type: type ?? (content == .image ? .image : content == .files ? .file : .text),
                hasPicture: content == .image, isPinned: pinned))
    }

    func testACopiedTextIsListedByTheClipboardScopeWithItsAppAndTime() throws {
        let folder = try TempFolder("core-clip-listed")
        let core = try coreWithClipboardHistory(in: folder)
        let time = secondsAgo(300)

        let recorded = core.recordClipboard(
            Copied(
                content: .text("Meet at the north entrance"),
                sourceApp: ClipboardSourceApp(identifier: "com.apple.mail", name: "Mail"),
                copiedAt: time))

        guard case .added(let id) = recorded else { return XCTFail("not added: \(recorded)") }
        XCTAssertEqual(
            core.search("/clipboard ", limit: 50),
            [entry("Meet at the north entrance", id: id, app: "Mail", at: time, content: .text)])
        XCTAssertEqual(Kind.clipboard.label, "Clipboard")
        XCTAssertTrue(try XCTUnwrap(core.search("/c ", limit: 50).first).isChoosable)
    }

    func testEachKindOfContentComesBackWholeFromTheCore() throws {
        let folder = try TempFolder("core-clip-kinds")
        let core = try coreWithClipboardHistory(in: folder)
        let image = try pngImage(width: 3, height: 2)
        let contents: [ClipboardContent] = [
            .text("Meet at the north entrance"),
            .richText(
                plain: "Quarterly summary", html: Data("<b>Quarterly</b> summary".utf8),
                rtf: Data("{\\rtf1 {\\b Quarterly} summary}".utf8)),
            .image(image, format: .png, width: 3, height: 2),
            .files(["/Users/ana/Documents/report.pdf", "/Users/ana/Pictures/Café"]),
        ]

        for (offset, content) in contents.enumerated() {
            let copy = copying(content, in: "Notes", secondsAgo: Double(10 - offset))
            guard case .added(let id) = core.recordClipboard(copy) else {
                return XCTFail("\(content.kind) was not added")
            }
            let whole = try XCTUnwrap(core.clipboardEntry(id))
            XCTAssertEqual(whole.content, content)
            XCTAssertEqual(whole.sourceApp, copy.sourceApp)
            XCTAssertEqual(whole.copiedAt, copy.copiedAt)
        }
        XCTAssertEqual(
            core.search("/clipboard ", limit: 50).map(\.name),
            ["report.pdf, Café", "Image 3 × 2", "Quarterly summary", "Meet at the north entrance"])
        XCTAssertEqual(
            core.search("/clipboard ", limit: 50).compactMap(\.clipboard?.content),
            [.files, .image, .richText, .text])
    }

    func testAClipboardEntrySaysWhatItIsToAPerson() throws {
        let folder = try TempFolder("core-clip-types")
        let core = try coreWithClipboardHistory(in: folder)
        let copies: [(ClipboardContent, ClipboardEntryType, Bool)] = [
            (.text("https://example.com/a.jpg"), .link, false),
            (.text("ana@example.com"), .email, false),
            (.text("#F5A524"), .colour(0xF5A5_24FF), false),
            (.text("let total = sum();"), .code, false),
            (.files(["/a/b.mp4"]), .video, false),
            (.files(["/a/b.mp3"]), .audio, false),
            (.files(["/a/b.pdf"]), .document, false),
            (.files(["/a/b.zip"]), .archive, false),
            (.files(["/a/b.app"]), .app, true),
            (.files(["/a/b.jpg"]), .image, true),
            (.files([folder.path]), .folder, false),
            (.files(["/a/b"]), .file, false),
        ]

        for (content, type, hasPicture) in copies {
            guard case .added = core.recordClipboard(copying(content, in: "Notes")) else {
                return XCTFail("\(content) was not added")
            }
            let listed = core.search("/clipboard ", limit: 50).compactMap(\.clipboard)
            XCTAssertTrue(
                listed.contains { $0.type == type && $0.hasPicture == hasPicture }, "\(content)")
        }
    }

    func testConcealedAndTransientCopiesAreRefusedWithoutTheirContent() throws {
        let folder = try TempFolder("core-clip-refused")
        let core = try coreWithClipboardHistory(in: folder)

        XCTAssertEqual(
            core.recordClipboard(Copied(content: nil, copiedAt: Date(), isConcealed: true)),
            .refusedConcealed)
        XCTAssertEqual(
            core.recordClipboard(Copied(content: nil, copiedAt: Date(), isTransient: true)),
            .refusedTransient)
        XCTAssertEqual(core.recordClipboard(copying(.text(""), in: "Notes")), .refusedEmpty)
        XCTAssertEqual(
            core.search("/clipboard ", limit: 50).map(\.name), ["Nothing copied yet"])
    }

    func testCopyingTheSameAgainMovesItsEntryToTheTop() throws {
        let folder = try TempFolder("core-clip-again")
        let core = try coreWithClipboardHistory(in: folder)
        let first = recordText("copied twice", in: "Notes", secondsAgo: 30, core: core)
        recordText("copied once", in: "Notes", secondsAgo: 20, core: core)

        XCTAssertEqual(
            core.recordClipboard(copying(.text("copied twice"), in: "Safari", secondsAgo: 10)),
            .movedToTop(first))
        XCTAssertEqual(
            core.search("/clipboard ", limit: 50).map(\.name), ["copied twice", "copied once"])
    }

    func testTheClipboardScopeSaysTheHistoryIsOffWhileNoneIsOpen() throws {
        let core = try XCTUnwrap(Core())

        let notice = SearchResult(
            name: "Clipboard history is off", locator: "", kind: .clipboard, tier: nil,
            note: "Turn it on from the Ferrolight menu in the menu bar", isChoosable: false)
        XCTAssertEqual(core.search("/clipboard ", limit: 50), [notice])
        XCTAssertFalse(notice.isChoosable)
        XCTAssertEqual(core.recordClipboard(copying(.text("not kept"), in: "Notes")), .off)
    }

    func testAHistoryMadeWithAnotherKeyIsRefusedUntilItIsErased() throws {
        let folder = try TempFolder("core-clip-other-key")
        let core = try coreWithClipboardHistory(in: folder)
        recordText("kept with the first key", in: "Notes", secondsAgo: 5, core: core)
        core.closeClipboard()
        let otherKey = Data(repeating: 9, count: 32)

        XCTAssertEqual(core.openClipboard(directory: folder.path, key: otherKey), .wrongKey)
        XCTAssertEqual(
            core.openClipboard(directory: folder.path, key: Data(count: 31)), .failed)
        XCTAssertTrue(core.eraseClipboard(directory: folder.path))
        XCTAssertEqual(core.openClipboard(directory: folder.path, key: otherKey), .opened)
        XCTAssertEqual(
            core.search("/clipboard ", limit: 50).map(\.name), ["Nothing copied yet"])
    }

    func testPinningDeletingClearingPausingAndRetentionCrossTheBoundary() throws {
        let folder = try TempFolder("core-clip-managed")
        let core = try coreWithClipboardHistory(in: folder)
        // Listed in the order they are recorded, newest first, as the app
        // records them as they are copied.
        recordText("old note", in: "Notes", secondsAgo: 10 * 86_400, core: core)
        let password = recordText("wifi password", in: "Notes", secondsAgo: 30, core: core)
        let name = recordText("wifi name", in: "Notes", secondsAgo: 20, core: core)

        XCTAssertTrue(core.pinClipboardEntry(password, pinned: true))
        XCTAssertEqual(
            core.search("/clipboard ", limit: 50).map { "\($0.name) \($0.clipboard!.isPinned)" },
            ["wifi password true", "wifi name false", "old note false"])
        XCTAssertTrue(core.deleteClipboardEntry(name))
        XCTAssertNil(core.clipboardEntry(name))
        XCTAssertFalse(core.deleteClipboardEntry(name))
        XCTAssertEqual(core.undoDeleteClipboardEntry(), name)
        XCTAssertNotNil(core.clipboardEntry(name))
        XCTAssertNil(core.undoDeleteClipboardEntry())
        XCTAssertTrue(core.deleteClipboardEntry(name))
        XCTAssertTrue(core.forgetDeletedClipboardEntries())
        XCTAssertNil(core.undoDeleteClipboardEntry())
        XCTAssertTrue(core.setClipboardRetention(days: 7))
        XCTAssertFalse(core.setClipboardRetention(days: 0))
        XCTAssertEqual(core.search("/clipboard ", limit: 50).map(\.name), ["wifi password"])

        XCTAssertTrue(core.setClipboardPaused(true))
        XCTAssertTrue(core.clipboardIsPaused)
        XCTAssertEqual(
            core.recordClipboard(copying(.text("while paused"), in: "Notes")), .refusedPaused)
        XCTAssertTrue(core.setClipboardPaused(false))
        recordText("after resuming", in: "Notes", secondsAgo: 0, core: core)
        XCTAssertTrue(core.clearClipboard())
        XCTAssertEqual(core.search("/clipboard ", limit: 50).map(\.name), ["wifi password"])
        XCTAssertTrue(core.clearClipboardEverything())
        XCTAssertEqual(
            core.search("/clipboard ", limit: 50).map(\.name), ["Nothing copied yet"])
    }
}

// What is learned from what is chosen.
extension CoreTests {
    private func coreWithTexApps() throws -> Core {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: ["Tex", "TextEdit", "Tex Studio"].map {
                Item(name: $0, locator: "/Applications/\($0).app")
            })
        return core
    }

    func testAResultChosenForAQueryIsFirstForItNextTimeAndForgettable() throws {
        let core = try coreWithTexApps()
        XCTAssertEqual(core.search("tex", limit: 50).map(\.name), ["Tex", "TextEdit", "Tex Studio"])
        XCTAssertEqual(core.search("tex", limit: 50).map(\.isForgettable), [false, false, false])
        let studio = try XCTUnwrap(core.search("tex", limit: 50).last)

        XCTAssertTrue(core.recordPick(query: "tex", result: studio))

        XCTAssertEqual(core.search("tex", limit: 50).map(\.name), ["Tex Studio", "Tex", "TextEdit"])
        XCTAssertEqual(core.search("tex", limit: 50).map(\.isForgettable), [true, false, false])
    }

    func testWithNothingTypedTheItemsOpenedMostAreListedForgettableWithoutATier() throws {
        let core = try coreWithTexApps()
        let edit = try XCTUnwrap(core.search("textedit", limit: 50).first)

        XCTAssertTrue(core.recordPick(query: "", result: edit))

        XCTAssertEqual(
            core.search("", limit: 50),
            [
                SearchResult(
                    name: "TextEdit", locator: "/Applications/TextEdit.app", kind: .app, tier: nil,
                    isForgettable: true)
            ])
    }

    func testForgettingAPickPutsItBackAndForgettingEverythingRanksAsOnTheFirstDay() throws {
        let core = try coreWithTexApps()
        let studio = try XCTUnwrap(core.search("tex", limit: 50).last)
        core.recordPick(query: "tex", result: studio)

        XCTAssertTrue(core.forget(query: "tex", result: studio))
        XCTAssertFalse(core.forget(query: "tex", result: studio))
        XCTAssertEqual(core.search("tex", limit: 50).map(\.name), ["Tex", "Tex Studio", "TextEdit"])

        XCTAssertTrue(core.forgetLearned())
        XCTAssertEqual(core.search("tex", limit: 50).map(\.name), ["Tex", "TextEdit", "Tex Studio"])
        XCTAssertEqual(core.search("", limit: 50), [])
    }

    func testForgettingWithNothingTypedTakesAnItemOffTheList() throws {
        let core = try coreWithTexApps()
        let edit = try XCTUnwrap(core.search("textedit", limit: 50).first)
        let chosen = try XCTUnwrap(core.search("tex", limit: 50).last)
        XCTAssertTrue(core.recordPick(query: "", result: edit))
        // Chosen twice, so it is listed first however fast this runs: Frecency
        // counts time in whole seconds.
        XCTAssertTrue(core.recordPick(query: "tex", result: chosen))
        XCTAssertTrue(core.recordPick(query: "tex", result: chosen))
        let studio = try XCTUnwrap(core.search("", limit: 50).first)
        XCTAssertEqual(studio.name, "Tex Studio")

        XCTAssertTrue(core.forget(query: "", result: studio))

        XCTAssertEqual(core.search("", limit: 50).map(\.name), ["TextEdit"])
        XCTAssertEqual(core.search("tex", limit: 50).map(\.name), ["Tex", "TextEdit", "Tex Studio"])
    }

    func testOnlyAppsFilesAndFoldersAreRecordedAsChosen() throws {
        let core = try coreWithTexApps()
        let answer = try XCTUnwrap(core.search("1 + 1", limit: 50).first)
        XCTAssertEqual(answer.kind, .answer)
        XCTAssertFalse(answer.isForgettable)

        XCTAssertFalse(core.recordPick(query: "1 + 1", result: answer))
        XCTAssertFalse(core.forget(query: "1 + 1", result: answer))
        XCTAssertEqual(core.search("", limit: 50), [])
    }

    func testWhatIsLearnedIsKeptInTheDataDirectoryForTheNextCore() throws {
        let data = try TempFolder("learned")
        let before = try coreWithTexApps()
        XCTAssertTrue(before.setDataDirectory(data.path))
        let studio = try XCTUnwrap(before.search("tex", limit: 50).last)
        XCTAssertTrue(before.recordPick(query: "tex", result: studio))

        let after = try coreWithTexApps()
        XCTAssertTrue(after.setDataDirectory(data.path))

        XCTAssertEqual(after.search("tex", limit: 50).first?.name, "Tex Studio")
        XCTAssertTrue(FileManager.default.fileExists(atPath: data.at("learned.txt")))
    }
}

// Scopes, settings pages, Suggestions and Completion.
extension CoreTests {
    private func coreWithSettingsPages() throws -> Core {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: ["Safari", "Safari Technology Preview", "Notes"].map {
                Item(name: $0, locator: "/Applications/\($0).app")
            })
        core.replaceItems(
            kind: .settingsPage,
            items: ["Displays", "Wi-Fi"].map {
                Item(name: $0, locator: "x-apple.systempreferences:\($0)")
            })
        return core
    }

    func testSettingsPagesAreGivenToTheCoreAndComeBackWithTheirOwnKind() throws {
        let core = try coreWithSettingsPages()

        let first = try XCTUnwrap(core.search("wi", limit: 50).first)
        XCTAssertEqual(first.kind, .settingsPage)
        XCTAssertEqual(first.name, "Wi-Fi")
        XCTAssertEqual(first.locator, "x-apple.systempreferences:Wi-Fi")
        XCTAssertEqual(core.search("/settings ", limit: 50).map(\.name), ["Displays", "Wi-Fi"])
        XCTAssertEqual(Kind.settingsPage.label, "Settings")
    }

    func testCommandsAreGivenToTheCoreAndComeBackWithTheirOwnKindInNoScope() throws {
        let core = try coreWithSettingsPages()

        XCTAssertTrue(
            core.replaceItems(
                kind: .command,
                items: [
                    Item(name: "Lock Screen", locator: "lock-screen"),
                    Item(name: "Sleep", locator: "sleep"),
                ]))

        let first = try XCTUnwrap(core.search("lock", limit: 50).first)
        XCTAssertEqual(first.kind, .command)
        XCTAssertEqual(first.name, "Lock Screen")
        XCTAssertEqual(first.locator, "lock-screen")
        XCTAssertEqual(core.search("/settings ", limit: 50).map(\.name), ["Displays", "Wi-Fi"])
        XCTAssertFalse(core.search("/app s", limit: 50).contains { $0.kind == .command })
        XCTAssertEqual(Kind.command.label, "Command")
        XCTAssertTrue(first.isChoosable)
    }

    func testAQueryThatFindsNothingComesBackAsAnOfferToSearchTheWebForIt() throws {
        let core = try coreWithSettingsPages()

        let offered = core.search("rust tauri", limit: 50)

        XCTAssertEqual(offered.count, 1)
        let web = try XCTUnwrap(offered.first)
        XCTAssertEqual(web.kind, .webSearch)
        XCTAssertEqual(web.name, "rust tauri")
        XCTAssertEqual(web.locator, "https://www.google.com/search?q=rust+tauri")
        XCTAssertEqual(web.note, "Google")
        XCTAssertEqual(web.lead, "Search the web for")
        XCTAssertNil(web.tier)
        XCTAssertTrue(web.isChoosable)
        XCTAssertFalse(web.isForgettable)
        XCTAssertFalse(web.kind.isItem)
        XCTAssertEqual(Kind.webSearch.label, "Web")
        // Not an Item: nothing is learned from it.
        XCTAssertFalse(core.recordPick(query: "rust tauri", result: web))
        XCTAssertFalse(core.search("disp", limit: 50).contains { $0.kind == .webSearch })
        XCTAssertFalse(core.search("/settings rust", limit: 50).contains { $0.kind == .webSearch })
    }

    func testAQuicklinkComesBackWithItsWordsOrWithWhatToPutInTheField() throws {
        let core = try XCTUnwrap(Core())

        let search = try XCTUnwrap(core.search("g rust tauri", limit: 50).first)
        XCTAssertEqual(
            search,
            SearchResult(
                name: "Google", locator: "https://www.google.com/search?q=rust%20tauri",
                kind: .quicklink, tier: nil, note: "google.com", words: "rust tauri",
                savedAddress: "https://www.google.com/search?q={query}"))
        XCTAssertTrue(core.recordPick(query: "g rust tauri", result: search))

        let waiting = try XCTUnwrap(core.search("google", limit: 50).first)
        XCTAssertEqual(waiting.kind, .quicklink)
        XCTAssertEqual(waiting.fill, "g ")
        XCTAssertEqual(waiting.note, "g · google.com")
        XCTAssertNil(waiting.words)
        XCTAssertTrue(waiting.kind.isItem)
        XCTAssertEqual(Kind.quicklink.label, "Quicklink")
    }

    func testScopesThatFitEquallyAreOffered() throws {
        let core = try coreWithSettingsPages()

        let offered = core.search("/f", limit: 50).prefix(2)

        XCTAssertEqual(offered.map(\.kind), [.scope, .scope])
        XCTAssertEqual(offered.map(\.name), ["Files", "Folders"])
        XCTAssertEqual(offered.map(\.locator), ["/file ", "/folder "])
        XCTAssertEqual(Kind.scope.label, "Command")
    }

    func testTheResultToSelectIsPastTheScopeOfferedWhenOneFits() throws {
        let core = try XCTUnwrap(Core())
        XCTAssertEqual(core.lookUp("clip", limit: 50).results.first?.name, "Clipboard history")
        XCTAssertEqual(core.lookUp("clip", limit: 50).selected, 0)

        core.replaceItems(
            kind: .app, items: [Item(name: "Clipper", locator: "/Applications/Clipper.app")])
        let found = core.lookUp("clip", limit: 50)

        XCTAssertEqual(found.results.first?.kind, .scope)
        XCTAssertEqual(found.results[found.selected].name, "Clipper")
    }

    func testPastQueriesAreSuggestedAfterTheFirstResultAndCanBeForgotten() throws {
        let core = try coreWithSettingsPages()
        let preview = try XCTUnwrap(core.search("safari tech", limit: 50).first)
        XCTAssertTrue(core.recordPick(query: "safari tech", result: preview))

        let found = core.search("sa", limit: 50)

        XCTAssertEqual(found[0].kind, .app)
        XCTAssertEqual(found[1].kind, .suggestion)
        XCTAssertEqual(found[1].name, "safari tech")
        XCTAssertTrue(found[1].isForgettable)
        XCTAssertTrue(core.forget(query: "sa", result: found[1]))
        XCTAssertFalse(core.search("sa", limit: 50).contains { $0.kind == .suggestion })
    }

    func testTheCompletionComesWithTheResults() throws {
        let core = try coreWithSettingsPages()
        XCTAssertEqual(core.lookUp("saf", limit: 50).completion, "")
        let safari = try XCTUnwrap(core.search("safari", limit: 50).first)

        XCTAssertTrue(core.recordPick(query: "", result: safari))

        XCTAssertEqual(core.lookUp("saf", limit: 50).completion, "ari")
        XCTAssertEqual(core.lookUp("saf ", limit: 50).completion, "")
    }

    func testATypoComesWithTheCorrectionItWasSearchedForAs() throws {
        let core = try coreWithSettingsPages()
        let found = core.lookUp("safrai", limit: 50)

        XCTAssertEqual(found.correction, "safari")
        XCTAssertEqual(found.results.first?.name, "Safari")
        XCTAssertEqual(core.lookUp("saf", limit: 50).correction, "")
    }

    func testTheScopeAQueryIsNarrowedToComesWithTheResults() throws {
        let core = try coreWithSettingsPages()

        XCTAssertEqual(
            core.lookUp("/file report", limit: 50).scope,
            ChosenScope(label: "Files", prefix: "/file "))
        XCTAssertEqual(
            core.lookUp("  /set  disp", limit: 50).scope,
            ChosenScope(label: "Settings pages", prefix: "  /set  "))
        // Words in any script start where the core says, between characters.
        XCTAssertEqual(
            core.lookUp("/app café", limit: 50).scope, ChosenScope(label: "Apps", prefix: "/app "))
        XCTAssertEqual(
            core.lookUp("/clipboard ", limit: 50).scope,
            ChosenScope(label: "Clipboard history", prefix: "/clipboard "))
    }

    func testAScopeStillBeingTypedIsOfferedAndNarrowsNothing() throws {
        let core = try coreWithSettingsPages()

        for query in ["/fi", "/file", "fil"] {
            let found = core.lookUp(query, limit: 50)
            XCTAssertNil(found.scope, query)
            XCTAssertEqual(found.results.first?.kind, .scope, query)
            XCTAssertEqual(found.results.first?.locator, "/file ", query)
        }
    }

    func testAPathOrASlashAloneComesWithNoScope() throws {
        let core = try coreWithSettingsPages()

        for query in ["/usr/local", "/", "safari", ""] {
            XCTAssertNil(core.lookUp(query, limit: 50).scope, query)
        }
    }

    func testTheQueryHistoryCanBePausedAndCleared() throws {
        let core = try coreWithSettingsPages()
        XCTAssertFalse(core.queryHistoryIsPaused)

        core.queryHistoryIsPaused = true
        XCTAssertTrue(core.queryHistoryIsPaused)
        core.queryHistoryIsPaused = false
        let notes = try XCTUnwrap(core.search("notes", limit: 50).first)
        core.recordPick(query: "notes app", result: notes)
        XCTAssertTrue(core.clearQueryHistory())

        XCTAssertFalse(core.search("not", limit: 50).contains { $0.kind == .suggestion })
    }
}
