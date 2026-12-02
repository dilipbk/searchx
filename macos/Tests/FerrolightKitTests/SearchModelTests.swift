import XCTest

@testable import FerrolightKit

/// The search model: what typing, the arrow keys, Enter and Esc do, without a
/// window. "Open" is a stand-in that records what it was asked to open.
@MainActor
final class SearchModelTests: XCTestCase {
    private var opened: [SearchResult] = []
    private var dismissals = 0

    private func makeModel(apps: [String]) throws -> SearchModel {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app, items: apps.map { Item(name: $0, locator: "/Applications/\($0).app") })
        let model = SearchModel(core: core, open: { [unowned self] in self.opened.append($0) })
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

    func testAQueryWithNoMatchesShowsNoResults() throws {
        let model = try makeModel(apps: ["Safari", "Notes"])

        model.query = "zqx"

        XCTAssertEqual(model.results, [])
        XCTAssertNil(model.selectedResult)
    }

    func testAtMostFiftyResultsAreShown() throws {
        let model = try makeModel(apps: (1...60).map { "App \($0)" })

        model.query = "app"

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
        model.query = "zqx"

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
        let model = SearchModel(core: core, open: { _ in })
        model.query = "sa"

        core.replaceItems(kind: .app, items: [Item(name: "Sandbox", locator: "/Applications/Sandbox.app")])
        model.refresh()

        XCTAssertEqual(model.results.map(\.name), ["Sandbox"])
        XCTAssertEqual(model.selectedIndex, 0)
    }
}
