import XCTest

@testable import FerrolightKit

/// The Tip in the Preview's place (ADR 0013, issue #196): when the model asks
/// the core for one, when it gives way to a Selected Result, and the timer that
/// brings the next. Which Tip comes next is the core's (TipTests); the model
/// only asks.
@MainActor
final class SearchModelTipTests: XCTestCase {
    private var data: TempFolder?
    /// The timers the model started, each with its period and its tick.
    private var timers: [(period: TimeInterval, tick: @MainActor () -> Void)] = []
    private var stoppedTimers = 0
    private var reducesMotion = false

    /// A model whose core has opened Safari with nothing typed, so that with
    /// nothing typed Safari is listed and none is selected, the Preview on.
    private func makeModel(preview: Bool = true) throws -> SearchModel {
        let data = try TempFolder("model-tip")
        self.data = data
        let core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(data.path))
        core.replaceItems(
            kind: .app,
            items: ["Safari", "Notes"].map { Item(name: $0, locator: "/Applications/\($0).app") })
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        model.reducesMotion = { [unowned self] in self.reducesMotion }
        model.startTipTimer = { [unowned self] period, tick in
            self.timers.append((period, tick))
            return { [unowned self] in self.stoppedTimers += 1 }
        }
        model.query = "saf"
        model.openSelection()
        model.query = ""
        if preview { model.togglePreview() }
        XCTAssertEqual(model.results.map(\.name), ["Safari"])
        return model
    }

    private var runningTimers: Int { timers.count - stoppedTimers }

    func testThePanelOpeningWithNothingSelectedShowsTheFirstTip() throws {
        let model = try makeModel()
        XCTAssertNil(model.tip, "no Tip is asked for before the panel shows")

        model.panelShowing()

        XCTAssertTrue(model.hasTipPlace)
        XCTAssertEqual(model.tip?.tip.sign, .slash)
        XCTAssertEqual(model.tip?.tip.title, "Narrow with /")
        XCTAssertEqual(model.tip?.changesInMotion, false, "the first Tip of an opening is there at once")
        XCTAssertTrue(model.tipMoves)
        XCTAssertEqual(timers.map(\.period), [7])
    }

    func testEvery7SecondsTheNextTipChangesInMotion() throws {
        let model = try makeModel()
        model.panelShowing()

        timers[0].tick()

        XCTAssertEqual(model.tip?.tip.sign, .keyword)
        XCTAssertEqual(model.tip?.changesInMotion, true)
        timers[0].tick()
        XCTAssertEqual(model.tip?.tip.sign, .equals)
        XCTAssertEqual(runningTimers, 1)
    }

    func testSelectingAResultReplacesTheTipAtOnceAndItComesBackWhenNoneIsSelected() throws {
        let model = try makeModel()
        model.panelShowing()
        timers[0].tick()

        model.selectNext()

        XCTAssertNil(model.tip)
        XCTAssertFalse(model.hasTipPlace)
        XCTAssertFalse(model.tipMoves)
        XCTAssertEqual(runningTimers, 0, "no timer runs while a Result is selected")

        // Typing selects the first Result; clearing it selects none again.
        model.query = "no"
        XCTAssertNil(model.tip)
        model.query = ""

        XCTAssertEqual(model.tip?.tip.sign, .keyword, "the same Tip, not the next")
        XCTAssertEqual(model.tip?.changesInMotion, false)
        XCTAssertEqual(runningTimers, 1)
    }

    func testEachOpeningGoesOnToTheNextTip() throws {
        let model = try makeModel()
        model.panelShowing()
        model.panelHidden()

        model.panelShowing()

        XCTAssertEqual(model.tip?.tip.sign, .keyword)
        XCTAssertEqual(model.tip?.changesInMotion, false)
    }

    func testNothingRunsWhileThePanelIsHidden() throws {
        let model = try makeModel()
        model.panelShowing()

        model.panelHidden()

        XCTAssertNil(model.tip)
        XCTAssertFalse(model.tipMoves)
        XCTAssertEqual(runningTimers, 0)
        // A tick already on its way brings nothing.
        timers[0].tick()
        XCTAssertNil(model.tip)
    }

    func testWithThePreviewOffThereIsNoTip() throws {
        let model = try makeModel(preview: false)
        model.panelShowing()

        XCTAssertNil(model.tip)
        XCTAssertTrue(timers.isEmpty)

        model.togglePreview()

        XCTAssertEqual(model.tip?.tip.sign, .slash)
        model.togglePreview()
        XCTAssertNil(model.tip)
        XCTAssertEqual(runningTimers, 0)
    }

    func testTheListCommandKOpensKeepsThePreviewOnItsResult() throws {
        let model = try makeModel()
        model.panelShowing()
        model.selectNext()

        XCTAssertTrue(model.toggleActions())

        XCTAssertNil(model.tip)
    }

    func testUnderReduceMotionTheTipStaysStillAndChangesOnlyWhenThePanelOpens() throws {
        reducesMotion = true
        let model = try makeModel()

        model.panelShowing()

        XCTAssertEqual(model.tip?.tip.sign, .slash)
        XCTAssertFalse(model.tipMoves)
        XCTAssertTrue(timers.isEmpty)
        model.panelHidden()
        model.panelShowing()
        XCTAssertEqual(model.tip?.tip.sign, .keyword)
        XCTAssertEqual(model.tip?.changesInMotion, false)
    }
}
