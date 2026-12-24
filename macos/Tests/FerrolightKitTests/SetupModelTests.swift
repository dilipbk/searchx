import AppKit
import Carbon.HIToolbox
import XCTest

@testable import FerrolightKit

/// First-run setup's pages: one question each, every answer saved through the
/// core, and setup recorded as finished by the core once the last page is
/// reached. What macOS decides (the hotkey, Spotlight, folder access) is
/// sensed by closures the tests stand in for.
@MainActor
final class SetupModelTests: XCTestCase {
    private var data: TempFolder!
    private var core: Core!
    private var spotlightOn = true
    private var indexingStarts = 0
    private var allowed: [String: Bool] = [:]
    /// Folder checks not yet answered, as while macOS asks the person.
    private var waiting: [(String, (Bool) -> Void)] = []
    private var opened: [String] = []
    private var changes = 0

    private let desktop = SetupModel.ProtectedFolder(name: "Desktop", path: "/Users/someone/Desktop")
    private let documents = SetupModel.ProtectedFolder(
        name: "Documents", path: "/Users/someone/Documents")
    private let downloads = SetupModel.ProtectedFolder(
        name: "Downloads", path: "/Users/someone/Downloads")

    /// A setup model over the settings a new core keeps in a folder of its
    /// own, after `file` is written there as the settings file if given.
    /// Past the welcome page, at the first question, unless `atWelcome`.
    private func model(
        file: String? = nil, answersAtOnce: Bool = true, atWelcome: Bool = false
    ) throws -> SetupModel {
        data = try TempFolder("setup-model")
        if let file {
            try file.write(toFile: data.at("settings.toml"), atomically: true, encoding: .utf8)
        }
        core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(data.path))
        let settings = try XCTUnwrap(SettingsModel(core: core, home: "/Users/someone"))
        settings.onChange = { [unowned self] in changes += 1 }
        let core = self.core!
        let senses = SetupModel.Senses(
            spotlightHoldsCommandSpace: { [unowned self] in spotlightOn },
            startIndexing: { [unowned self] in indexingStarts += 1 },
            checkAccess: { [unowned self] path, done in
                if answersAtOnce, let answer = allowed[path] {
                    done(answer)
                } else {
                    waiting.append((path, done))
                }
            },
            openKeyboardSettings: { [unowned self] in opened.append("keyboard") },
            openPrivacySettings: { [unowned self] in opened.append("privacy") },
            finish: { core.finishSetup() })
        let setup = SetupModel(
            settings: settings, folders: [desktop, documents, downloads], senses: senses)
        if !atWelcome { setup.goForward() }
        return setup
    }

    private func file() throws -> String {
        try String(contentsOfFile: data.at("settings.toml"), encoding: .utf8)
    }

    // MARK: Pages

    func testSetupStartsAtTheWelcomePageWithNothingBeforeIt() throws {
        let setup = try model(atWelcome: true)

        XCTAssertEqual(setup.page, .welcome)
        XCTAssertEqual(setup.pageIndex, 0)
        XCTAssertFalse(setup.canGoBack)
        XCTAssertTrue(setup.canContinue)
        XCTAssertTrue(core.setupDue())
    }

    /// The hotkey is registered before setup is shown, so a clash is already
    /// known on the welcome page; it is explained on the next one.
    func testAHotkeyClashDoesNotHoldTheWelcomePageBack() throws {
        let setup = try model(atWelcome: true)
        setup.hotKeyApplied(.takenByAnotherApp)

        XCTAssertTrue(setup.canContinue)
        setup.goForward()
        XCTAssertEqual(setup.page, .hotkey)
        XCTAssertFalse(setup.canContinue)
    }

    func testTheFirstQuestionIsTheHotkeyWithOptionSpaceChosen() throws {
        let setup = try model()

        XCTAssertEqual(setup.page, .hotkey)
        XCTAssertEqual(setup.hotKeyChoice, .optionSpace)
        XCTAssertEqual(setup.hotKeySymbols, "⌥Space")
        XCTAssertTrue(setup.canGoBack)
        XCTAssertTrue(setup.canContinue)
        XCTAssertTrue(core.setupDue())
    }

    func testWithOptionSpaceTheSpotlightPageIsLeftOut() throws {
        let setup = try model()

        XCTAssertEqual(setup.pages, [.welcome, .hotkey, .files, .clipboard, .startAtLogin, .done])
    }

    func testChoosingCommandSpaceSavesItAndAddsTheSpotlightPage() throws {
        let setup = try model()

        setup.chooseHotKey(.commandSpace)

        XCTAssertEqual(setup.hotKeyChoice, .commandSpace)
        XCTAssertEqual(setup.hotKeySymbols, "⌘Space")
        XCTAssertEqual(
            setup.pages,
            [.welcome, .hotkey, .spotlight, .files, .clipboard, .startAtLogin, .done])
        let saved = try file()
        XCTAssertTrue(saved.contains("hotkey = \"Command+Space\""), saved)
        XCTAssertEqual(changes, 1)
    }

    func testBackAndContinueWalkThePagesInOrder() throws {
        let setup = try model()
        setup.chooseHotKey(.commandSpace)

        setup.goForward()
        XCTAssertEqual(setup.page, .spotlight)
        XCTAssertTrue(setup.canGoBack)
        setup.goBack()
        XCTAssertEqual(setup.page, .hotkey)
        setup.goBack()
        XCTAssertEqual(setup.page, .welcome)
        setup.goBack()
        XCTAssertEqual(setup.page, .welcome, "there is nothing before the first page")
    }

    // MARK: Hotkey

    func testAHotkeyAnotherAppHoldsIsExplainedAndHoldsSetupBack() throws {
        let setup = try model()

        setup.hotKeyApplied(.takenByAnotherApp)

        XCTAssertFalse(setup.canContinue)
        XCTAssertEqual(
            setup.hotKeyProblem, "Another app already uses ⌥Space. Choose other keys.")
        setup.goForward()
        XCTAssertEqual(setup.page, .hotkey)
    }

    func testChoosingOtherKeysClearsTheClashUntilTheyAreRegistered() throws {
        let setup = try model()
        setup.hotKeyApplied(.takenByAnotherApp)

        setup.startRecordingHotKey()
        XCTAssertTrue(setup.settings.isRecordingHotKey)
        XCTAssertNil(setup.hotKeyProblem)
        XCTAssertFalse(setup.canContinue, "not while the keys are being recorded")
        setup.settings.recordHotKey(keyCode: UInt16(kVK_ANSI_K), modifiers: [.control, .option])
        setup.hotKeyApplied(.registered)

        XCTAssertEqual(setup.hotKeyChoice, .other)
        XCTAssertEqual(setup.hotKeySymbols, "⌃⌥K")
        XCTAssertTrue(setup.canContinue)
        let saved = try file()
        XCTAssertTrue(saved.contains("hotkey = \"Control+Option+K\""), saved)
    }

    func testLeavingTheHotkeyPageStopsRecording() throws {
        let setup = try model()
        setup.startRecordingHotKey()

        setup.goBack()

        XCTAssertEqual(setup.page, .welcome)
        XCTAssertFalse(setup.settings.isRecordingHotKey)
    }

    func testAHotkeyThatCouldNotBeSetUpIsExplained() throws {
        let setup = try model()

        setup.hotKeyApplied(.failed(-9878))

        XCTAssertFalse(setup.canContinue)
        XCTAssertEqual(
            setup.hotKeyProblem, "⌥Space could not be set up (error -9878). Choose other keys.")
    }

    // MARK: Spotlight

    func testTheSpotlightPageSaysWhetherSpotlightStillHoldsCommandSpace() throws {
        let setup = try model()
        setup.chooseHotKey(.commandSpace)
        spotlightOn = true

        setup.goForward()
        XCTAssertEqual(setup.page, .spotlight)
        XCTAssertTrue(setup.spotlightHoldsCommandSpace)
        XCTAssertTrue(setup.canContinue, "the page can be skipped")

        spotlightOn = false
        setup.checkSpotlight()
        XCTAssertFalse(setup.spotlightHoldsCommandSpace)
    }

    func testTheSpotlightPageOpensKeyboardSettings() throws {
        let setup = try model()

        setup.openKeyboardSettings()

        XCTAssertEqual(opened, ["keyboard"])
    }

    // MARK: Files

    func testIndexingDoesNotStartUntilAccessIsAllowedOnTheFilesPage() throws {
        let setup = try model()
        setup.goForward()

        XCTAssertEqual(setup.page, .files)
        XCTAssertEqual(indexingStarts, 0)
        XCTAssertFalse(setup.canContinue, "Allow Access comes first")
        XCTAssertEqual(setup.access(desktop), .notAsked)
    }

    func testAllowingAccessStartsIndexingAndTicksEachFolderAsMacOSAnswers() throws {
        let setup = try model(answersAtOnce: false)
        setup.goForward()

        setup.allowAccess()

        XCTAssertEqual(indexingStarts, 1)
        XCTAssertEqual(setup.access(desktop), .asking)
        XCTAssertTrue(setup.canContinue)
        for (path, done) in waiting {
            done(path != downloads.path)
        }
        XCTAssertEqual(setup.access(desktop), .allowed)
        XCTAssertEqual(setup.access(documents), .allowed)
        XCTAssertEqual(setup.access(downloads), .denied)
    }

    func testAllowingAccessAgainDoesNotStartASecondIndex() throws {
        let setup = try model()
        allowed = [desktop.path: true, documents.path: true, downloads.path: false]
        setup.goForward()

        setup.allowAccess()
        setup.allowAccess()

        XCTAssertEqual(indexingStarts, 1)
    }

    func testADeniedFolderIsCheckedAgainAfterPrivacySettingsAreOpened() throws {
        let setup = try model()
        allowed = [desktop.path: true, documents.path: true, downloads.path: false]
        setup.goForward()
        setup.allowAccess()
        XCTAssertEqual(setup.access(downloads), .denied)

        setup.openPrivacySettings()
        allowed[downloads.path] = true
        setup.recheckAccess()

        XCTAssertEqual(opened, ["privacy"])
        XCTAssertEqual(setup.access(downloads), .allowed)
    }

    func testIndexedFoldersAreLeftAsTheyAre() throws {
        let setup = try model(file: "[files]\nindexed_folders = [\"~/Projects\"]\n")
        allowed = [desktop.path: true, documents.path: true, downloads.path: true]
        setup.goForward()

        setup.allowAccess()

        XCTAssertEqual(setup.settings.settings.indexedFolders, ["~/Projects"])
    }

    // MARK: Clipboard

    func testTheClipboardQuestionMustBeAnswered() throws {
        let setup = try model()
        setup.open(.clipboard)

        XCTAssertNil(setup.settings.settings.keepsClipboardHistory)
        XCTAssertFalse(setup.canContinue)

        setup.setKeepsClipboardHistory(false)
        XCTAssertTrue(setup.canContinue)
        let saved = try file()
        XCTAssertTrue(saved.contains("keep_history = false"), saved)
    }

    func testKeepingClipboardHistorySavesHowLong() throws {
        let setup = try model()
        setup.open(.clipboard)

        setup.setKeepsClipboardHistory(true)
        setup.setClipboardKeepDays(7)

        XCTAssertEqual(setup.settings.settings.keepsClipboardHistory, true)
        XCTAssertEqual(setup.settings.settings.clipboardKeepDays, 7)
        let saved = try file()
        XCTAssertTrue(saved.contains("keep_days = 7"), saved)
    }

    func testTheClipboardPageOffersAHotkeyThatNeedNotBeChosen() throws {
        let setup = try model()
        setup.open(.clipboard)
        setup.setKeepsClipboardHistory(true)
        XCTAssertEqual(setup.settings.settings.clipboardHotkey, "")
        XCTAssertTrue(setup.canContinue)

        setup.settings.startRecordingHotKey(SettingKey.clipboardHotkey)
        XCTAssertFalse(setup.canContinue, "not while the keys are being recorded")
        setup.settings.recordHotKey(keyCode: UInt16(kVK_ANSI_V), modifiers: [.command, .option])
        setup.clipboardHotKeyApplied(.takenByAnotherApp)

        XCTAssertEqual(
            setup.clipboardHotKeyProblem, "Another app already uses ⌥⌘V. Choose other keys.")
        XCTAssertNil(setup.hotKeyProblem)
        XCTAssertTrue(setup.canContinue, "Ferrolight opens without it")

        setup.clipboardHotKeyApplied(.registered)
        XCTAssertNil(setup.clipboardHotKeyProblem)
        XCTAssertTrue(try file().contains("hotkey = \"Option+Command+V\""))
    }

    func testChoosingToKeepNoHistoryStopsRecordingItsHotkey() throws {
        let setup = try model()
        setup.open(.clipboard)
        setup.setKeepsClipboardHistory(true)
        setup.settings.startRecordingHotKey(SettingKey.clipboardHotkey)

        setup.setKeepsClipboardHistory(false)

        XCTAssertFalse(setup.settings.isRecordingHotKey)
        XCTAssertTrue(setup.canContinue)
    }

    // MARK: Start at login

    func testStartingAtLoginIsSaved() throws {
        let setup = try model()
        setup.open(.startAtLogin)

        setup.setStartsAtLogin(true)

        XCTAssertTrue(setup.settings.settings.startsAtLogin)
        let saved = try file()
        XCTAssertTrue(saved.contains("start_at_login = true"), saved)
    }

    // MARK: Done

    func testReachingTheLastPageFinishesSetupInTheCore() throws {
        let setup = try model()
        allowed = [desktop.path: true, documents.path: true, downloads.path: true]

        setup.goForward()  // files
        setup.allowAccess()
        setup.goForward()  // clipboard
        setup.setKeepsClipboardHistory(true)
        setup.goForward()  // start at login
        XCTAssertTrue(core.setupDue(), "not finished before the last page")
        setup.goForward()  // done

        XCTAssertEqual(setup.page, .done)
        XCTAssertTrue(setup.isFinished)
        XCTAssertFalse(core.setupDue())
        XCTAssertEqual(setup.tryItText, "Press ⌥Space to try it.")
    }

    func testQuittingMidwayLeavesSetupDueWithTheAnswersPreselected() throws {
        let setup = try model()
        setup.chooseHotKey(.commandSpace)
        setup.open(.clipboard)
        setup.setKeepsClipboardHistory(true)
        XCTAssertTrue(core.setupDue())

        // The next launch: a new core over the same data folder.
        let next = try XCTUnwrap(Core())
        XCTAssertTrue(next.setDataDirectory(data.path))
        XCTAssertTrue(next.setupDue())
        let again = SetupModel(
            settings: try XCTUnwrap(SettingsModel(core: next, home: "/Users/someone")),
            folders: [], senses: .inert)
        XCTAssertEqual(again.page, .welcome)
        XCTAssertEqual(again.hotKeyChoice, .commandSpace)
        XCTAssertEqual(again.settings.settings.keepsClipboardHistory, true)
    }

    func testAnExistingInstallGoesThroughSetupOnceWithItsAnswersPreselected() throws {
        let setup = try model(
            file: "[general]\nhotkey = \"Control+Option+K\"\nstart_at_login = true\n\n[clipboard]\nkeep_history = false\n")

        XCTAssertTrue(core.setupDue())
        XCTAssertEqual(setup.hotKeyChoice, .other)
        XCTAssertEqual(setup.hotKeySymbols, "⌃⌥K")
        XCTAssertTrue(setup.settings.settings.startsAtLogin)
        XCTAssertEqual(setup.settings.settings.keepsClipboardHistory, false)
    }

    // MARK: Spotlight's shortcut, read from macOS's symbolic hotkeys

    func testSpotlightHoldsCommandSpaceUntilItsShortcutIsTurnedOff() {
        let on: [String: Any] = [
            "64": [
                "enabled": 1,
                "value": ["parameters": [32, 49, 1_048_576], "type": "standard"],
            ] as [String: Any]
        ]
        let off: [String: Any] = [
            "64": [
                "enabled": 0,
                "value": ["parameters": [32, 49, 1_048_576], "type": "standard"],
            ] as [String: Any]
        ]
        let moved: [String: Any] = [
            "64": [
                "enabled": true,
                "value": ["parameters": [32, 49, 1_179_648], "type": "standard"],
            ] as [String: Any]
        ]

        XCTAssertTrue(SpotlightShortcut.holdsCommandSpace(nil), "never changed: macOS's default")
        XCTAssertTrue(SpotlightShortcut.holdsCommandSpace([:]))
        XCTAssertTrue(SpotlightShortcut.holdsCommandSpace(on))
        XCTAssertFalse(SpotlightShortcut.holdsCommandSpace(off))
        XCTAssertFalse(SpotlightShortcut.holdsCommandSpace(moved), "moved to ⇧⌘Space")
    }
}
