import AppKit
import Carbon.HIToolbox
import SwiftUI
import XCTest

@testable import FerrolightKit

/// Setup, Settings and the update window from the keyboard alone (issue #154):
/// Tab reaches every control, once each, whatever macOS's "Keyboard navigation"
/// says; Space presses it and the arrow keys change a choice. CI runs these with
/// that setting off and on. AppKit moves the focus with Tab only in the active
/// app, so these tests take the Mac's focus for a few seconds.
@MainActor
final class KeyboardTests: XCTestCase {
    private var data: TempFolder!
    private var window: ControlsWindow!

    override func setUp() async throws {
        let app = NSApplication.shared
        app.setActivationPolicy(.accessory)
        app.finishLaunching()
        app.activate(ignoringOtherApps: true)
    }

    override func tearDown() async throws {
        window?.orderOut(nil)
        window = nil
        NSApplication.shared.hide(nil)
    }

    private func show<Content: View>(_ view: Content) {
        window = ControlsWindow(contentViewController: NSHostingController(rootView: view))
        window.isReleasedWhenClosed = false
        window.makeKeyAndOrderFront(nil)
        wait(0.4)
        takeFocus()
        window.makeFirstResponder(nil)
        wait(0.1)
    }

    /// Makes the window the active app's key window again if another app was
    /// clicked meanwhile; the first activation can also take longer.
    private func takeFocus() {
        for _ in 0..<50 where !window.isKeyWindow {
            NSApplication.shared.activate(ignoringOtherApps: true)
            window.makeKeyAndOrderFront(nil)
            wait(0.1)
        }
        XCTAssertTrue(window.isKeyWindow, "keys are for the active app's key window")
    }

    /// Runs the app for `seconds`, handling its events, such as its activation.
    private func wait(_ seconds: TimeInterval) {
        let app = NSApplication.shared
        let end = Date().addingTimeInterval(seconds)
        while let event = app.nextEvent(matching: .any, until: end, inMode: .default, dequeue: true) {
            app.sendEvent(event)
        }
    }

    private func press(
        _ keyCode: Int, _ characters: String, _ modifiers: NSEvent.ModifierFlags = [],
        repeats: Int = 0
    ) {
        takeFocus()
        let downs = [NSEvent.EventType](repeating: .keyDown, count: 1 + repeats)
        for (index, type) in (downs + [.keyUp]).enumerated() {
            let event = NSEvent.keyEvent(
                with: type, location: .zero, modifierFlags: modifiers,
                timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: window.windowNumber,
                context: nil, characters: characters, charactersIgnoringModifiers: characters,
                isARepeat: type == .keyDown && index > 0, keyCode: UInt16(keyCode))!
            window.sendEvent(event)
        }
        wait(0.1)
    }

    private func tab(_ times: Int = 1) { for _ in 0..<times { press(kVK_Tab, "\t") } }
    private func space() { press(kVK_Space, " ") }
    private func down() { press(kVK_DownArrow, "\u{F701}", [.function, .numericPad]) }
    private func up() { press(kVK_UpArrow, "\u{F700}", [.function, .numericPad]) }

    /// How many presses of Tab go round every stop and back to the first.
    private func stops() -> Int {
        tab()
        let first = window.firstResponder
        XCTAssertFalse(first === window, "Tab reached nothing")
        for count in 1...30 {
            tab()
            if window.firstResponder === first { return count }
        }
        return 0
    }

    private func settings(_ file: String? = nil) throws -> SettingsModel {
        data = try TempFolder("keyboard")
        if let file {
            try file.write(toFile: data.at("settings.toml"), atomically: true, encoding: .utf8)
        }
        let core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(data.path))
        return try XCTUnwrap(SettingsModel(core: core, home: "/Users/someone"))
    }

    private func showSettings(_ page: SettingsPage, _ model: SettingsModel) {
        show(SettingsView(model: model, page: page, chooseFolder: { $0("/Volumes/Archive") }, openFile: {}))
    }

    /// CI sets the variable where it turns "Keyboard navigation" on, so that a
    /// setting without effect does not pass as tested.
    func testKeyboardNavigationIsOnWhereItIsMeantToBe() throws {
        guard ProcessInfo.processInfo.environment["FERROLIGHT_KEYBOARD_NAVIGATION"] != nil else {
            throw XCTSkip("only where Keyboard navigation is turned on for the test")
        }
        XCTAssertTrue(NSApplication.shared.isFullKeyboardAccessEnabled)
    }

    // MARK: Settings

    func testEverySettingIsReachedOnce() throws {
        for (page, count) in [(SettingsPage.general, 6), (.files, 4), (.clipboard, 4), (.web, 15)] {
            showSettings(page, try settings())
            XCTAssertEqual(stops(), count, page.title)
            window.orderOut(nil)
        }
    }

    func testTheGeneralSettingsChangeFromTheKeyboard() throws {
        let model = try settings()
        showSettings(.general, model)

        tab()
        space()
        XCTAssertTrue(model.isRecordingHotKey)
        model.cancelRecordingHotKey()
        tab()
        down()
        XCTAssertEqual(model.settings.theme, .light)
        up()
        up()
        XCTAssertEqual(model.settings.theme, .system, "the first choice is the end")
        tab()
        space()
        XCTAssertTrue(model.settings.startsAtLogin)
        space()
        XCTAssertFalse(model.settings.startsAtLogin)
        tab()
        space()
        XCTAssertFalse(model.settings.showsWindowsInSearch)
        tab()
        space()
        XCTAssertEqual(model.recordingHotKey, SettingKey.windowsHotkey)
    }

    func testFoldersAreAddedAndRemovedFromTheKeyboard() throws {
        let model = try settings()
        showSettings(.files, model)

        tab(2)
        space()
        XCTAssertEqual(model.settings.indexedFolders, ["~", "/Volumes/Archive"])
        window.makeFirstResponder(nil)
        tab()
        space()
        XCTAssertEqual(model.settings.indexedFolders, ["/Volumes/Archive"])
    }

    func testAQuicklinkIsAddedChangedAndRemovedFromTheKeyboard() throws {
        let model = try settings()
        let before = model.settings.quicklinks
        showSettings(.web, model)
        func go(_ tabs: Int) {
            window.makeFirstResponder(nil)
            tab(tabs)
            space()
            wait(0.3)
        }

        // Past the search engine, and the two buttons of each Quicklink.
        go(2 + 2 * before.count)
        try enter("Notes")
        tab()
        try enter("n")
        tab()
        try enter("https://notes.example/?q={query}")
        press(kVK_Return, "\r")
        var notes = Quicklink(name: "Notes", keyword: "n", address: "https://notes.example/?q={query}")
        XCTAssertEqual(model.settings.quicklinks, before + [notes])
        XCTAssertNil(model.quicklinkEdit)

        go(2 + 2 * before.count)
        XCTAssertTrue(try key("a", .command), "Command-A selects the name")
        try enter("My notes")
        press(kVK_Return, "\r")
        notes.name = "My notes"
        XCTAssertEqual(model.settings.quicklinks, before + [notes])

        go(2 + 2 * before.count)
        try enter("Other")
        press(kVK_Escape, "\u{1B}")
        XCTAssertNil(model.quicklinkEdit)
        XCTAssertEqual(model.settings.quicklinks, before + [notes])

        go(3 + 2 * before.count)
        XCTAssertEqual(model.settings.quicklinks, before)
    }

    func testASnippetIsAddedChangedRemovedAndPutBackFromTheKeyboard() throws {
        let model = try settings()
        showSettings(.clipboard, model)
        func go(_ tabs: Int) {
            window.makeFirstResponder(nil)
            tab(tabs)
            space()
            wait(0.3)
        }

        // Past the switch, the days and the hotkey.
        go(4)
        try enter("Address")
        tab()
        try enter("12 Example Street")
        press(kVK_Return, "\r")
        XCTAssertNotNil(model.snippetEdit, "Return starts a new line in the text")
        let text = try XCTUnwrap(window.firstResponder as? NSTextView)
        XCTAssertFalse(text.isAutomaticQuoteSubstitutionEnabled, "quotes stay straight")
        XCTAssertFalse(text.isAutomaticDashSubstitutionEnabled, "dashes stay as typed")
        XCTAssertFalse(text.isAutomaticTextReplacementEnabled, "nothing is replaced")
        XCTAssertFalse(text.isAutomaticSpellingCorrectionEnabled, "nothing is corrected")
        try enter("Kathmandu")
        XCTAssertTrue(try key("a", .command), "Command-A selects the text")
        XCTAssertEqual((window.firstResponder as? NSTextView)?.selectedRange().length, 27)
        press(kVK_Tab, "\u{19}", .shift)
        XCTAssertTrue(try key("a", .command), "Shift-Tab goes back to the name")
        try enter("Home")
        tab(2)
        try enter("addr")
        press(kVK_Return, "\r")
        let home = Snippet(name: "Home", text: "12 Example Street\nKathmandu", keyword: "addr")
        XCTAssertEqual(model.settings.snippets, [home])
        XCTAssertNil(model.snippetEdit)

        go(4)
        tab()
        press(kVK_Escape, "\u{1B}")
        XCTAssertNil(model.snippetEdit, "Escape cancels from the text too")

        go(5)
        XCTAssertEqual(model.settings.snippets, [])
        go(4)
        XCTAssertEqual(model.settings.snippets, [home])
    }

    func testAnItemIsChangedAndRemovedFromTheKeyboard() throws {
        let model = try settings(
            """
            [[items]]
            name = "Safari"
            kind = "app"
            item = "/Applications/Safari.app"
            keyword = "s"

            """)
        XCTAssertEqual(model.settings.items.count, 1)
        showSettings(.general, model)
        XCTAssertEqual(stops(), 8, "its two buttons, and the six settings")
        func go(_ tabs: Int) {
            window.makeFirstResponder(nil)
            tab(tabs)
            space()
            wait(0.3)
        }

        // Past the hotkey, the theme, the switch and the open windows' two.
        go(6)
        XCTAssertTrue(try key("a", .command), "Command-A selects the keyword")
        try enter("sf")
        tab()
        space()
        XCTAssertEqual(model.recordingHotKey, SettingKey.items)
        model.recordHotKey(keyCode: UInt16(kVK_ANSI_S), modifiers: [.option, .shift])
        wait(0.1)
        window.makeFirstResponder(nil)
        // The settings' five, the field, the keys, Remove, Cancel and Save.
        go(10)
        XCTAssertNil(model.itemEdit)
        XCTAssertEqual(model.settings.items.first?.keyword, "sf")
        XCTAssertEqual(model.settings.items.first?.hotkey, "Option+Shift+S")

        go(6)
        press(kVK_Escape, "\u{1B}")
        XCTAssertNil(model.itemEdit)

        go(7)
        XCTAssertEqual(model.settings.items, [])
    }

    /// Types `text` in the field that has the keyboard.
    private func enter(_ text: String, line: UInt = #line) throws {
        let editor = try XCTUnwrap(window.firstResponder as? NSTextView, line: line)
        editor.insertText(text, replacementRange: editor.selectedRange())
        wait(0.1)
    }

    /// Whether the window takes `characters` with `modifiers` as a shortcut.
    private func key(_ characters: String, _ modifiers: NSEvent.ModifierFlags) throws -> Bool {
        let event = NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: modifiers, timestamp: 0,
            windowNumber: window.windowNumber, context: nil, characters: characters,
            charactersIgnoringModifiers: characters, isARepeat: false, keyCode: 0)
        return window.performKeyEquivalent(with: try XCTUnwrap(event))
    }

    func testAQuicklinkFarDownALongListIsBroughtIntoViewToBeChanged() throws {
        let model = try settings()
        for index in 0..<40 {
            model.addQuicklink()
            model.quicklinkEdit?.link = Quicklink(
                name: "Site \(index)", keyword: "", address: "https://\(index).example/")
            model.saveQuicklink()
        }
        let settingsWindow = SettingsWindow(model: model)
        settingsWindow.show(.web)
        model.editQuicklink(at: "https://39.example/")
        wait(1)
        window = try XCTUnwrap(settingsWindow.tabs.view.window as? ControlsWindow)
        let editor = try XCTUnwrap(window.firstResponder as? NSTextView)
        XCTAssertEqual(editor.string, "Site 39")
        XCTAssertFalse(editor.visibleRect.isEmpty)
    }

    func testAllOfTheQuicklinkBeingAddedIsInSightAndSoIsWhyItIsRefused() throws {
        let model = try settings()
        let settingsWindow = SettingsWindow(model: model)
        settingsWindow.show(.web)
        window = try XCTUnwrap(settingsWindow.tabs.view.window as? ControlsWindow)
        /// How far the page is in sight under the name, the first of the fields.
        func underTheName() throws -> CGFloat {
            wait(1)
            let editor = try XCTUnwrap(window.firstResponder as? NSTextView)
            let page = try XCTUnwrap(editor.enclosingScrollView)
            return editor.convert(editor.bounds, to: nil).minY - page.convert(page.bounds, to: nil).minY
        }

        model.addQuicklink()
        let added = try underTheName()
        // The keyword, the address, what {query} is, and the buttons.
        XCTAssertGreaterThan(added, 150)

        model.quicklinkEdit?.link = Quicklink(
            name: "Goodreads", keyword: "g", address: "https://www.goodreads.com/search?q={query}")
        model.saveQuicklink()
        XCTAssertNotNil(model.notice)
        XCTAssertGreaterThan(try underTheName(), added + 15, "the reason is above the buttons")
    }

    func testHoldingSpacePressesOnce() throws {
        let model = try settings()
        for folder in ["/Volumes/A", "/Volumes/B"] {
            model.addFolder(folder, to: SettingKey.indexedFolders)
        }
        showSettings(.files, model)

        tab()
        press(kVK_Space, " ", repeats: 3)
        XCTAssertEqual(model.settings.indexedFolders, ["/Volumes/A", "/Volumes/B"])
    }

    func testADamagedFileCanBeOpenedOrResetAndNothingElseReached() throws {
        showSettings(.clipboard, try settings("[general\n"))
        XCTAssertEqual(stops(), 2)
    }

    func testADamagedFileIsResetFromTheKeyboard() throws {
        let model = try settings("[general\n")
        showSettings(.general, model)

        tab(2)
        space()
        wait(0.5)
        let alert = try XCTUnwrap(window.attachedSheet)
        XCTAssertTrue(model.settings.isDamaged, "not before it is confirmed")
        let event = NSEvent.keyEvent(
            with: .keyDown, location: .zero, modifierFlags: [],
            timestamp: ProcessInfo.processInfo.systemUptime, windowNumber: alert.windowNumber,
            context: nil, characters: "\r", charactersIgnoringModifiers: "\r", isARepeat: false,
            keyCode: UInt16(kVK_Return))!
        NSApplication.shared.sendEvent(event)
        wait(0.5)
        XCTAssertFalse(model.settings.isDamaged)
    }

    // MARK: Setup

    private func showSetup(_ page: SetupModel.Page, spotlight: Bool = true) throws -> SetupModel {
        let setup = SetupModel(
            settings: try settings(),
            folders: [SetupModel.ProtectedFolder(name: "Desktop", path: "/Users/someone/Desktop")],
            senses: .inert)
        if page == .spotlight { setup.chooseHotKey(.commandSpace) }
        setup.open(page)
        show(SetupView(model: setup, close: {}))
        return setup
    }

    func testContinueTakesTheFocusOnTheWelcomePage() throws {
        let setup = SetupModel(settings: try settings(), folders: [], senses: .inert)
        show(SetupView(model: setup, close: {}))
        XCTAssertEqual(stops(), 1)

        // Shown again without the focus taken away, as a person first sees it.
        window.contentViewController = NSHostingController(
            rootView: SetupView(model: setup, close: {}))
        wait(0.4)
        space()
        XCTAssertEqual(setup.page, .hotkey)
        space()
        XCTAssertEqual(setup.page, .files, "Continue keeps the focus from page to page")
        setup.goBack()
        setup.goBack()
        window.makeFirstResponder(nil)
        setup.goForward()
        setup.goBack()
        wait(0.1)
        space()
        XCTAssertEqual(setup.page, .hotkey, "Continue takes the focus on coming back")
    }

    func testEverySetupControlIsReachedOnce() throws {
        let counts: [(SetupModel.Page, Int)] = [
            (.hotkey, 3), (.spotlight, 3), (.files, 2), (.clipboard, 2), (.startAtLogin, 3),
            (.done, 2),
        ]
        for (page, count) in counts {
            _ = try showSetup(page)
            XCTAssertEqual(stops(), count, "\(page)")
            window.orderOut(nil)
        }
    }

    func testSetupsQuestionsAreAnsweredFromTheKeyboard() throws {
        var setup = try showSetup(.hotkey)
        tab()
        down()
        XCTAssertEqual(setup.hotKeyChoice, .commandSpace)
        down()
        XCTAssertTrue(setup.settings.isRecordingHotKey)
        window.orderOut(nil)

        setup = try showSetup(.clipboard)
        tab()
        down()
        XCTAssertEqual(setup.settings.settings.keepsClipboardHistory, true, "the first choice")
        tab()
        down()
        XCTAssertEqual(setup.settings.settings.clipboardKeepDays, 90)
        tab()
        space()
        XCTAssertEqual(setup.settings.recordingHotKey, SettingKey.clipboardHotkey)
        setup.settings.cancelRecordingHotKey()
        tab()
        space()
        XCTAssertEqual(setup.page, .files, "Back")
        window.orderOut(nil)

        setup = try showSetup(.startAtLogin)
        tab()
        up()
        XCTAssertTrue(setup.settings.settings.startsAtLogin)
    }

    // MARK: The update window

    func testTheUpdateWindowsButtonsAreReachedOnce() throws {
        let checker = UpdateChecker(currentVersion: "0.1.0") { _, done in done(0, Data()) }
        checker.check()
        wait(0.1)
        show(UpdateCheckView(checker: checker, openPage: { _ in }, close: {}))
        XCTAssertEqual(stops(), 2)
    }

    func testEscapeClosesTheUpdateWindowWhateverIsFocused() throws {
        for answer in [nil, 0, 404] as [Int?] {
            for tabs in 0...1 {
                let checker = UpdateChecker(currentVersion: "0.1.0") { _, done in
                    if let answer { done(answer, Data()) }
                }
                let update = UpdateCheckWindow(checker: checker, openPage: { _ in })
                update.checkForUpdates(nil)
                wait(0.4)
                window = try XCTUnwrap(
                    NSApplication.shared.windows.first { $0.isVisible } as? ControlsWindow)
                window.makeFirstResponder(nil)
                tab(tabs)
                press(kVK_Escape, "\u{1B}")
                XCTAssertFalse(update.isVisible, "\(checker.state), Tab \(tabs) times")
            }
        }
    }

    // MARK: The windows

    func testWithNothingFocusedTabGoesToTheFirstControlAndShiftTabToTheLast() throws {
        let model = try settings()
        showSettings(.general, model)
        tab()
        space()
        XCTAssertTrue(model.isRecordingHotKey, "the first is the hotkey")
        model.cancelRecordingHotKey()

        window.makeFirstResponder(nil)
        press(kVK_Tab, "\u{19}", .shift)
        press(kVK_Tab, "\u{19}", .shift)
        space()
        XCTAssertEqual(
            model.recordingHotKey, SettingKey.windowsHotkey,
            "the last but one is the open windows' hotkey")
    }

    func testCommandWClosesAWindow() {
        _ = NSApplication.shared
        let window = ControlsWindow(
            contentRect: NSRect(x: 0, y: 0, width: 200, height: 100),
            styleMask: [.titled, .closable], backing: .buffered, defer: false)
        window.isReleasedWhenClosed = false
        window.orderFrontRegardless()
        func key(_ characters: String, _ modifiers: NSEvent.ModifierFlags) -> Bool {
            window.performKeyEquivalent(
                with: NSEvent.keyEvent(
                    with: .keyDown, location: .zero, modifierFlags: modifiers, timestamp: 0,
                    windowNumber: window.windowNumber, context: nil, characters: characters,
                    charactersIgnoringModifiers: characters, isARepeat: false, keyCode: 13)!)
        }

        XCTAssertFalse(key("w", [.command, .option]))
        XCTAssertTrue(window.isVisible)
        XCTAssertTrue(key("w", .command))
        XCTAssertFalse(window.isVisible)
    }

    func testCommandAndANumberShowsATabOfSettings() throws {
        let settingsWindow = SettingsWindow(model: try settings())
        settingsWindow.show()
        wait(0.4)
        window = try XCTUnwrap(settingsWindow.tabs.view.window as? ControlsWindow)
        // "&" is the 1 key on a French keyboard.
        let keys = [
            ("3", kVK_ANSI_3, 2), ("1", kVK_ANSI_1, 0), ("4", kVK_ANSI_4, 3), ("&", kVK_ANSI_1, 0),
            ("2", kVK_ANSI_2, 1),
        ]
        for (key, code, page) in keys {
            let event = NSEvent.keyEvent(
                with: .keyDown, location: .zero, modifierFlags: .command, timestamp: 0,
                windowNumber: window.windowNumber, context: nil, characters: key,
                charactersIgnoringModifiers: key, isARepeat: false, keyCode: UInt16(code))!
            NSApplication.shared.sendEvent(event)
            XCTAssertEqual(settingsWindow.tabs.selectedTabViewItemIndex, page)
        }
    }

    func testShowingAnotherTabStopsRecordingTheHotkey() throws {
        let model = try settings()
        let settingsWindow = SettingsWindow(model: model)
        settingsWindow.show(.general)
        wait(0.4)
        window = try XCTUnwrap(settingsWindow.tabs.view.window as? ControlsWindow)
        model.startRecordingHotKey()
        settingsWindow.tabs.selectedTabViewItemIndex = 1
        XCTAssertFalse(model.isRecordingHotKey)
    }

    func testATabTallerThanTheScreenStaysOnIt() throws {
        let model = try settings()
        for index in 0..<40 {
            model.addFolder("/Volumes/Archive \(index)", to: SettingKey.indexedFolders)
        }
        let settingsWindow = SettingsWindow(model: model)
        settingsWindow.show(.general)
        wait(0.4)
        window = try XCTUnwrap(settingsWindow.tabs.view.window as? ControlsWindow)
        settingsWindow.show(.files)
        wait(1)
        let screen = try XCTUnwrap(window.screen).visibleFrame
        XCTAssertGreaterThan(window.frame.height, screen.height / 2)
        XCTAssertTrue(screen.contains(window.frame), "\(window.frame) on \(screen)")
    }

    func testSettingsOpensATabWithNothingFocused() throws {
        _ = NSApplication.shared
        let settingsWindow = SettingsWindow(model: try settings())
        for page in SettingsPage.allCases {
            settingsWindow.show(page)
            wait(0.4)
            let window = try XCTUnwrap(settingsWindow.tabs.view.window)
            XCTAssertTrue(window.firstResponder === window, page.title)
            XCTAssertEqual(window.title, page.title)
        }
        settingsWindow.tabs.view.window?.close()
    }
}
