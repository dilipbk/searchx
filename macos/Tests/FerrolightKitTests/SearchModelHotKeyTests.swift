import XCTest

@testable import FerrolightKit

/// What pressing the hotkey of an Item or a Quicklink does (ADR 0020), whatever
/// app is in front: what Return does on it, or what the panel shows for it.
/// Opening, running and hiding are stand-ins that record what they were asked.
@MainActor
final class SearchModelHotKeyTests: XCTestCase {
    private var core: Core!
    private var model: SearchModel!
    private var opened: [String] = []
    private var ran: [SystemCommand] = []
    private var dismissals = 0
    private var shows = 0
    private var failing: ActionFailure?
    /// The app in front, which its hotkey hides.
    private var inFront: String?

    private let gone = SearchResult(
        name: "Photoshop was not found", locator: "", kind: .app, tier: nil,
        note: "It was moved or removed, or its drive is not connected", isChoosable: false)

    override func setUp() async throws {
        core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: ["Safari", "Notes"].map {
                Item(name: $0, locator: "/Applications/\($0).app")
            })
        XCTAssertTrue(core.replaceItems(kind: .command, items: SystemCommand.items))
        let fail = { [unowned self] in
            if let failing = self.failing { self.model.fail(failing) }
        }
        model = SearchModel(
            core: core,
            open: { [unowned self] in
                self.opened.append($0.name)
                fail()
            }, copy: { _ in },
            run: { [unowned self] in
                XCTAssertEqual(self.dismissals, 1, "the app the person was in is in front")
                self.ran.append($0)
            },
            hideIfInFront: { [unowned self] in $0.name == self.inFront })
        model.onDismiss = { [unowned self] in self.dismissals += 1 }
        model.onShow = { [unowned self] in self.shows += 1 }
    }

    private func result(_ name: String) throws -> SearchResult {
        try XCTUnwrap(core.search(name, limit: 5).first { $0.name == name }, name)
    }

    func testAnAppIsOpenedAsAUseOfItAndTheQueryKeptIsLeftAsItIs() throws {
        model.query = "saf"

        model.press(try result("Notes"))

        XCTAssertEqual(opened, ["Notes"])
        XCTAssertEqual(dismissals, 1)
        XCTAssertEqual(shows, 0)
        XCTAssertEqual(model.query, "saf")
        XCTAssertEqual(model.results.first?.name, "Safari")
        XCTAssertEqual(core.search("", limit: 5).map(\.name), ["Notes"])
        XCTAssertFalse(try result("Notes").isForgettable, "nothing was typed to learn from")
    }

    func testTheAppInFrontIsHiddenInsteadAndNotCountedAsAUse() throws {
        inFront = "Notes"

        model.press(try result("Notes"))

        XCTAssertEqual(opened, [])
        XCTAssertEqual(dismissals, 1)
        XCTAssertEqual(core.search("", limit: 5).map(\.name), [])
    }

    func testACommandRunsOnceThePanelIsGone() throws {
        model.press(try result("Sleep"))

        XCTAssertEqual(ran, [.sleep])
        XCTAssertEqual(shows, 0)
    }

    func testACommandThatAsksIsShownAloneAskingAndOnlyReturnRunsIt() throws {
        model.query = "saf"
        let restart = try result("Restart")

        for press in 1...2 {
            model.press(restart)
            XCTAssertEqual(ran, [], "its keys never run it")
            XCTAssertEqual(shows, press)
            XCTAssertEqual(model.query, "")
            XCTAssertEqual(model.results.map(\.name), ["Restart"])
            XCTAssertEqual(model.confirming?.name, "Restart")
        }
        // As the panel does once it is shown.
        model.panelShowing()
        model.refresh()
        XCTAssertEqual(model.confirming?.name, "Restart")

        model.openSelection()
        XCTAssertEqual(ran, [.restart])
    }

    func testEscOnWhatAHotkeyShowedGoesBackToTheAppInFront() throws {
        model.press(try result("Restart"))
        model.cancel()
        XCTAssertEqual(dismissals, 1)
        XCTAssertEqual(ran, [])
    }

    func testAnItemThatIsGoneIsNamedInANoticeUntilSomethingIsTyped() {
        model.press(gone)

        XCTAssertEqual(shows, 1)
        XCTAssertEqual(model.results.map(\.name), ["Photoshop was not found"])
        model.panelShowing()
        model.refresh()
        XCTAssertEqual(model.results.map(\.name), ["Photoshop was not found"])
        model.openSelection()
        XCTAssertEqual(opened, [])
        XCTAssertEqual(dismissals, 0)

        model.query = "saf"
        XCTAssertEqual(model.results.first?.name, "Safari")
        model.query = ""
        XCTAssertEqual(model.results.map(\.name), [])
    }

    func testWhatAHotkeyShowedIsGoneTheNextTimeThePanelIsShown() {
        model.press(gone)
        model.panelHidden()

        model.panelShowing()

        XCTAssertEqual(model.results.map(\.name), [])
    }

    func testAQuicklinkThatWaitsForItsWordsIsShownWithItsKeywordInTheField() throws {
        model.press(try result("Google"))

        XCTAssertEqual(shows, 1)
        XCTAssertEqual(model.query, "g ")
        XCTAssertEqual(opened, [])
        XCTAssertEqual(dismissals, 0)
    }

    func testWhatCannotBeOpenedIsShownAloneSayingWhyAndReturnTriesAgain() throws {
        failing = .gone("Couldn't open Notes")
        model.press(try result("Notes"))

        XCTAssertEqual(model.failure, failing)
        XCTAssertEqual(model.results.map(\.name), ["Notes"])
        XCTAssertEqual(model.selectedIndex, 0)
        XCTAssertEqual(dismissals, 0)
        XCTAssertEqual(core.search("", limit: 5).map(\.name), [], "not a use of it")

        failing = nil
        model.openSelection()
        XCTAssertEqual(opened, ["Notes", "Notes"])
        XCTAssertEqual(dismissals, 1)
        XCTAssertNil(model.failure)
    }

    func testACommandThatFailsLaterIsShownAloneSayingWhy() throws {
        model.press(try result("Sleep"))

        model.fail(.gone("Couldn't sleep"), at: "another")
        XCTAssertNil(model.failure, "it is about something else")
        model.fail(.gone("Couldn't sleep"), at: "sleep")

        XCTAssertNotNil(model.failure)
        XCTAssertEqual(model.results.map(\.name), ["Sleep"])
    }
}
