import XCTest

@testable import FerrolightKit

/// What failed, said on the row that failed with the Query kept (rulebook, E8).
/// Everything a Result can be asked to do is a stand-in that fails while
/// `failing` says how.
@MainActor
final class SearchModelFailureTests: XCTestCase {
    private var failing: ActionFailure?
    private var model: SearchModel!
    private var done = 0
    private var dismissals = 0
    private var failuresTold = 0

    private let gone = ActionFailure.gone("Couldn't open Safari")

    override func setUp() async throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: ["Safari", "Safari Technology Preview"].map {
                Item(name: $0, locator: "/Applications/\($0).app")
            })
        XCTAssertTrue(core.replaceItems(kind: .command, items: SystemCommand.items))
        let act = { [unowned self] in
            self.done += 1
            if let failing = self.failing { self.model.fail(failing) }
        }
        model = SearchModel(
            core: core, open: { _ in act() }, copy: { _ in act() }, run: { _ in act() },
            reveal: { _ in act() })
        model.onDismiss = { [unowned self] in self.dismissals += 1 }
        model.onFailure = { [unowned self] in self.failuresTold += 1 }
    }

    private func isLearned(_ query: String) -> Bool {
        model.query = ""
        model.query = query
        return model.results.first?.isForgettable == true
    }

    func testAnAppThatIsGoneKeepsThePanelAndTheQueryAndLearnsNothing() {
        failing = gone
        model.query = "saf"

        model.openSelection()

        XCTAssertEqual(model.failure, gone)
        XCTAssertEqual(failuresTold, 1)
        XCTAssertEqual(dismissals, 0)
        XCTAssertEqual(model.query, "saf")
        XCTAssertFalse(isLearned("saf"))
    }

    func testReturnAgainTriesAgainAndHidesThePanelOnceItWorks() {
        failing = gone
        model.query = "saf"
        model.openSelection()
        failing = nil

        model.openSelection()

        XCTAssertNil(model.failure)
        XCTAssertEqual(done, 2)
        XCTAssertEqual(dismissals, 1)
        XCTAssertTrue(isLearned("saf"))
    }

    func testTypingMovingAwayOrHidingThePanelTakesTheFailureAway() {
        failing = gone
        model.query = "saf"
        model.openSelection()
        model.selectNext()
        XCTAssertNil(model.failure)

        model.selectPrevious()
        model.openSelection()
        XCTAssertNotNil(model.failure)
        model.query = "safa"
        XCTAssertNil(model.failure)

        model.openSelection()
        XCTAssertNotNil(model.failure)
        model.panelHidden()
        XCTAssertNil(model.failure)
    }

    func testRevealingAndCopyingThatFailKeepThePanelAndLearnNothing() {
        failing = gone
        for action in [ResultAction.revealInFinder, .copyPath, .copyName] {
            model.query = "saf"

            model.perform(action)

            XCTAssertEqual(model.failure, gone, "\(action)")
            XCTAssertEqual(dismissals, 0, "\(action)")
            XCTAssertFalse(isLearned("saf"), "\(action)")
        }
    }

    func testWhatWasCopiedIsToldBeforeThePanelHidesAndOnlyWhenItWas() {
        var told: [String] = []
        model.onCopied = { [unowned self] in told.append("\($0), \(self.dismissals) dismissals") }
        failing = ActionFailure.notCopied("138")
        model.query = "120 + 15%"
        model.openSelection()
        XCTAssertEqual(told, [])
        failing = nil

        model.openSelection()
        model.query = "saf"
        model.openSelection()
        for action in [ResultAction.copyPath, .copyName] {
            model.query = "saf"
            model.perform(action)
        }

        XCTAssertEqual(
            told, ["138, 0 dismissals", "/Applications/Safari.app, 2 dismissals", "Safari, 3 dismissals"])
    }

    func testAnAnswerThatCouldNotBeCopiedKeepsThePanel() {
        failing = ActionFailure.notCopied("138")
        model.query = "120 + 15%"

        model.openSelection()

        XCTAssertEqual(model.failure?.what, "Couldn't copy 138")
        XCTAssertEqual(dismissals, 0)
    }

    func testACommandThatFailsLaterIsSaidOnItsRowWhenThePanelComesBack() throws {
        let failure = try XCTUnwrap(ActionFailure.of(.sleep))
        model.query = "sleep"
        model.openSelection()
        let hidden = Date()
        model.panelHidden(at: hidden)

        model.fail(failure, at: SystemCommand.sleep.rawValue)
        // However late: the row that failed is kept to say so.
        model.panelShowing(at: hidden.addingTimeInterval(SearchModel.keepsQueryFor + 1))

        XCTAssertEqual(failuresTold, 1)
        XCTAssertEqual(model.failure, failure)
        XCTAssertEqual(model.query, "sleep")
        XCTAssertEqual(model.selectedResult?.name, "Sleep")
    }

    func testALateFailureIsNotSaidOnceSomethingElseWasTypedOrChosen() throws {
        let failure = try XCTUnwrap(ActionFailure.of(.sleep))
        model.query = "sleep"
        model.openSelection()
        model.query = "saf"
        model.fail(failure, at: SystemCommand.sleep.rawValue)
        XCTAssertNil(model.failure)

        model.openSelection()
        model.fail(failure, at: SystemCommand.sleep.rawValue)
        XCTAssertNil(model.failure)
        XCTAssertEqual(failuresTold, 0)
    }

    func testAnAppNoLongerThereIsNotOpenedNorRevealedAndSaysSo() {
        let app = SearchResult(
            name: "Safari", locator: "/Applications/Not there.app", kind: .app, tier: .exactName)
        var said: [ActionFailure] = []

        AppController.open(app) { said.append($0) }
        AppController.reveal(app) { said.append($0) }

        XCTAssertEqual(said, [gone, .gone("Couldn't show Safari in Finder")])
    }

    func testAQuicklinkNoAppOpensSaysSoWithoutItsWords() {
        let link = SearchResult(
            name: "Vault", locator: "ferrolight-test-no-app://search?q=secret", kind: .quicklink,
            tier: nil)
        var said: [ActionFailure] = []

        AppController.open(link) { said.append($0) }

        XCTAssertEqual(
            said,
            [
                ActionFailure(
                    what: "Couldn't open Vault",
                    why: "No app on this Mac opens ferrolight-test-no-app: addresses")
            ])
    }
}
