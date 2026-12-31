import AppKit
import Carbon.HIToolbox
import XCTest

@testable import FerrolightKit

/// The settings window's model: it shows the settings as the core read them
/// and changes them only through the core, which decides what can be used.
@MainActor
final class SettingsModelTests: XCTestCase {
    private var data: TempFolder!
    private var core: Core!
    private var changes = 0
    private var recording: [Bool] = []

    /// A model of the settings a new core keeps in a folder of its own, which
    /// `data` and `core` then hold.
    private func model(home: String = "/Users/someone") throws -> SettingsModel {
        try prepare()
        let model = try XCTUnwrap(SettingsModel(core: core, home: home))
        model.onChange = { [unowned self] in changes += 1 }
        model.onRecordingHotKey = { [unowned self] in recording.append($0) }
        return model
    }

    /// Makes the folder and the core, once per test.
    private func prepare() throws {
        guard data == nil else { return }
        data = try TempFolder("settings-model")
        core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(data.path))
    }

    /// Writes `text` as the settings file, as an editor would, and has the
    /// core read it again.
    private func edit(_ text: String) throws {
        try prepare()
        try text.write(toFile: data.at("settings.toml"), atomically: true, encoding: .utf8)
        XCTAssertTrue(core.reloadSettings())
    }

    private func file() throws -> String {
        try String(contentsOfFile: data.at("settings.toml"), encoding: .utf8)
    }

    func testThereIsNoModelWithoutADataDirectory() throws {
        XCTAssertNil(SettingsModel(core: try XCTUnwrap(Core()), home: "/Users/someone"))
    }

    func testTheModelShowsTheSettingsTheCoreRead() throws {
        let model = try model()

        XCTAssertEqual(model.settings.hotkey, "Option+Space")
        XCTAssertEqual(model.settings.theme, .system)
        XCTAssertNil(model.notice)
        XCTAssertFalse(model.isRecordingHotKey)
    }

    func testAChangeIsSavedReadBackAndAppliedOnce() throws {
        let model = try model()

        model.setTheme(.dark)
        model.setStartsAtLogin(true)
        model.setKeepsClipboardHistory(true)
        model.setClipboardKeepDays(7)
        model.setSearchEngine("kagi")
        model.setDownloadsExchangeRates(false)

        XCTAssertEqual(model.settings.theme, .dark)
        XCTAssertTrue(model.settings.startsAtLogin)
        XCTAssertEqual(model.settings.keepsClipboardHistory, true)
        XCTAssertEqual(model.settings.clipboardKeepDays, 7)
        XCTAssertEqual(model.settings.searchEngine, "kagi")
        XCTAssertFalse(model.settings.downloadsExchangeRates)
        XCTAssertEqual(changes, 6)
        let saved = try file()
        XCTAssertTrue(saved.contains("theme = \"dark\""), saved)
        XCTAssertTrue(saved.contains("search_engine = \"kagi\""), saved)
        XCTAssertNil(model.notice)
    }

    func testAHotkeyIsRecordedFromTheKeysPressed() throws {
        let model = try model()

        model.startRecordingHotKey()
        XCTAssertTrue(model.isRecordingHotKey)
        XCTAssertTrue(model.recordHotKey(keyCode: UInt16(kVK_ANSI_K), modifiers: [.command, .shift]))

        XCTAssertFalse(model.isRecordingHotKey)
        XCTAssertEqual(model.settings.hotkey, "Shift+Command+K")
        XCTAssertEqual(recording, [true, false])
        XCTAssertEqual(changes, 1)
        XCTAssertNil(model.notice)
    }

    func testTheClipboardHotkeyIsRecordedRefusedAsTheHotkeyAndRemoved() throws {
        let model = try model()

        model.startRecordingHotKey(SettingKey.clipboardHotkey)
        XCTAssertEqual(model.recordingHotKey, SettingKey.clipboardHotkey)
        XCTAssertTrue(model.recordHotKey(keyCode: UInt16(kVK_Space), modifiers: [.option]))
        XCTAssertEqual(model.recordingHotKey, SettingKey.clipboardHotkey, "the hotkey's own keys")
        XCTAssertEqual(
            model.notice,
            .init(
                key: SettingKey.clipboardHotkey,
                text: "Option+Space already shows Ferrolight; choose other keys"))

        XCTAssertTrue(
            model.recordHotKey(keyCode: UInt16(kVK_ANSI_V), modifiers: [.command, .option]))
        XCTAssertFalse(model.isRecordingHotKey)
        XCTAssertEqual(model.settings.clipboardHotkey, "Option+Command+V")
        XCTAssertEqual(model.settings.hotkey, "Option+Space")
        XCTAssertEqual(recording, [true, false])
        XCTAssertEqual(changes, 1)

        model.setClipboardHotKey("")
        XCTAssertEqual(model.settings.clipboardHotkey, "")
        XCTAssertEqual(changes, 2)
    }

    func testKeysTheCoreRefusesAsTheHotkeyAreExplainedAndRecordingGoesOn() throws {
        let model = try model()
        model.startRecordingHotKey()

        XCTAssertTrue(model.recordHotKey(keyCode: UInt16(kVK_ANSI_K), modifiers: []))

        XCTAssertTrue(model.isRecordingHotKey)
        XCTAssertEqual(model.notice?.key, SettingKey.hotkey)
        XCTAssertTrue(model.notice?.text.contains("modifier key") ?? false, "\(model.notice!)")
        XCTAssertEqual(model.settings.hotkey, "Option+Space")
        XCTAssertEqual(changes, 0)

        XCTAssertTrue(model.recordHotKey(keyCode: UInt16(kVK_F5), modifiers: []))
        XCTAssertFalse(model.isRecordingHotKey)
        XCTAssertEqual(model.settings.hotkey, "F5")
        XCTAssertNil(model.notice)
    }

    func testAKeyNoHotkeyCanUseIsExplainedAndRecordingGoesOn() throws {
        let model = try model()
        model.startRecordingHotKey()

        XCTAssertTrue(model.recordHotKey(keyCode: UInt16(kVK_Return), modifiers: [.command]))

        XCTAssertTrue(model.isRecordingHotKey)
        XCTAssertEqual(model.notice?.key, SettingKey.hotkey)
        XCTAssertTrue(model.notice?.text.contains("\"Return\"") ?? false, "\(model.notice!)")
        XCTAssertEqual(changes, 0)
    }

    func testEscapeStopsRecordingAndKeepsTheHotkey() throws {
        let model = try model()
        model.startRecordingHotKey()

        XCTAssertTrue(model.recordHotKey(keyCode: UInt16(kVK_Escape), modifiers: []))

        XCTAssertFalse(model.isRecordingHotKey)
        XCTAssertEqual(model.settings.hotkey, "Option+Space")
        XCTAssertEqual(recording, [true, false])
        XCTAssertNil(model.notice)
    }

    func testKeysPressedWhileNotRecordingAreLeftAlone() throws {
        let model = try model()

        XCTAssertFalse(model.recordHotKey(keyCode: UInt16(kVK_ANSI_K), modifiers: [.command]))
        XCTAssertEqual(model.settings.hotkey, "Option+Space")
    }

    func testAFolderInTheHomeFolderIsKeptAsATildePath() throws {
        let model = try model(home: "/Users/someone")

        model.addFolder("/Users/someone/Projects", to: SettingKey.excludedFolders)
        model.addFolder("/Volumes/Archive", to: SettingKey.excludedFolders)
        model.addFolder("/Users/someone/Work", to: SettingKey.indexedFolders)

        XCTAssertEqual(model.settings.excludedFolders, ["~/Projects", "/Volumes/Archive"])
        XCTAssertEqual(model.settings.indexedFolders, ["~", "~/Work"])

        model.removeFolder(at: 0, from: SettingKey.excludedFolders)
        XCTAssertEqual(model.settings.excludedFolders, ["/Volumes/Archive"])
        XCTAssertEqual(changes, 4)
    }

    func testAQuicklinkIsAddedChangedAndRemoved() throws {
        let model = try model()
        let before = model.settings.quicklinks
        var notes = Quicklink(name: "Notes", keyword: "n", address: "https://notes.example/")

        model.addQuicklink()
        model.quicklinkEdit?.link = notes
        model.saveQuicklink()
        XCTAssertNil(model.quicklinkEdit)
        XCTAssertEqual(model.settings.quicklinks, before + [notes])

        model.editQuicklink(at: notes.address)
        XCTAssertEqual(model.quicklinkEdit?.link, notes)
        notes.address = "https://notes.example/today"
        model.quicklinkEdit?.link = notes
        model.saveQuicklink()
        XCTAssertNil(model.quicklinkEdit)
        XCTAssertEqual(model.settings.quicklinks, before + [notes])

        model.removeQuicklink(at: notes.address)
        XCTAssertEqual(model.settings.quicklinks, before)
        XCTAssertEqual(changes, 3)
    }

    func testAQuicklinkRefusedStaysAsItWasTypedWithTheReason() throws {
        let model = try model()
        let before = model.settings.quicklinks
        let typed = Quicklink(name: "Notes", keyword: "g", address: "https://notes.example/")

        model.addQuicklink()
        model.quicklinkEdit?.link = typed
        model.saveQuicklink()

        XCTAssertEqual(model.quicklinkEdit?.link, typed)
        XCTAssertEqual(
            model.notice,
            SettingsModel.Notice(
                key: SettingKey.quicklinks, text: "the keyword g is already used by Google"))
        XCTAssertEqual(changes, 0)

        model.cancelQuicklink()
        XCTAssertNil(model.quicklinkEdit)
        XCTAssertNil(model.notice)
        XCTAssertEqual(model.settings.quicklinks, before)
    }

    func testAQuicklinkNoLongerInTheFileIsNotChanged() throws {
        let model = try model()
        model.editQuicklink(at: "https://not.there/")
        XCTAssertNil(model.quicklinkEdit)

        model.editQuicklink(at: try XCTUnwrap(model.settings.quicklinks.first).address)
        XCTAssertNotNil(model.quicklinkEdit)
        try edit("[web]\nquicklinks = []\n")
        model.refresh()
        XCTAssertNil(model.quicklinkEdit)
    }

    private let safari = ItemKeys(
        kind: .app, name: "Safari", locator: "/Applications/Safari.app", keyword: "", hotkey: "")

    func testAnItemIsGivenAKeywordAndAHotkeyWhichAreChangedAndRemoved() throws {
        let model = try model()

        model.editItem(safari)
        model.itemEdit?.keyword = "sf"
        model.startRecordingHotKey(SettingKey.items)
        XCTAssertTrue(model.recordHotKey(keyCode: UInt16(kVK_ANSI_S), modifiers: [.option, .shift]))
        XCTAssertEqual(model.hotKey(SettingKey.items), "Option+Shift+S")
        XCTAssertFalse(model.isRecordingHotKey)
        XCTAssertEqual(model.settings.items, [], "not before it is saved")
        model.saveItem()

        var saved = safari
        saved.keyword = "sf"
        saved.hotkey = "Option+Shift+S"
        XCTAssertNil(model.itemEdit)
        XCTAssertEqual(model.settings.items, [saved])

        model.editItem(safari)
        XCTAssertEqual(model.itemEdit, saved, "what it has already")
        model.removeHotKey(SettingKey.items)
        model.saveItem()
        saved.hotkey = ""
        XCTAssertEqual(model.settings.items, [saved])

        model.removeItem(saved)
        XCTAssertEqual(model.settings.items, [])
        XCTAssertEqual(changes, 3)
    }

    func testAnItemRefusedStaysAsItWasTypedWithTheReason() throws {
        let model = try model()
        for (keyword, hotkey, reason) in [
            ("g", "", "the keyword g is already used by Google"),
            ("", "Option+Space", "Option+Space already shows Ferrolight"),
        ] {
            model.editItem(safari)
            model.itemEdit?.keyword = keyword
            model.itemEdit?.hotkey = hotkey
            model.saveItem()

            XCTAssertEqual(model.itemEdit?.keyword, keyword)
            XCTAssertEqual(model.itemEdit?.hotkey, hotkey)
            XCTAssertEqual(model.notice?.key, SettingKey.items)
            XCTAssertEqual(model.notice?.text.hasPrefix(reason), true, "\(model.notice!)")
        }
        XCTAssertEqual(changes, 0)

        model.startRecordingHotKey(SettingKey.items)
        model.cancelItem()
        XCTAssertNil(model.itemEdit)
        XCTAssertNil(model.notice)
        XCTAssertFalse(model.isRecordingHotKey)
        XCTAssertEqual(model.settings.items, [])
    }

    func testAQuicklinksHotkeyIsRecordedOnItsForm() throws {
        let model = try model()
        let google = try XCTUnwrap(model.settings.quicklinks.first)

        model.editQuicklink(at: google.address)
        model.startRecordingHotKey(SettingKey.quicklinks)
        XCTAssertTrue(model.recordHotKey(keyCode: UInt16(kVK_ANSI_G), modifiers: [.option]))
        model.saveQuicklink()

        XCTAssertEqual(model.settings.quicklinks.first?.hotkey, "Option+G")
        XCTAssertEqual(changes, 1)
    }

    func testAHotkeyThatDoesNotWorkSaysWhyAndOneNotRegisteredYetNothing() throws {
        let model = try model()
        model.hotKeyStatuses = ["Option+Shift+S": .takenByAnotherApp, "Option+M": .registered]

        XCTAssertEqual(model.hotKeyProblem("Option+Shift+S"), "⌥⇧S is used by another app")
        XCTAssertNil(model.hotKeyProblem("Option+M"))
        XCTAssertNil(model.hotKeyProblem("Option+N"))
        XCTAssertNil(model.hotKeyProblem(""))
    }

    func testANoticeIsClearedByTheNextChangeSaved() throws {
        let model = try model()
        model.startRecordingHotKey()
        model.recordHotKey(keyCode: UInt16(kVK_ANSI_K), modifiers: [])
        XCTAssertNotNil(model.notice)
        model.cancelRecordingHotKey()

        model.setTheme(.light)

        XCTAssertNil(model.notice)
        XCTAssertFalse(model.isRecordingHotKey)
    }

    func testTheHomeFolderIsWrittenAsATildeAndOtherFoldersInFull() {
        XCTAssertEqual(SettingsModel.folderText("/Users/someone", home: "/Users/someone"), "~")
        XCTAssertEqual(
            SettingsModel.folderText("/Users/someone/Documents/Work", home: "/Users/someone/"),
            "~/Documents/Work")
        XCTAssertEqual(
            SettingsModel.folderText("/Users/someone-else/Work", home: "/Users/someone"),
            "/Users/someone-else/Work")
        XCTAssertEqual(SettingsModel.folderText("/Volumes/Archive", home: "/Users/someone"), "/Volumes/Archive")
    }

    func testTheFileEditedElsewhereIsShownOnceRefreshed() throws {
        let model = try model()
        try edit("[general]\ntheme = \"light\"\n")

        model.refresh()

        XCTAssertEqual(model.settings.theme, .light)
    }

    func testProblemsInTheFileAreShown() throws {
        try edit("[general]\ntheme = \"purple\"\n")
        let model = try model()

        XCTAssertEqual(model.settings.problems.map(\.key), ["general.theme"])
        XCTAssertEqual(model.settings.problems.first?.line, 2)
    }

    func testADamagedFileCannotBeChangedUntilItIsReset() throws {
        try edit("not [toml")
        let model = try model()
        XCTAssertTrue(model.settings.isDamaged)

        model.setTheme(.dark)
        XCTAssertEqual(model.notice?.key, SettingKey.theme)
        XCTAssertTrue(model.notice?.text.contains("not valid TOML") ?? false, "\(model.notice!)")
        XCTAssertEqual(changes, 0)

        model.reset()
        XCTAssertFalse(model.settings.isDamaged)
        XCTAssertNil(model.notice)
        XCTAssertEqual(changes, 1)
        model.setTheme(.dark)
        XCTAssertEqual(model.settings.theme, .dark)
    }
}

/// How the settings window words what the core says.
final class SettingsViewTextTests: XCTestCase {
    func testTheCoresReasonIsShownAsASentence() {
        XCTAssertEqual(
            SettingsView.sentence("needs a modifier key, such as Option+K"),
            "Needs a modifier key, such as Option+K.")
        XCTAssertEqual(SettingsView.sentence("Already one."), "Already one.")
        XCTAssertEqual(SettingsView.sentence(""), "")
    }

    func testAProblemNamesItsLineAndSetting() {
        XCTAssertEqual(
            SettingsView.describe(
                SettingsProblem(key: "general.theme", message: "must be dark", line: 2)),
            "Line 2, general.theme: must be dark")
        XCTAssertEqual(
            SettingsView.describe(SettingsProblem(key: "", message: "not TOML", line: nil)),
            "not TOML")
    }
}

/// The keys pressed while recording, written as the settings file writes the hotkey.
final class HotKeyRecordingTests: XCTestCase {
    func testModifierKeysAreWrittenInTheSettingsOrder() {
        XCTAssertEqual(
            HotKeyCombination.settingText(
                keyCode: UInt16(kVK_ANSI_K), modifiers: [.command, .shift, .option, .control]),
            "Control+Option+Shift+Command+K")
        XCTAssertEqual(
            HotKeyCombination.settingText(keyCode: UInt16(kVK_Space), modifiers: [.option]),
            "Option+Space")
        XCTAssertEqual(
            HotKeyCombination.settingText(keyCode: UInt16(kVK_ANSI_7), modifiers: [.command]),
            "Command+7")
    }

    func testAFunctionKeyIsWrittenWithoutTheFunctionFlag() {
        XCTAssertEqual(
            HotKeyCombination.settingText(
                keyCode: UInt16(kVK_F5), modifiers: [.function, .capsLock]),
            "F5")
    }

    func testAKeyNoHotkeyCanUseIsNamedForTheCoreToRefuse() {
        XCTAssertEqual(
            HotKeyCombination.settingText(keyCode: UInt16(kVK_Return), modifiers: [.command]),
            "Command+Return")
        XCTAssertEqual(
            HotKeyCombination.settingText(keyCode: UInt16(kVK_LeftArrow), modifiers: [.option]),
            "Option+Left")
        XCTAssertNil(HotKeyCombination("Command+Return"))
    }

    func testRecordedTextIsTheCombinationItNames() throws {
        let text = HotKeyCombination.settingText(
            keyCode: UInt16(kVK_ANSI_K), modifiers: [.command])
        XCTAssertEqual(HotKeyCombination(text)?.keyCode, UInt32(kVK_ANSI_K))
        XCTAssertEqual(HotKeyCombination(text)?.symbols, "⌘K")
    }
}
