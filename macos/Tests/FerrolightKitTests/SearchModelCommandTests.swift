import XCTest

@testable import FerrolightKit

/// Commands through the search model: Return runs one, after asking first for
/// Restart, Shut Down and Empty Trash. "Run" is a stand-in that records what it
/// was asked to run, and how many times the panel had been asked to go away
/// by then.
@MainActor
final class SearchModelCommandTests: XCTestCase {
    private var ran: [SystemCommand] = []
    /// For each Command run, how many dismissals had been asked for before it.
    private var dismissalsWhenRun: [Int] = []
    private var opened: [SearchResult] = []
    private var dismissals = 0

    private func makeModel(apps: [String] = ["Safari", "Reminders"]) throws -> SearchModel {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app, items: apps.map { Item(name: $0, locator: "/Applications/\($0).app") })
        XCTAssertTrue(core.replaceItems(kind: .command, items: SystemCommand.items))
        let model = SearchModel(
            core: core, open: { [unowned self] in self.opened.append($0) }, copy: { _ in },
            run: { [unowned self] in
                self.ran.append($0)
                self.dismissalsWhenRun.append(self.dismissals)
            })
        model.onDismiss = { [unowned self] in self.dismissals += 1 }
        return model
    }

    /// Selects the Result named `name` among those for the Query typed.
    private func select(_ name: String, in model: SearchModel) throws {
        let index = try XCTUnwrap(
            model.results.firstIndex { $0.name == name }, "\(name) in \(model.results)")
        model.select(at: index)
    }

    func testACommandIsFoundByItsNameAsACommand() throws {
        let model = try makeModel()

        model.query = "lock"

        XCTAssertEqual(model.selectedResult?.kind, .command)
        XCTAssertEqual(model.selectedResult?.name, "Lock Screen")
    }

    func testReturnOnACommandThatRunsAtOnceAsksToBeDismissedThenRunsIt() throws {
        let model = try makeModel()
        model.query = "sleep"

        model.openSelection()

        XCTAssertEqual(ran, [.sleep])
        XCTAssertEqual(dismissalsWhenRun, [1])
        XCTAssertNil(model.confirming)
        XCTAssertEqual(opened, [])
    }

    func testACommandRunIsLearnedLikeAnAppOpened() throws {
        let model = try makeModel(apps: ["Slack"])
        model.query = "sl"
        try select("Sleep", in: model)

        model.openSelection()
        model.query = ""
        model.query = "sl"

        XCTAssertEqual(model.results.first?.name, "Sleep")
        XCTAssertEqual(model.results.first?.isForgettable, true)
    }

    func testReturnOnRestartAsksFirstAndRunsNothing() throws {
        let model = try makeModel()
        model.query = "restart"

        model.openSelection()

        XCTAssertEqual(model.confirming?.name, "Restart")
        XCTAssertEqual(ran, [])
        XCTAssertEqual(dismissals, 0)
    }

    func testReturnAgainRunsTheCommandAskedAbout() throws {
        let model = try makeModel()
        model.query = "restart"
        model.openSelection()

        model.openSelection()

        XCTAssertEqual(ran, [.restart])
        XCTAssertEqual(dismissalsWhenRun, [1])
        XCTAssertNil(model.confirming)
    }

    func testShutDownAndEmptyTrashAskFirstToo() throws {
        let asking: [(query: String, command: SystemCommand)] = [
            ("shut down", .shutDown), ("empty trash", .emptyTrash),
        ]
        for (query, command) in asking {
            ran = []
            let model = try makeModel()
            model.query = query

            model.openSelection()
            XCTAssertEqual(ran, [], query)
            XCTAssertEqual(model.confirming?.locator, command.rawValue, query)
            model.openSelection()

            XCTAssertEqual(ran, [command], query)
        }
    }

    func testEscCancelsTheQuestionAndKeepsThePanelThenEscAgainDismissesIt() throws {
        let model = try makeModel()
        model.query = "restart"
        model.openSelection()

        model.cancel()

        XCTAssertNil(model.confirming)
        XCTAssertEqual(dismissals, 0)
        XCTAssertEqual(ran, [])
        model.cancel()
        XCTAssertEqual(dismissals, 1)
    }

    func testACommandAskedAboutButNotRunIsNotLearned() throws {
        let model = try makeModel()
        model.query = "restart"
        model.openSelection()
        model.cancel()

        model.query = ""

        XCTAssertEqual(model.results, [])
    }

    func testMovingTheSelectionCancelsTheQuestion() throws {
        let model = try makeModel()
        model.query = "re"
        try select("Restart", in: model)
        model.openSelection()
        XCTAssertNotNil(model.confirming)

        model.selectNext()
        XCTAssertNil(model.confirming)
        try select("Restart", in: model)
        model.openSelection()

        XCTAssertEqual(ran, [])
        XCTAssertNotNil(model.confirming)
    }

    func testTypingCancelsTheQuestion() throws {
        let model = try makeModel()
        model.query = "restar"
        model.openSelection()

        model.query = "restart"
        XCTAssertNil(model.confirming)
        model.openSelection()

        XCTAssertEqual(ran, [])
        XCTAssertNotNil(model.confirming)
    }

    func testTheQuestionStaysWhileTheResultsAreRefreshedWithTheSameCommandSelected() throws {
        let model = try makeModel()
        model.query = "restart"
        model.openSelection()

        model.refresh()

        XCTAssertEqual(model.confirming?.name, "Restart")
        model.openSelection()
        XCTAssertEqual(ran, [.restart])
    }

    func testCancellingTheQuestionLeavesTheQueryAndSelectionAsTheyWere() throws {
        let model = try makeModel()
        model.query = "re"
        try select("Restart", in: model)
        let selected = model.selectedIndex
        model.openSelection()

        model.cancelConfirmation()

        XCTAssertNil(model.confirming)
        XCTAssertEqual(model.query, "re")
        XCTAssertEqual(model.selectedIndex, selected)
        XCTAssertEqual(dismissals, 0)
    }

    func testAClickOnACommandThatAsksFirstAsksTooAndASecondClickRunsIt() throws {
        let model = try makeModel()
        model.query = "restart"

        model.activate(at: 0)
        XCTAssertEqual(model.confirming?.name, "Restart")
        XCTAssertEqual(ran, [])
        model.activate(at: 0)

        XCTAssertEqual(ran, [.restart])
    }
}
