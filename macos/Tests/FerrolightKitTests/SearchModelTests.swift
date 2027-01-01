import XCTest

@testable import FerrolightKit

/// The search model: what typing, the arrow keys, Enter and Esc do, without a
/// window. "Open" and "copy" are stand-ins that record what they were asked to
/// open and copy.
@MainActor
final class SearchModelTests: XCTestCase {
    private var opened: [SearchResult] = []
    private var copied: [String] = []
    private var dismissals = 0

    private func makeModel(apps: [String]) throws -> SearchModel {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app, items: apps.map { Item(name: $0, locator: "/Applications/\($0).app") })
        let model = SearchModel(
            core: core, open: { [unowned self] in self.opened.append($0) },
            copy: { [unowned self] in self.copied.append($0) })
        model.onDismiss = { [unowned self] in self.dismissals += 1 }
        return model
    }

    private func safari() -> SearchResult {
        SearchResult(
            name: "Safari", locator: "/Applications/Safari.app", kind: .app, tier: .namePrefix)
    }

    func testTypingAQueryShowsTheCoresResultsInRankedOrderWithTheFirstSelected() throws {
        let model = try makeModel(apps: ["Notes Helper", "Safari", "Notes"])

        model.query = "notes"

        XCTAssertEqual(model.results.map(\.name), ["Notes", "Notes Helper"])
        XCTAssertEqual(model.selectedIndex, 0)
        XCTAssertEqual(model.selectedResult?.name, "Notes")
    }

    func testAnEmptyQueryShowsNoResultsAndSelectsNothing() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])
        model.query = "saf"

        model.query = ""

        XCTAssertEqual(model.results, [])
        XCTAssertNil(model.selectedIndex)
    }

    func testAQueryWithNoMatchesOffersOnlyToSearchTheWebForIt() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])

        model.query = "zqx"

        XCTAssertEqual(model.results.map(\.kind), [.webSearch])
        XCTAssertEqual(model.selectedResult?.name, "zqx")
    }

    func testAScopeWithNoMatchesShowsNoResults() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])

        model.query = "/app zqx"

        XCTAssertEqual(model.results, [])
        XCTAssertNil(model.selectedResult)
    }

    func testAtMostFiftyResultsAreShown() throws {
        let model = try makeModel(apps: (1...60).map { "App \($0)" })

        model.query = "ap"

        XCTAssertEqual(model.results.count, 50)
    }

    func testTheDownArrowSelectsTheNextResultAndStopsAtTheLast() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper", "Notes Three"])
        model.query = "notes"

        model.selectNext()
        XCTAssertEqual(model.selectedIndex, 1)
        model.selectNext()
        model.selectNext()
        model.selectNext()

        XCTAssertEqual(model.selectedIndex, 2)
        XCTAssertEqual(model.selectedResult?.name, "Notes Helper")
    }

    func testTheUpArrowSelectsThePreviousResultAndStopsAtTheFirst() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper"])
        model.query = "notes"
        model.selectNext()

        model.selectPrevious()
        model.selectPrevious()

        XCTAssertEqual(model.selectedIndex, 0)
    }

    func testTheArrowsDoNothingWithoutResults() throws {
        let model = try makeModel(apps: ["Safari"])

        model.selectNext()
        model.selectPrevious()

        XCTAssertNil(model.selectedIndex)
    }

    func testChangingTheQuerySelectsTheFirstResultAgain() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper"])
        model.query = "notes"
        model.selectNext()

        model.query = "notes h"

        XCTAssertEqual(model.selectedIndex, 0)
        XCTAssertEqual(model.selectedResult?.name, "Notes Helper")
    }

    func testEnterOpensTheSelectedResultAndThenAsksToBeDismissed() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])
        model.query = "saf"

        model.openSelection()

        XCTAssertEqual(opened, [safari()])
        XCTAssertEqual(copied, [])
        XCTAssertEqual(dismissals, 1)
    }

    func testEnterOpensTheResultTheArrowsMovedTo() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper"])
        model.query = "notes"
        model.selectNext()

        model.openSelection()

        XCTAssertEqual(opened.map(\.name), ["Notes Helper"])
    }

    func testEnterWithNoResultsOpensNothingAndStaysOpen() throws {
        let model = try makeModel(apps: ["Safari"])
        model.query = "/app zqx"

        model.openSelection()

        XCTAssertEqual(opened, [])
        XCTAssertEqual(dismissals, 0)
    }

    func testEscAsksToBeDismissedWithoutOpening() throws {
        let model = try makeModel(apps: ["Safari"])
        model.query = "saf"

        model.cancel()

        XCTAssertEqual(opened, [])
        XCTAssertEqual(dismissals, 1)
    }

    func testRefreshingAfterTheAppsChangeShowsTheNewResultsForTheSameQuery() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(kind: .app, items: [Item(name: "Safari", locator: "/Applications/Safari.app")])
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        model.query = "sa"

        core.replaceItems(kind: .app, items: [Item(name: "Sandbox", locator: "/Applications/Sandbox.app")])
        model.refresh()

        XCTAssertEqual(model.results.map(\.name), ["Sandbox"])
        XCTAssertEqual(model.selectedIndex, 0)
    }

    /// A model over a core holding `apps` and indexing `tree`, once the index is
    /// in line with it.
    private func makeModel(apps: [String], indexing tree: TempFolder) throws -> (
        SearchModel, Core
    ) {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app, items: apps.map { Item(name: $0, locator: "/Applications/\($0).app") })
        XCTAssertEqual(core.indexFolder(tree.path, dataDirectory: nil), .started)
        waitUntilWatching(core)
        let model = SearchModel(
            core: core, open: { [unowned self] in self.opened.append($0) },
            copy: { [unowned self] in self.copied.append($0) })
        model.onDismiss = { [unowned self] in self.dismissals += 1 }
        return (model, core)
    }

    func testFilesAndFoldersAreShownBesideAppsInTheOrderTheCoreRanksThem() throws {
        let tree = try TempFolder("model-mixed")
        try tree.folder("Notes")
        try tree.file("Documents/Notes.txt")
        let (model, core) = try makeModel(apps: ["Notes", "Safari"], indexing: tree)

        model.query = "notes"

        XCTAssertEqual(model.results, core.search("notes", limit: SearchModel.resultLimit))
        XCTAssertEqual(
            model.results.map { "\($0.kind.label) \($0.name)" },
            ["App Notes", "Folder Notes", "File Notes.txt"])
        XCTAssertEqual(model.selectedIndex, 0)
    }

    func testEnterOnAFileOpensItWithItsKindAndFullPath() throws {
        let tree = try TempFolder("model-file")
        let receipt = try tree.file("Documents/Taxes/receipt 2024.pdf")
        let (model, _) = try makeModel(apps: ["Safari"], indexing: tree)
        model.query = "receipt"

        model.openSelection()

        XCTAssertEqual(opened.map(\.kind), [.file])
        XCTAssertEqual(opened.map(\.locator), [receipt])
        XCTAssertEqual(dismissals, 1)
    }

    func testEnterOnAFolderOpensItWithItsKindAndFullPath() throws {
        let tree = try TempFolder("model-folder")
        try tree.file("Documents/Taxes/receipt 2024.pdf")
        let (model, _) = try makeModel(apps: ["Safari"], indexing: tree)
        model.query = "taxes"

        model.openSelection()

        XCTAssertEqual(opened.map(\.kind), [.folder])
        XCTAssertEqual(opened.map(\.locator), [tree.at("Documents/Taxes")])
    }

    func testEnterOpensTheFileTheArrowsMovedTo() throws {
        let tree = try TempFolder("model-arrows")
        let report = try tree.file("Reports/report.pdf")
        let (model, _) = try makeModel(apps: ["Reporter"], indexing: tree)
        model.query = "report"
        let fileRow = try XCTUnwrap(model.results.firstIndex { $0.kind == .file })
        XCTAssertGreaterThan(fileRow, 0)

        for _ in 0..<fileRow { model.selectNext() }
        model.openSelection()

        XCTAssertEqual(opened.map(\.kind), [.file])
        XCTAssertEqual(opened.map(\.locator), [report])
    }

    func testRefreshingWhileTheIndexFillsShowsTheFilesFoundSinceTheQueryWasTyped() throws {
        let tree = try TempFolder("model-fills")
        let receipt = try tree.file("receipt.pdf")
        let core = try XCTUnwrap(Core())
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        model.query = "receipt"
        XCTAssertEqual(model.results.map(\.kind), [.webSearch])

        XCTAssertEqual(core.indexFolder(tree.path, dataDirectory: nil), .started)
        waitUntilWatching(core)
        model.refresh()

        XCTAssertEqual(model.results.map(\.locator), [receipt])
        XCTAssertEqual(model.selectedIndex, 0)
    }

    func testRefreshingKeepsTheSelectedResultSelectedWhereverTheCoreNowRanksIt() throws {
        let core = try XCTUnwrap(Core())
        let apps = { (names: [String]) in
            _ = core.replaceItems(
                kind: .app, items: names.map { Item(name: $0, locator: "/Applications/\($0).app") })
        }
        apps(["Notes", "Notes Helper"])
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        model.query = "notes"
        model.selectNext()

        apps(["Notes", "Notes App", "Notes Helper"])
        model.refresh()

        XCTAssertEqual(model.results.map(\.name), ["Notes", "Notes App", "Notes Helper"])
        XCTAssertEqual(model.selectedResult?.name, "Notes Helper")
    }

    func testRefreshingSelectsTheFirstResultWhenTheSelectedOneIsGone() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: ["Notes", "Notes Helper"].map { Item(name: $0, locator: "/Applications/\($0).app") })
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        model.query = "notes"
        model.selectNext()

        core.replaceItems(
            kind: .app,
            items: ["Notes", "Notes Two"].map { Item(name: $0, locator: "/Applications/\($0).app") })
        model.refresh()

        XCTAssertEqual(model.selectedIndex, 0)
        XCTAssertEqual(model.selectedResult?.name, "Notes")
    }
}

// Instant Answers and past calculations.
extension SearchModelTests {
    /// A core holding `apps`, with a model over it whose "open" and "copy"
    /// record what they are given.
    private func makeCoreAndModel(apps: [String]) throws -> (Core, SearchModel) {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app, items: apps.map { Item(name: $0, locator: "/Applications/\($0).app") })
        let model = SearchModel(
            core: core, open: { [unowned self] in self.opened.append($0) },
            copy: { [unowned self] in self.copied.append($0) })
        model.onDismiss = { [unowned self] in self.dismissals += 1 }
        return (core, model)
    }

    func testACalculationShowsTheCoresResultsInOrderWithTheInstantAnswerFirstAndSelected() throws {
        let (core, model) = try makeCoreAndModel(apps: ["Budget 120 + 15%", "Safari"])

        model.query = "120 + 15%"

        XCTAssertEqual(model.results, core.search("120 + 15%", limit: SearchModel.resultLimit))
        XCTAssertEqual(
            model.results.map { "\($0.kind.label) \($0.name)" },
            ["Answer 138", "App Budget 120 + 15%"])
        XCTAssertEqual(model.selectedIndex, 0)
        XCTAssertEqual(model.selectedResult?.copied, "138")
    }

    func testEnterOnAnInstantAnswerCopiesItsTextAndAsksToBeDismissedWithoutOpening() throws {
        let (_, model) = try makeCoreAndModel(apps: ["Budget 120 + 15%"])
        model.query = "120 + 15%"

        model.openSelection()

        XCTAssertEqual(copied, ["138"])
        XCTAssertEqual(opened, [])
        XCTAssertEqual(dismissals, 1)
    }

    func testEnterOnAnAppBelowAnInstantAnswerOpensItAndCopiesNothing() throws {
        let (_, model) = try makeCoreAndModel(apps: ["Budget 120 + 15%"])
        model.query = "120 + 15%"
        model.selectNext()

        model.openSelection()

        XCTAssertEqual(opened.map(\.name), ["Budget 120 + 15%"])
        XCTAssertEqual(copied, [])
    }

    func testACopiedCalculationIsRecalledNewestFirstByEquals() throws {
        let data = try TempFolder("model-recall")
        let (core, model) = try makeCoreAndModel(apps: [])
        XCTAssertTrue(core.setDataDirectory(data.path))
        for query in ["120 + 15%", "15% of 80"] {
            model.query = query
            model.openSelection()
        }

        model.query = "="

        XCTAssertEqual(
            model.results,
            [
                SearchResult(
                    name: "12", locator: "15% of 80", kind: .answer, tier: nil, copied: "12",
                    lead: "15% of 80 ="),
                SearchResult(
                    name: "138", locator: "120 + 15%", kind: .answer, tier: nil, copied: "138",
                    lead: "120 + 15% ="),
            ])
        XCTAssertEqual(model.selectedIndex, 0)
    }

    func testEnterOnARecalledCalculationCopiesItsAnswerAgainAndMovesItToTheTop() throws {
        let data = try TempFolder("model-recall-again")
        let (core, model) = try makeCoreAndModel(apps: [])
        XCTAssertTrue(core.setDataDirectory(data.path))
        for query in ["120 + 15%", "15% of 80"] {
            model.query = query
            model.openSelection()
        }
        copied = []
        model.query = "="
        model.selectNext()

        model.openSelection()

        XCTAssertEqual(copied, ["138"])
        model.query = "="
        XCTAssertEqual(model.results.map(\.lead), ["120 + 15% =", "15% of 80 ="])
    }

    func testDownFromAnInstantAnswerSelectsTheNextResultAndUpReturnsToTheAnswer() throws {
        let (_, model) = try makeCoreAndModel(apps: ["Budget 120 + 15%"])
        model.query = "120 + 15%"

        model.selectNext()
        XCTAssertEqual(model.selectedResult?.name, "Budget 120 + 15%")
        model.selectPrevious()

        XCTAssertEqual(model.selectedIndex, 0)
        XCTAssertEqual(model.selectedResult?.kind, .answer)
    }

    /// The one Result `=` shows while no calculation is kept.
    private var noCalculations: SearchResult {
        SearchResult(
            name: "No calculations yet", locator: "=", kind: .answer, tier: nil, copied: "",
            note: "Press Return on an answer to keep it here", isChoosable: false)
    }

    func testWithNoCalculationKeptEqualsShowsOneRowSayingHowToKeepOne() throws {
        let data = try TempFolder("model-recall-empty")
        let (core, model) = try makeCoreAndModel(apps: [])
        XCTAssertTrue(core.setDataDirectory(data.path))

        model.query = "="

        XCTAssertEqual(model.results, [noCalculations])
        XCTAssertFalse(model.results[0].isChoosable)
    }

    func testReturnAndAClickOnTheRowSayingHowToKeepACalculationDoNothing() throws {
        let data = try TempFolder("model-recall-empty-choose")
        let (core, model) = try makeCoreAndModel(apps: [])
        XCTAssertTrue(core.setDataDirectory(data.path))
        model.query = "="

        model.openSelection()
        model.activate(at: 0)

        XCTAssertEqual(copied, [])
        XCTAssertEqual(opened, [])
        XCTAssertEqual(dismissals, 0)
        XCTAssertEqual(core.search("=", limit: SearchModel.resultLimit), [noCalculations])
    }

    func testClickingAnInstantAnswerKeepsItsCalculationForEquals() throws {
        let data = try TempFolder("model-recall-click-answer")
        let (core, model) = try makeCoreAndModel(apps: [])
        XCTAssertTrue(core.setDataDirectory(data.path))
        model.query = "120 + 15%"

        model.activate(at: 0)

        XCTAssertEqual(copied, ["138"])
        model.query = "="
        XCTAssertEqual(model.results.map(\.lead), ["120 + 15% ="])
    }

    func testShowingTheCalculationHistoryTypesEqualsSoItIsListedAtOnce() throws {
        let data = try TempFolder("model-show-history")
        let (core, model) = try makeCoreAndModel(apps: ["Safari"])
        XCTAssertTrue(core.setDataDirectory(data.path))
        model.query = "120 + 15%"
        model.openSelection()
        model.query = "saf"

        model.showCalculationHistory()

        XCTAssertEqual(model.query, "=")
        XCTAssertEqual(model.results.map(\.lead), ["120 + 15% ="])
        XCTAssertEqual(model.selectedIndex, 0)
    }

    func testACurrencyConversionIsAnsweredWithTheRatesHandedToTheCore() throws {
        let data = try TempFolder("model-rates")
        let (core, model) = try makeCoreAndModel(apps: [])
        XCTAssertTrue(core.setDataDirectory(data.path))
        XCTAssertTrue(core.acceptExchangeRates(try sampleExchangeRates()))

        model.query = "100 usd to npr"

        XCTAssertEqual(model.selectedResult?.name, "14,849.79 NPR")
        XCTAssertEqual(
            model.selectedResult?.note, "Exchange rates from 3 Dec 2026 · Frankfurter")
    }
}

// The mouse: the pointer selects a Result by its position, and a click opens or
// copies it as Enter does.
extension SearchModelTests {
    func testSelectingAResultByItsPositionSelectsIt() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper", "Notes Three"])
        model.query = "notes"

        model.select(at: 2)

        XCTAssertEqual(model.selectedIndex, 2)
        XCTAssertEqual(model.selectedResult, model.results[2])
    }

    func testSelectingAPositionPastTheLastSelectsTheLastAndBeforeTheFirstTheFirst() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper", "Notes Three"])
        model.query = "notes"

        model.select(at: 7)
        XCTAssertEqual(model.selectedIndex, 2)
        model.select(at: -1)

        XCTAssertEqual(model.selectedIndex, 0)
    }

    func testSelectingAPositionDoesNothingWithoutResults() throws {
        let model = try makeModel(apps: ["Safari"])
        model.query = "/app zqx"

        model.select(at: 0)

        XCTAssertNil(model.selectedIndex)
    }

    func testActivatingAResultSelectsAndOpensItThenAsksToBeDismissed() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper"])
        model.query = "notes"

        model.activate(at: 1)

        XCTAssertEqual(model.selectedIndex, 1)
        XCTAssertEqual(opened, [model.results[1]])
        XCTAssertEqual(copied, [])
        XCTAssertEqual(dismissals, 1)
    }

    func testActivatingAnInstantAnswerCopiesItAndAsksToBeDismissedWithoutOpening() throws {
        let (_, model) = try makeCoreAndModel(apps: ["Budget 120 + 15%"])
        model.query = "120 + 15%"
        model.selectNext()

        model.activate(at: 0)

        XCTAssertEqual(copied, ["138"])
        XCTAssertEqual(opened, [])
        XCTAssertEqual(dismissals, 1)
    }

    func testActivatingARecalledCalculationCopiesItsAnswerAgainAndMovesItToTheTop() throws {
        let data = try TempFolder("model-recall-click")
        let (core, model) = try makeCoreAndModel(apps: [])
        XCTAssertTrue(core.setDataDirectory(data.path))
        for query in ["120 + 15%", "15% of 80"] {
            model.query = query
            model.openSelection()
        }
        copied = []
        model.query = "="

        model.activate(at: 1)

        XCTAssertEqual(copied, ["138"])
        model.query = "="
        XCTAssertEqual(model.results.map(\.lead), ["120 + 15% =", "15% of 80 ="])
    }

    func testActivatingAPositionOutsideTheResultsDoesNothing() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper"])
        model.query = "notes"
        model.selectNext()

        model.activate(at: 2)
        model.activate(at: -1)

        XCTAssertEqual(model.selectedIndex, 1)
        XCTAssertEqual(opened, [])
        XCTAssertEqual(copied, [])
        XCTAssertEqual(dismissals, 0)
    }
}

// The clipboard history: what the clipboard Scope shows, and what Return,
// Option-Return, a click, Command-P and Command-Delete do. Pasting is a
// stand-in that records what it was asked to paste, and when.
@MainActor
final class SearchModelClipboardTests: XCTestCase {
    /// What the model asked for, in order: "dismiss", or "paste" with the
    /// entry's id and whether formatting is kept.
    private var asked: [String] = []
    private var opened: [SearchResult] = []
    private var folder: TempFolder?

    /// A model over a core with the apps `apps` and a clipboard history holding
    /// "wifi password" (the oldest), "invoice 2291" and "call the plumber" (the
    /// newest), from Notes, Mail and Messages; returns it with the core and the
    /// entries' ids, oldest first.
    private func makeModel(apps: [String] = []) throws -> (SearchModel, Core, [Int64]) {
        let folder = try TempFolder("model-clip")
        self.folder = folder
        let core = try coreWithClipboardHistory(in: folder)
        core.replaceItems(
            kind: .app, items: apps.map { Item(name: $0, locator: "/Applications/\($0).app") })
        let ids = [
            recordText("wifi password", in: "Notes", secondsAgo: 300, core: core),
            recordText("invoice 2291", in: "Mail", secondsAgo: 200, core: core),
            recordText("call the plumber", in: "Messages", secondsAgo: 100, core: core),
        ]
        let model = SearchModel(
            core: core, open: { [unowned self] in self.opened.append($0) }, copy: { _ in },
            paste: { [unowned self] in
                self.asked.append(
                    "paste \($0.entryID) \($0.keepsFormatting ? "formatted" : "plain")")
            })
        model.onDismiss = { [unowned self] in self.asked.append("dismiss") }
        return (model, core, ids)
    }

    func testTheClipboardScopeListsTheCoresEntriesNewestFirstWithTheFirstSelected() throws {
        let (model, core, _) = try makeModel()

        model.query = "/clipboard "

        XCTAssertEqual(model.results, core.search("/clipboard ", limit: SearchModel.resultLimit))
        XCTAssertEqual(
            model.results.map(\.name), ["call the plumber", "invoice 2291", "wifi password"])
        XCTAssertEqual(model.results.map(\.kind.label), ["Clipboard", "Clipboard", "Clipboard"])
        XCTAssertEqual(model.selectedIndex, 0)
    }

    func testSlashCAndASpaceListsTheClipboardEntries() throws {
        let (model, _, _) = try makeModel(apps: ["Calendar", "Contacts"])

        model.query = "/c "

        XCTAssertEqual(
            model.results.map(\.name), ["call the plumber", "invoice 2291", "wifi password"])
        XCTAssertTrue(model.results.allSatisfy { $0.kind == .clipboard })
    }

    func testWordsAfterTheScopeFilterTheEntries() throws {
        let (model, _, _) = try makeModel()

        model.query = "/c invoice"

        XCTAssertEqual(model.results.map(\.name), ["invoice 2291"])
    }

    func testReturnOnAnEntryAsksToBeDismissedThenPastesItAsPlainText() throws {
        let (model, _, ids) = try makeModel()
        model.query = "/clipboard "
        model.selectNext()

        model.openSelection()

        XCTAssertEqual(asked, ["dismiss", "paste \(ids[1]) plain"])
        XCTAssertEqual(opened, [])
    }

    func testOptionReturnOnAnEntryPastesItWithItsFormatting() throws {
        let (model, _, ids) = try makeModel()
        model.query = "/clipboard "

        model.openSelection(keepingFormatting: true)

        XCTAssertEqual(asked, ["dismiss", "paste \(ids[2]) formatted"])
    }

    func testClickingAnEntryPastesItAsReturnDoes() throws {
        let (model, _, ids) = try makeModel()
        model.query = "/clipboard "

        model.activate(at: 2)

        XCTAssertEqual(model.selectedIndex, 2)
        XCTAssertEqual(asked, ["dismiss", "paste \(ids[0]) plain"])
    }

    func testOptionReturnOnAnAppOpensItAsReturnDoes() throws {
        let (model, _, _) = try makeModel(apps: ["Safari"])
        model.query = "saf"

        model.openSelection(keepingFormatting: true)

        XCTAssertEqual(opened.map(\.name), ["Safari"])
        XCTAssertEqual(asked, ["dismiss"])
    }

    func testNothingIsPastedFromANoticeAndTheMenuItemTypesTheClipboardScope() throws {
        let core = try XCTUnwrap(Core())
        let model = SearchModel(
            core: core, open: { _ in }, copy: { _ in },
            paste: { [unowned self] _ in self.asked.append("paste") })
        model.onDismiss = { [unowned self] in self.asked.append("dismiss") }
        model.query = "saf"
        XCTAssertFalse(model.showsClipboardHistory)

        model.showClipboardHistory()

        XCTAssertTrue(model.showsClipboardHistory)
        XCTAssertEqual(model.query, "/clipboard ")
        XCTAssertEqual(model.results.map(\.name), ["Clipboard history is off"])
        model.openSelection()
        model.activate(at: 0)
        XCTAssertFalse(model.togglePinOfSelection())
        XCTAssertFalse(model.deleteSelection())
        XCTAssertEqual(asked, [])
    }

    func testCommandPPinsTheSelectedEntryWhichStaysSelectedAtTheTop() throws {
        let (model, _, _) = try makeModel()
        model.query = "/clipboard "
        model.select(at: 2)

        XCTAssertTrue(model.togglePinOfSelection())

        XCTAssertEqual(
            model.results.map(\.name), ["wifi password", "call the plumber", "invoice 2291"])
        XCTAssertEqual(model.selectedIndex, 0)
        XCTAssertEqual(model.selectedResult?.clipboard?.isPinned, true)
    }

    func testCommandPOnAPinnedEntryUnpinsItWhichStaysSelectedWhereItNowIs() throws {
        let (model, _, _) = try makeModel()
        model.query = "/clipboard "
        model.select(at: 2)
        model.togglePinOfSelection()

        XCTAssertTrue(model.togglePinOfSelection())

        XCTAssertEqual(
            model.results.map(\.name), ["call the plumber", "invoice 2291", "wifi password"])
        XCTAssertEqual(model.selectedIndex, 2)
        XCTAssertEqual(model.selectedResult?.clipboard?.isPinned, false)
    }

    func testCommandDeleteDeletesTheSelectedEntryAndSelectsTheOneThatTookItsPlace() throws {
        let (model, core, ids) = try makeModel()
        model.query = "/clipboard "
        model.select(at: 1)

        XCTAssertTrue(model.deleteSelection())

        XCTAssertEqual(model.results.map(\.name), ["call the plumber", "wifi password"])
        XCTAssertEqual(model.selectedResult?.name, "wifi password")
        XCTAssertNil(core.clipboardEntry(ids[1]))
    }

    func testCommandDeleteOnTheLastEntrySelectsTheNewLast() throws {
        let (model, _, _) = try makeModel()
        model.query = "/clipboard "
        model.select(at: 2)

        model.deleteSelection()

        XCTAssertEqual(model.results.map(\.name), ["call the plumber", "invoice 2291"])
        XCTAssertEqual(model.selectedIndex, 1)
    }

    func testCommandZPutsDeletedEntriesBackLastFirstAndSelectsThem() throws {
        let (model, _, _) = try makeModel()
        var told = 0
        model.onDeleted = { told += 1 }
        model.query = "/clipboard "
        XCTAssertFalse(model.undoDelete())
        model.select(at: 1)
        model.deleteSelection()
        model.deleteSelection()
        XCTAssertEqual(model.results.map(\.name), ["call the plumber"])
        XCTAssertEqual(model.deletedToUndo, 2)
        XCTAssertEqual(told, 2)

        XCTAssertTrue(model.undoDelete())
        XCTAssertEqual(model.selectedResult?.name, "wifi password")
        XCTAssertTrue(model.undoDelete())

        XCTAssertEqual(
            model.results.map(\.name), ["call the plumber", "invoice 2291", "wifi password"])
        XCTAssertEqual(model.selectedIndex, 1)
        XCTAssertEqual(model.deletedToUndo, 0)
        XCTAssertFalse(model.undoDelete())
    }

    func testTypingHidingThePanelOrAFewSecondsEndTheOfferToUndoADelete() throws {
        let (model, core, _) = try makeModel()
        var timers: [(seconds: TimeInterval, end: @MainActor () -> Void)] = []
        var stopped = 0
        model.startUndoTimer = { seconds, end in
            timers.append((seconds, end))
            return { stopped += 1 }
        }
        let ends: [() -> Void] = [
            { model.edit(fieldText: "wifi") }, { model.panelHidden() }, { _ = timers.last?.end() },
        ]
        for (count, end) in ends.enumerated() {
            model.query = "/clipboard "
            XCTAssertTrue(model.deleteSelection())
            XCTAssertEqual(timers.count, count + 1)
            XCTAssertEqual(timers.last?.seconds, 5)

            end()

            XCTAssertEqual(model.deletedToUndo, 0)
            XCTAssertEqual(stopped, count + 1)
            XCTAssertNil(core.undoDeleteClipboardEntry(), "the core forgot it")
        }
    }

    func testPinningAndDeletingDoNothingWhenAnAppIsSelected() throws {
        let (model, core, _) = try makeModel(apps: ["Safari"])
        model.query = "saf"

        XCTAssertFalse(model.togglePinOfSelection())
        XCTAssertFalse(model.deleteSelection())

        XCTAssertEqual(core.search("/clipboard ", limit: 50).count, 3)
        XCTAssertEqual(model.results.map(\.name), ["Safari"])
    }
}

// What the core learns from what is chosen, and forgetting it.
extension SearchModelTests {
    func testEnterTellsTheCoreWhatWasChosenSoTheSameQueryPutsItFirstNextTime() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper"])
        model.query = "notes"
        model.selectNext()

        model.openSelection()
        model.query = ""
        model.query = "notes"

        XCTAssertEqual(opened.map(\.name), ["Notes Helper"])
        XCTAssertEqual(model.results.map(\.name), ["Notes Helper", "Notes"])
        XCTAssertEqual(model.results.map(\.isForgettable), [true, false])
        XCTAssertEqual(model.selectedResult?.name, "Notes Helper")
    }

    func testWithNothingTypedTheAppsOpenedMostAreListedWithNoneSelected() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])
        model.query = "saf"
        model.openSelection()

        model.query = ""

        XCTAssertEqual(model.results.map(\.name), ["Safari"])
        XCTAssertNil(model.selectedIndex)
        model.openSelection()
        XCTAssertEqual(opened.map(\.name), ["Safari"])
        XCTAssertEqual(dismissals, 1)
    }

    func testWithNothingTypedTheDownArrowSelectsTheFirstAndEnterOpensIt() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])
        model.query = "saf"
        model.openSelection()
        model.query = ""

        model.selectNext()

        XCTAssertEqual(model.selectedResult?.name, "Safari")
        model.openSelection()
        XCTAssertEqual(opened.map(\.name), ["Safari", "Safari"])
    }

    func testWithNothingTypedTheUpArrowSelectsNothing() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])
        model.query = "saf"
        model.openSelection()
        model.query = ""

        model.selectPrevious()

        XCTAssertNil(model.selectedIndex)
    }

    func testWithNothingTypedNothingIsSelectedAfterTheListIsAskedForAgain() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])
        model.query = "saf"
        model.openSelection()
        model.query = ""

        model.refresh()

        XCTAssertNil(model.selectedIndex)
        model.selectNext()
        model.refresh()
        XCTAssertEqual(model.selectedResult?.name, "Safari")
    }

    func testTypingAfterNothingTypedSelectsTheFirstResultAgain() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])
        model.query = "saf"
        model.openSelection()
        model.query = ""

        model.query = "n"

        XCTAssertEqual(model.selectedResult?.name, "Notes")
    }

    func testWithNothingTypedAndNothingSelectedThereIsNothingToActOnOrForget() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])
        model.query = "saf"
        model.openSelection()
        model.query = ""

        XCTAssertFalse(model.toggleActions())
        XCTAssertFalse(model.forgetSelection())
        XCTAssertEqual(model.results.map(\.name), ["Safari"])
    }

    func testShownAgainWithNothingTypedThePanelOpensWithNothingSelected() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])
        model.query = "saf"
        model.openSelection()
        model.query = ""
        model.selectNext()
        let hidden = Date()
        model.panelHidden(at: hidden)

        model.panelShowing(at: hidden.addingTimeInterval(10))

        XCTAssertEqual(model.results.map(\.name), ["Safari"])
        XCTAssertNil(model.selectedIndex)
    }

    func testReopenedAfterAMinuteThePanelOpensWithNothingSelected() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])
        model.query = "saf"
        model.openSelection()
        let hidden = Date()
        model.panelHidden(at: hidden)

        model.panelShowing(at: hidden.addingTimeInterval(SearchModel.keepsQueryFor + 1))

        XCTAssertEqual(model.results.map(\.name), ["Safari"])
        XCTAssertNil(model.selectedIndex)
    }

    func testForgettingAPickedSelectionPutsItBackWhereItMatchesStillSelected() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper"])
        model.query = "notes"
        model.selectNext()
        model.openSelection()
        model.query = "notes"
        XCTAssertEqual(model.selectedResult?.name, "Notes Helper")

        XCTAssertTrue(model.forgetSelection())

        XCTAssertEqual(model.results.map(\.name), ["Notes", "Notes Helper"])
        XCTAssertEqual(model.selectedResult?.name, "Notes Helper")
        XCTAssertEqual(model.selectedResult?.isForgettable, false)
    }

    func testForgettingWithNothingTypedTakesTheSelectionOffTheListAndSelectsTheNext() throws {
        let model = try makeModel(apps: ["Safari", "Notes", "Mail"])
        for app in ["mail", "notes", "notes", "safari", "safari", "safari"] {
            model.query = app
            model.openSelection()
        }
        model.query = ""
        XCTAssertEqual(model.results.map(\.name), ["Safari", "Notes", "Mail"])
        model.selectNext()
        model.selectNext()

        XCTAssertTrue(model.forgetSelection())

        XCTAssertEqual(model.results.map(\.name), ["Safari", "Mail"])
        XCTAssertEqual(model.selectedResult?.name, "Mail")
    }

    func testForgettingDoesNothingWhenNothingLearnedPutTheSelectionThere() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper"])
        model.query = "notes"

        XCTAssertFalse(model.forgetSelection())
        XCTAssertEqual(model.results.map(\.name), ["Notes", "Notes Helper"])
    }

    func testForgettingEverythingLearnedRanksAsOnTheFirstDay() throws {
        let model = try makeModel(apps: ["Notes", "Notes Helper"])
        model.query = "notes"
        model.selectNext()
        model.openSelection()
        model.query = "notes"

        model.forgetEverythingLearned()

        XCTAssertEqual(model.results.map(\.name), ["Notes", "Notes Helper"])
        model.query = ""
        XCTAssertEqual(model.results, [])
    }
}

// Suggestions and settings pages.
extension SearchModelTests {
    func testChoosingAScopeOfferedPutsItsQueryInTheFieldAndKeepsThePanel() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])
        model.query = "/f"
        XCTAssertEqual(model.selectedResult?.kind, .scope)

        model.openSelection()

        XCTAssertEqual(model.query, "/file ")
        XCTAssertEqual(opened, [])
        XCTAssertEqual(dismissals, 0)
    }

    func testEnterOnASettingsPageOpensItAndRemembersTheChoice() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .settingsPage,
            items: [Item(name: "Displays", locator: "x-apple.systempreferences:Displays")])
        let model = SearchModel(
            core: core, open: { [unowned self] in self.opened.append($0) },
            copy: { [unowned self] in self.copied.append($0) })
        model.query = "disp"

        model.openSelection()
        model.query = ""

        XCTAssertEqual(opened.map(\.kind), [.settingsPage])
        XCTAssertEqual(model.results.map(\.name), ["Displays"])
    }

    // Scopes offered, entered and left.

    func testAScopeEndedByASpaceIsAChipAndTheFieldHoldsTheWordsAfterIt() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])

        model.query = "/app saf"

        XCTAssertEqual(model.chip, ChosenScope(label: "Apps", prefix: "/app "))
        XCTAssertEqual(model.fieldText, "saf")
        XCTAssertEqual(model.results.map(\.name), ["Safari"])
    }

    func testAPathOrSeveralScopesAreNoChip() throws {
        let model = try makeModel(apps: ["Safari"])

        for query in ["/usr/local", "/Applications/Safari.app", "/a", "/"] {
            model.query = query
            XCTAssertNil(model.chip, query)
            XCTAssertEqual(model.fieldText, query)
        }
    }

    func testASlashAloneOffersEveryScope() throws {
        let model = try makeModel(apps: ["Safari"])

        model.edit(fieldText: "/")

        XCTAssertEqual(
            model.results.prefix(12).map(\.name),
            [
                "Apps", "Files", "Folders", "Documents", "Images", "Videos", "Audio",
                "Settings pages", "Quicklinks", "Snippets", "Open windows",
                "Clipboard history",
            ])
        XCTAssertTrue(model.results.prefix(12).allSatisfy { $0.kind == .scope })
        XCTAssertEqual(model.selectedResult?.locator, "/app ")
    }

    func testLettersThatChooseAScopeStayInTheFieldUntilASpace() throws {
        let model = try makeModel(apps: ["Safari"])
        for letters in ["/a", "/ap", "/u", "/us"] {
            model.edit(fieldText: letters)
            XCTAssertNil(model.chip, letters)
            XCTAssertEqual(model.fieldText, letters)
        }

        model.edit(fieldText: "/ap ")

        XCTAssertEqual(model.chip, ChosenScope(label: "Apps", prefix: "/ap "))
        XCTAssertEqual(model.fieldText, "")
        XCTAssertEqual(model.results.map(\.name), ["Safari"])

        model.edit(fieldText: " ")

        XCTAssertEqual(model.chip?.label, "Apps")
        XCTAssertEqual(model.fieldText, "")
    }

    func testBackspaceAfterAScopeNamedWithASlashPutsItsLettersBack() throws {
        let model = try makeModel(apps: ["Safari"])
        model.edit(fieldText: "/ap ")

        XCTAssertTrue(model.removeScope())

        XCTAssertEqual(model.query, "/ap")
        XCTAssertNil(model.chip)
        XCTAssertEqual(model.fieldText, "/ap")
    }

    func testTabEntersTheScopeOfferedAndBackspacePutsBackWhatWasTyped() throws {
        let model = try makeModel(apps: ["Safari"])
        model.edit(fieldText: "clip")
        XCTAssertNil(model.chip)
        XCTAssertEqual(model.fieldText, "clip")
        XCTAssertEqual(model.results.first?.name, "Clipboard history")
        XCTAssertEqual(model.completion, "board")

        XCTAssertTrue(model.enterScope())

        XCTAssertEqual(model.chip?.label, "Clipboard history")
        XCTAssertEqual(model.fieldText, "")
        XCTAssertFalse(model.results.contains { $0.kind == .scope })
        XCTAssertEqual(dismissals, 0)

        XCTAssertTrue(model.removeScope())
        XCTAssertEqual(model.query, "clip")
        XCTAssertNil(model.chip)

        XCTAssertTrue(model.enterScope())
        model.edit(fieldText: "inv")
        XCTAssertTrue(model.removeScope())
        XCTAssertEqual(model.query, "clip inv")
    }

    func testEscInAScopeGoesBackToWhatWasTypedThenAsksToBeDismissed() throws {
        let model = try makeModel(apps: ["Safari"])
        model.edit(fieldText: "clip")
        model.enterScope()
        model.edit(fieldText: "inv")

        model.cancel()
        XCTAssertEqual(model.query, "clip")
        XCTAssertNil(model.chip)
        XCTAssertEqual(dismissals, 0)

        model.cancel()
        XCTAssertEqual(dismissals, 1)
    }

    func testEscAsksToBeDismissedWhenTheScopeWasNotTyped() throws {
        let model = try makeModel(apps: ["Safari"])
        model.edit(fieldText: "clip")
        model.enterScope()
        model.showClipboardHistory()

        model.cancel()

        XCTAssertEqual(dismissals, 1)
    }

    func testAResultThatFitsIsSelectedUnderTheScopeOfferedAndReturnOpensIt() throws {
        let model = try makeModel(apps: ["Photos"])
        model.edit(fieldText: "photo")

        XCTAssertEqual(model.results.first?.name, "Images")
        XCTAssertEqual(model.selectedResult?.name, "Photos")

        model.openSelection()
        XCTAssertEqual(opened.map(\.name), ["Photos"])
    }

    func testWithNothingBetterFoundTheScopeIsSelectedAndReturnEntersIt() throws {
        let model = try makeModel(apps: ["Safari"])
        model.edit(fieldText: "clip")
        XCTAssertEqual(model.selectedResult?.kind, .scope)

        model.openSelection()

        XCTAssertEqual(model.chip?.label, "Clipboard history")
        XCTAssertEqual(dismissals, 0)
        XCTAssertEqual(opened, [])
    }

    func testTabEntersTheScopeSelectedWithTheArrows() throws {
        let model = try makeModel(apps: ["Safari"])
        model.edit(fieldText: "/")
        model.selectNext()

        XCTAssertTrue(model.enterScope())

        XCTAssertEqual(model.chip?.label, "Files")
        model.edit(fieldText: "rep")
        XCTAssertTrue(model.removeScope())
        // "/" only named the Scope, so the words stand alone.
        XCTAssertEqual(model.query, "rep")
    }

    func testTabEntersNothingWhenNoScopeIsOffered() throws {
        let model = try makeModel(apps: ["Safari"])
        model.edit(fieldText: "safa")

        XCTAssertFalse(model.enterScope())
        XCTAssertEqual(model.query, "safa")
    }

    func testEditingTheFieldKeepsTheChip() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])
        model.query = "/app "

        model.edit(fieldText: "not")

        XCTAssertEqual(model.query, "/app not")
        XCTAssertEqual(model.chip?.label, "Apps")
        XCTAssertEqual(model.results.map(\.name), ["Notes"])
    }

    func testBackspaceAtTheStartRemovesTheChipKeepingTheWords() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])
        model.query = "/app saf"

        XCTAssertTrue(model.removeScope())

        XCTAssertEqual(model.query, "saf")
        XCTAssertNil(model.chip)
        XCTAssertEqual(model.fieldText, "saf")
        XCTAssertFalse(model.removeScope())
        XCTAssertEqual(model.query, "saf")
    }

    func testReturnOnAScopeOfferedEntersIt() throws {
        let model = try makeModel(apps: ["Safari"])
        model.query = "/f"
        XCTAssertEqual(model.selectedResult?.locator, "/file ")

        model.openSelection()

        XCTAssertEqual(model.chip?.label, "Files")
        XCTAssertEqual(model.fieldText, "")
        XCTAssertEqual(dismissals, 0)
    }

    // Completion.

    func testTabTypesTheCompletionOfAQueryWhoseFirstResultWasChosenBefore() throws {
        let model = try makeModel(apps: ["Terminal", "TextEdit"])
        model.query = "ter"
        XCTAssertEqual(model.completion, "")
        XCTAssertFalse(model.acceptCompletion())
        model.query = "term"
        model.openSelection()

        model.query = "ter"
        XCTAssertEqual(model.completion, "minal")
        XCTAssertTrue(model.acceptCompletion())

        XCTAssertEqual(model.query, "terminal")
        XCTAssertEqual(model.completion, "")
        XCTAssertEqual(model.selectedResult?.name, "Terminal")
    }

    func testTheCompletionWithinAScopeFinishesTheWordsAfterTheChip() throws {
        let model = try makeModel(apps: ["Terminal", "TextEdit"])
        model.query = "/app term"
        model.openSelection()

        model.query = "/app ter"
        XCTAssertEqual(model.completion, "minal")
        model.acceptCompletion()

        XCTAssertEqual(model.query, "/app terminal")
        XCTAssertEqual(model.fieldText, "terminal")
    }

    // Correction.

    func testATypoShowsTheResultsOfTheCorrectionTheCoreSearchedFor() throws {
        let model = try makeModel(apps: ["Safari", "Safari Technology Preview", "Calculator"])

        model.query = "safrai"

        XCTAssertEqual(model.correction, "safari")
        XCTAssertEqual(model.query, "safrai")
        XCTAssertEqual(model.results.map(\.name), ["Safari", "Safari Technology Preview"])
        XCTAssertEqual(model.selectedIndex, 0)
    }

    func testTheKeysMoveOverTheResultsUnderTheCorrectionAlone() throws {
        let model = try makeModel(apps: ["Safari", "Safari Technology Preview"])
        model.query = "safrai"

        model.selectNext()
        XCTAssertEqual(model.selectedIndex, 1)
        model.selectPrevious()
        model.selectPrevious()
        XCTAssertEqual(model.selectedIndex, 0)
        model.openSelection()

        XCTAssertEqual(opened.map(\.name), ["Safari"])
    }

    func testAQueryFoundAsTypedHasNoCorrection() throws {
        let model = try makeModel(apps: ["Safari"])
        model.query = "safrai"
        XCTAssertEqual(model.correction, "safari")

        model.query = "saf"

        XCTAssertEqual(model.correction, "")
    }

    // Reopening.

    func testReopenedWithinAMinuteTheQueryIsKept() throws {
        let model = try makeModel(apps: ["Safari"])
        let hidden = Date()
        model.query = "saf"
        model.panelHidden(at: hidden)

        model.panelShowing(at: hidden.addingTimeInterval(59))

        XCTAssertEqual(model.query, "saf")
        XCTAssertEqual(model.results.map(\.name), ["Safari"])
    }

    func testReopenedAfterAMinuteThePanelStartsEmpty() throws {
        let model = try makeModel(apps: ["Safari"])
        let hidden = Date()
        model.query = "saf"
        model.panelHidden(at: hidden)

        model.panelShowing(at: hidden.addingTimeInterval(61))

        XCTAssertEqual(model.query, "")
        XCTAssertEqual(model.results, [])
    }

    func testReopenedWithAScopeTheWholeQueryIsWrittenOutSoTypingReplacesIt() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])
        let hidden = Date()
        model.query = "/app saf"
        model.panelHidden(at: hidden)

        model.panelShowing(at: hidden.addingTimeInterval(5))

        XCTAssertNil(model.chip)
        XCTAssertEqual(model.fieldText, "/app saf")
        // Typing over the selected Query replaces all of it.
        model.edit(fieldText: "n")
        XCTAssertEqual(model.query, "n")
        XCTAssertNil(model.chip)
    }

    func testReopenedWithAScopeAndEditedItBecomesAChipAgain() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])
        let hidden = Date()
        model.query = "/app saf"
        model.panelHidden(at: hidden)
        model.panelShowing(at: hidden.addingTimeInterval(5))

        model.edit(fieldText: "/app safa")

        XCTAssertEqual(model.chip?.label, "Apps")
        XCTAssertEqual(model.fieldText, "safa")
    }

    func testAHistoryShownFromTheMenuIsKeptHoweverLongThePanelWasHidden() throws {
        let model = try makeModel(apps: ["Safari"])
        let hidden = Date()
        model.query = "saf"
        model.panelHidden(at: hidden)

        model.showClipboardHistory()
        model.panelShowing(at: hidden.addingTimeInterval(3600))
        XCTAssertEqual(model.query, "/clipboard ")
        XCTAssertEqual(model.chip?.label, "Clipboard history")

        model.panelHidden(at: hidden)
        model.showCalculationHistory()
        model.panelShowing(at: hidden.addingTimeInterval(3600))
        XCTAssertEqual(model.query, "=")
    }
}

// Quicklinks, found by their Keyword (ADR 0019).
extension SearchModelTests {
    func testReturnOnAQuicklinkOpensItsAddressWithTheWordsTypedForIt() throws {
        let model = try makeModel(apps: ["Safari"])
        model.query = "g rust tauri"

        model.openSelection()

        XCTAssertEqual(opened.map(\.kind), [.quicklink])
        XCTAssertEqual(opened.map(\.locator), ["https://www.google.com/search?q=rust%20tauri"])
        XCTAssertEqual(dismissals, 1)
    }

    func testAQuicklinkChosenBeforeItsWordsPutsItsKeywordInTheFieldAndThePanelStays() throws {
        let model = try makeModel(apps: ["Safari"])
        model.query = "google"
        XCTAssertEqual(model.selectedResult?.kind, .quicklink)

        model.openSelection()

        XCTAssertEqual(model.query, "g ")
        XCTAssertEqual(opened, [])
        XCTAssertEqual(dismissals, 0)
    }
}

// The offer to search the web, last when a Query finds nothing on this device.
extension SearchModelTests {
    func testEnterOnTheWebSearchOpensItThenAsksToBeDismissed() throws {
        let model = try makeModel(apps: ["Safari"])
        model.query = "rust tauri"

        model.openSelection()

        XCTAssertEqual(opened.map(\.kind), [.webSearch])
        XCTAssertEqual(opened.map(\.locator), ["https://www.google.com/search?q=rust+tauri"])
        XCTAssertEqual(dismissals, 1)
        XCTAssertEqual(copied, [])
    }

    func testAWebSearchChosenIsNotLearned() throws {
        let model = try makeModel(apps: ["Safari"])
        model.query = "rust tauri"
        model.openSelection()

        model.query = ""
        XCTAssertEqual(model.results, [])
        model.query = "rust tauri"
        XCTAssertEqual(model.results.map(\.kind), [.webSearch])
        XCTAssertEqual(model.selectedResult?.isForgettable, false)
        XCTAssertFalse(model.forgetSelection())
    }

    func testAClickOnTheWebSearchOpensItToo() throws {
        let model = try makeModel(apps: ["Safari"])
        model.query = "rust tauri"

        model.activate(at: 0)

        XCTAssertEqual(opened.map(\.kind), [.webSearch])
        XCTAssertEqual(dismissals, 1)
    }
}
