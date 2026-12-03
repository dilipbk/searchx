import XCTest

@testable import FerrolightKit

/// The boundary between Swift and the core, seen through the Swift wrapper. The
/// ranking rules themselves are specified in Rust; these only prove that data
/// crosses the boundary intact in both directions.
final class CoreTests: XCTestCase {
    func testLinkedCoreReportsTheExpectedABIVersion() {
        XCTAssertEqual(Core.abiVersion, Core.expectedABIVersion)
        XCTAssertEqual(Core.abiVersion, 5)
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

        XCTAssertEqual(core.search("safari", limit: 50), [])
        XCTAssertEqual(core.search("notes", limit: 50).map(\.locator), ["/Applications/Notes.app"])
    }

    func testTheLimitCapsTheNumberOfResults() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: ["Notes", "Notes Two", "Notes Three"].map { Item(name: $0, locator: "/\($0)") })

        XCTAssertEqual(core.search("notes", limit: 2).count, 2)
    }

    func testAnEmptyQueryHasNoResults() throws {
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
                    note: nil),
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
                    copied: "91.87 EUR", note: "Exchange rates from 3 Dec 2026 · Frankfurter")
            ])
        XCTAssertEqual(core.search("100 usd to npr", limit: 50).first?.name, "14,849.79 NPR")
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
        XCTAssertEqual(core.search("100 usd to eur", limit: 50), [])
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
                    copied: "", note: "Press Return on an answer to keep it here")
            ])
        XCTAssertFalse(notice.isChoosable)
    }
}
