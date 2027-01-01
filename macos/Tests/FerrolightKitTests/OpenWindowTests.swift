import AppKit
import Carbon.HIToolbox
import XCTest

@testable import FerrolightKit

/// Open windows (ADR 0022): listed, brought to the front, closed and minimized.
/// The windows are stand-ins; `RealWindowsTests` has real ones. How the core finds
/// and orders them is specified in Rust.
@MainActor
final class OpenWindowTests: XCTestCase {
    private var core: Core!
    private var model: SearchModel!
    /// What the model asked for, in order.
    private var asked: [String] = []
    private var failuresTold = 0
    /// The windows there are, which closing takes from.
    private var open: [OpenWindow] = []
    /// What answers the last close, and the close of each.
    private var answerClose: (@MainActor (Bool) -> Void)?
    private var answers: [UInt64: @MainActor (Bool) -> Void] = [:]
    /// Whether reading them waits for `finishReading`, and what has asked for it.
    private var readingWaits = false
    private var readers: [@MainActor () -> Void] = []
    /// What VoiceOver was told.
    private var told: [String] = []

    override func setUp() async throws {
        core = try XCTUnwrap(Core())
        open = [
            window(1, "Inbox - Mail", "Mail"),
            window(2, "Budget 2027.xlsx", "Numbers"),
            window(3, "Trip budget", "Notes", .minimized),
            window(4, "Plan", "Safari", .onAnotherDesktop),
        ]
        give()
        var windows = WindowActions()
        windows.read = { [unowned self] then in
            if self.readingWaits {
                self.readers.append(then)
            } else {
                self.give()
                then()
            }
        }
        windows.bringForward = { [unowned self] id, then in
            self.asked.append("forward \(id)")
            then(self.open.contains { $0.id == id })
        }
        windows.close = { [unowned self] id, answer in
            self.asked.append("close \(id)")
            self.answerClose = { isClosed in
                if isClosed {
                    self.open.removeAll { $0.id == id }
                    self.give()
                }
                answer(isClosed)
            }
            self.answers[id] = self.answerClose
        }
        windows.minimize = { [unowned self] id, then in
            self.asked.append("minimize \(id)")
            self.open = self.open.map { window in
                window.id != id
                    ? window
                    : OpenWindow(
                        id: id, title: window.title, appName: window.appName,
                        appPath: window.appPath, place: .minimized)
            }
            self.give()
            then(true)
        }
        windows.askToRead = { [unowned self] in self.asked.append("ask") }
        model = SearchModel(core: core, open: { _ in }, copy: { _ in }, windows: windows)
        model.onDismiss = { [unowned self] in
            self.asked.append("dismiss")
            self.model.panelHidden()
        }
        model.onFailure = { [unowned self] in self.failuresTold += 1 }
        model.onWindowDone = { [unowned self] in self.told.append($0) }
        model.panelShowing()
    }

    private func window(
        _ id: UInt64, _ title: String, _ app: String, _ place: OpenWindow.Place = .here
    ) -> OpenWindow {
        OpenWindow(
            id: id, title: title, appName: app, appPath: "/Applications/\(app).app", place: place)
    }

    private func give() {
        XCTAssertTrue(core.setWindows(open, current: 1))
    }

    private var ids: [UInt64] { model.results.map(\.windowID) }

    private func finishReading() {
        give()
        let waiting = readers
        readers = []
        waiting.forEach { $0() }
    }

    private func height() -> CGFloat {
        SearchView.height(
            results: model.results, query: model.query, correction: model.correction,
            actionList: model.actionList, showsPreview: false, isReading: model.isReadingWindows)
    }

    func testTheirScopeListsThemTheOneBeforeTheCurrentFirst() throws {
        model.showWindows()

        XCTAssertTrue(model.showsWindows)
        XCTAssertEqual(ids, [2, 3, 4, 1])
        XCTAssertEqual(model.selectedIndex, 0)
        XCTAssertEqual(
            model.results.map(\.name), ["Budget 2027.xlsx", "Trip budget", "Plan", "Inbox"])
        XCTAssertEqual(
            model.results.map(\.note),
            ["Numbers", "Notes · Minimized", "Safari · On another desktop", "Mail"])
        XCTAssertEqual(
            ResultRows.icon(of: model.results[0]),
            .workspace(.window, "/Applications/Numbers.app"))
        XCTAssertEqual(
            ResultRows.keyHint(for: model.results[0]), "↵ Switch · ⌘K Actions")
        XCTAssertEqual(
            SearchView.subtitle(for: model.results[1], home: "/Users/you"), "Notes · Minimized")
    }

    func testReturnBringsOneToTheFrontAndNothingIsLearned() {
        model.query = "budget"
        XCTAssertEqual(ids, [2, 3])
        model.selectNext()

        model.openSelection()

        XCTAssertEqual(asked, ["forward 3", "dismiss"])
        model.query = ""
        XCTAssertEqual(model.results, [])
        model.query = "budget"
        XCTAssertEqual(ids, [2, 3], "as before")
        XCTAssertFalse(model.results.contains { $0.isForgettable })
    }

    func testOneClosedSinceItWasListedIsSaidOnItsRow() {
        model.showWindows()
        open.removeAll { $0.id == 2 }

        model.openSelection()

        XCTAssertEqual(asked, ["forward 2"], "the panel stays")
        XCTAssertEqual(
            model.failure, ActionFailure(what: "Couldn't find Budget 2027.xlsx", why: "It was closed"))
        XCTAssertEqual(failuresTold, 1)
    }

    func testSeveralAreClosedInARowAndThePanelStays() throws {
        model.showWindows()
        model.selectNext()

        XCTAssertTrue(model.perform(.closeWindow))
        XCTAssertEqual(ids, [2, 3, 4, 1], "until it has closed")
        answerClose?(true)
        XCTAssertEqual(ids, [2, 4, 1])
        XCTAssertEqual(model.selectedResult?.windowID, 4, "the one in its place")

        XCTAssertTrue(model.perform(.closeWindow))
        model.selectPrevious()
        answerClose?(true)
        XCTAssertEqual(ids, [2, 1])
        XCTAssertEqual(model.selectedResult?.windowID, 2, "the one selected meanwhile")
        XCTAssertEqual(asked, ["close 3", "close 4"])
        XCTAssertEqual(told, ["Closed Trip budget", "Closed Plan"])
    }

    func testOneStillOpenIsAskingSomethingSoItComesToTheFront() {
        model.showWindows()

        XCTAssertTrue(model.perform(.closeWindow))
        answerClose?(false)

        XCTAssertEqual(asked, ["close 2", "forward 2", "dismiss"])
    }

    func testSeveralStillOpenComeToTheFrontOnceAllHaveAnsweredAndTheFirstEndsThere() {
        model.showWindows()
        XCTAssertTrue(model.perform(.closeWindow))
        model.selectNext()
        XCTAssertTrue(model.perform(.closeWindow))

        answers[2]?(false)
        XCTAssertEqual(asked, ["close 2", "close 3"])
        answers[3]?(false)

        XCTAssertEqual(asked, ["close 2", "close 3", "forward 3", "forward 2", "dismiss"])
    }

    func testOneThatClosedSlowlyAfterAllGoesWithoutAWord() {
        model.showWindows()
        XCTAssertTrue(model.perform(.closeWindow))
        open.removeAll { $0.id == 2 }

        answerClose?(false)

        XCTAssertNil(model.failure)
        XCTAssertEqual(ids, [3, 4, 1])
        XCTAssertEqual(asked, ["close 2", "forward 2"])
    }

    func testThePanelShowsAtOnceAndListsThemOnceTheyAreRead() {
        readingWaits = true
        model.panelHidden()
        open.insert(window(5, "New", "Notes"), at: 1)

        model.showWindows()
        model.panelShowing()
        XCTAssertEqual(ids, [], "none that could move")
        XCTAssertFalse(SearchView.showsNoMatches(model))
        XCTAssertEqual(height(), SearchView.height(resultCount: 0, showsNoMatches: false))
        model.refresh()
        XCTAssertEqual(ids, [])

        finishReading()
        XCTAssertEqual(ids, [5, 2, 3, 4, 1])
        XCTAssertEqual(model.selectedIndex, 0)
    }

    func testKeysPressedBeforeTheyAreReadAreDoneOnceTheyAre() {
        readingWaits = true
        model.panelHidden()
        model.showWindows()
        model.panelShowing()
        model.selectNext()
        model.openSelection()
        XCTAssertEqual(asked, [])
        finishReading()
        XCTAssertEqual(asked, ["forward 3", "dismiss"])

        // Typing starts over, and hiding the panel forgets them.
        asked = []
        model.showWindows()
        model.panelShowing()
        model.openSelection()
        model.query = "/window plan"
        finishReading()
        XCTAssertEqual(ids, [4])
        XCTAssertEqual(asked, [])

        model.panelHidden()
        model.panelShowing()
        XCTAssertTrue(model.perform(.closeWindow))
        model.panelHidden()
        finishReading()
        XCTAssertEqual(asked, [])
    }

    func testAnAnswerAfterThePanelIsHiddenOrShowsSomethingElseDoesNothing() {
        model.showWindows()
        XCTAssertTrue(model.perform(.closeWindow))
        model.query = "safari"
        answerClose?(false)
        XCTAssertEqual(asked, ["close 2"])

        model.showWindows()
        XCTAssertTrue(model.perform(.closeWindow))
        model.cancel()
        answerClose?(false)
        XCTAssertEqual(asked, ["close 2", "close 2", "dismiss"])
    }

    func testMinimizingKeepsItListedAndSelected() {
        model.showWindows()

        XCTAssertTrue(model.perform(.minimizeWindow))

        XCTAssertEqual(asked, ["minimize 2"])
        XCTAssertEqual(model.selectedResult?.windowID, 2)
        XCTAssertEqual(model.selectedResult?.note, "Numbers · Minimized")
        XCTAssertEqual(told, ["Minimized Budget 2027.xlsx"])
    }

    func testTheActionsOfAWindowAndTheKeysThatDoThem() throws {
        model.showWindows()
        let first = try XCTUnwrap(model.selectedResult)

        let actions = ResultAction.actions(for: first)
        XCTAssertEqual(actions, [.choose, .closeWindow, .minimizeWindow])
        XCTAssertEqual(
            actions.map { $0.title(for: first, showsPreview: false) },
            ["Switch to Window", "Close Window", "Minimize Window"])
        XCTAssertEqual(actions.map(\.shortcut), ["↩", "⌘W", nil])
    }

    func testCommandWClosesAWindowOnceHoweverLongItIsHeldAndNothingElse() throws {
        XCTAssertTrue(core.replaceItems(kind: .app, items: [Item(name: "Maps", locator: "/Maps.app")]))
        let panel = SearchPanel(model: model, icons: .workspace(clipboardEntries: core))
        func commandW(isRepeat: Bool) throws -> NSEvent {
            try XCTUnwrap(
                NSEvent.keyEvent(
                    with: .keyDown, location: .zero, modifierFlags: .command, timestamp: 0,
                    windowNumber: 0, context: nil, characters: "w",
                    charactersIgnoringModifiers: "w", isARepeat: isRepeat,
                    keyCode: UInt16(kVK_ANSI_W)))
        }
        model.showWindows()
        XCTAssertTrue(panel.performKeyEquivalent(with: try commandW(isRepeat: false)))
        XCTAssertTrue(panel.performKeyEquivalent(with: try commandW(isRepeat: true)))
        XCTAssertEqual(asked, ["close 2"])

        model.query = "maps"
        XCTAssertFalse(panel.performKeyEquivalent(with: try commandW(isRepeat: false)))
        XCTAssertEqual(asked, ["close 2"])
    }

    func testWithoutPermissionTheScopeAsksAndSearchSaysNothing() throws {
        core.hideWindows()

        model.query = "budget"
        XCTAssertFalse(model.results.contains { $0.kind == .window })
        model.showWindows()

        let asks = try XCTUnwrap(model.selectedResult)
        XCTAssertEqual(asks.name, "Let Ferrolight list your windows")
        XCTAssertEqual(ResultAction.actions(for: asks), [.choose])
        XCTAssertEqual(ResultRows.keyHint(for: asks), "↵ Allow")
        XCTAssertEqual(ResultRows.icon(of: asks), .symbol(ResultRows.scopeSymbol("Open windows")))
        model.openSelection()
        XCTAssertEqual(asked, ["dismiss", "ask"])
    }

    func testReadWhileAnotherQueryIsListedTheyMoveNothingUntilTheNextKey() {
        readingWaits = true
        model.query = "budget"
        model.panelHidden()
        model.panelShowing()
        XCTAssertEqual(ids, [2, 3], "kept from before, and shown at once")
        open.append(window(6, "Budget 2028", "Notes"))

        finishReading()

        XCTAssertEqual(ids, [2, 3])
        model.query = "budget "
        XCTAssertEqual(ids, [2, 6, 3])
    }

    func testTheSettingsAreReadAndChanged() throws {
        let data = try TempFolder("window-settings")
        XCTAssertTrue(core.setDataDirectory(data.path))
        let settings = try XCTUnwrap(SettingsModel(core: core, home: "/Users/you"))
        XCTAssertTrue(settings.settings.showsWindowsInSearch)
        XCTAssertEqual(settings.settings.windowsHotkey, "")

        settings.setShowsWindowsInSearch(false)
        settings.startRecordingHotKey(SettingKey.windowsHotkey)
        XCTAssertTrue(
            settings.recordHotKey(keyCode: UInt16(kVK_ANSI_W), modifiers: [.option, .command]))

        XCTAssertFalse(settings.settings.showsWindowsInSearch)
        XCTAssertEqual(settings.hotKey(SettingKey.windowsHotkey), "Option+Command+W")
        model.query = "budget"
        XCTAssertFalse(model.results.contains { $0.kind == .window })
        settings.removeHotKey(SettingKey.windowsHotkey)
        XCTAssertEqual(settings.settings.windowsHotkey, "")
    }
}
