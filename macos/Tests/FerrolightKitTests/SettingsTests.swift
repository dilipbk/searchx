import Foundation
import XCTest

@testable import FerrolightKit

/// The settings file, seen through the Swift wrapper: read from the core,
/// changed through it, and the app's older UserDefaults values moved into it
/// once. What each setting may hold is specified in Rust; these prove the
/// values cross the boundary intact.
final class SettingsTests: XCTestCase {
    /// A core keeping its settings in `folder`.
    private func core(in folder: TempFolder) throws -> Core {
        let core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(folder.path))
        return core
    }

    private func write(_ text: String, in folder: TempFolder) throws {
        try text.write(toFile: folder.at("settings.toml"), atomically: true, encoding: .utf8)
    }

    func testThereAreNoSettingsWithoutADataDirectory() throws {
        let core = try XCTUnwrap(Core())

        XCTAssertNil(core.settings())
        XCTAssertEqual(core.setSetting(SettingKey.theme, to: "dark"), .failed)
    }

    func testANewSettingsFileGivesEverySettingItsDefault() throws {
        let data = try TempFolder("settings-defaults")
        let settings = try XCTUnwrap(core(in: data).settings())

        XCTAssertEqual(settings.hotkey, "Option+Space")
        XCTAssertEqual(settings.theme, .system)
        XCTAssertFalse(settings.startsAtLogin)
        XCTAssertEqual(settings.indexedFolders, ["~"])
        XCTAssertTrue(settings.indexesBuiltInDrives)
        XCTAssertEqual(settings.excludedFolders, [])
        XCTAssertNil(settings.keepsClipboardHistory)
        XCTAssertEqual(settings.clipboardKeepDays, 30)
        XCTAssertEqual(settings.clipboardHotkey, "")
        XCTAssertEqual(settings.searchEngine, "google")
        XCTAssertTrue(settings.downloadsExchangeRates)
        XCTAssertEqual(settings.problems, [])
        XCTAssertFalse(settings.isDamaged)
        XCTAssertEqual(settings.path, data.at("settings.toml"))
    }

    func testQuicklinksAreAddedChangedRemovedAndRefusedWithTheReason() throws {
        let data = try TempFolder("settings-quicklinks")
        let core = try core(in: data)
        let before = try XCTUnwrap(core.settings()).quicklinks
        XCTAssertEqual(
            before.first,
            Quicklink(
                name: "Google", keyword: "g", address: "https://www.google.com/search?q={query}"))
        var notes = Quicklink(
            name: "Größe", keyword: "größe", address: "https://notes.example/standup")

        XCTAssertEqual(core.changeQuicklink(at: nil, to: notes), .saved)
        XCTAssertEqual(core.settings()?.quicklinks, before + [notes])
        XCTAssertEqual(core.search("größe", limit: 5).first?.locator, notes.address)

        notes.keyword = ""
        XCTAssertEqual(core.changeQuicklink(at: notes.address, to: notes), .saved)
        XCTAssertEqual(core.settings()?.quicklinks.last?.keyword, "")

        notes.keyword = "g"
        XCTAssertEqual(core.changeQuicklink(at: notes.address, to: notes), .invalid)
        XCTAssertNotNil(core.settings()?.refusal)

        XCTAssertEqual(core.changeQuicklink(at: notes.address, to: nil), .saved)
        XCTAssertEqual(core.settings()?.quicklinks, before)
        XCTAssertEqual(core.changeQuicklink(at: notes.address, to: nil), .invalid)
    }

    func testAnItemsKeywordAndHotkeyAreChangedShownPressedAndRefusedWithTheReason() throws {
        let data = try TempFolder("settings-items")
        let core = try core(in: data)
        let paint = Item(name: "Größe Paint", locator: "/Applications/Größe Paint.app")
        let notes = Item(name: "Notes", locator: "/Applications/Notes.app")
        core.replaceItems(kind: .app, items: [paint, notes])
        var keys = ItemKeys(
            kind: .app, name: paint.name, locator: paint.locator, keyword: "gp",
            hotkey: "Option+Shift+P")
        XCTAssertEqual(core.settings()?.items, [])

        XCTAssertEqual(core.changeItem(keys), .saved)
        XCTAssertEqual(core.settings()?.items, [keys])
        XCTAssertEqual(core.search("GP", limit: 5).first?.locator, paint.locator)
        XCTAssertEqual(core.search("GP", limit: 5).first?.keyword, "gp")
        XCTAssertNil(core.search("notes", limit: 5).first?.keyword)
        XCTAssertEqual(core.pressed("Option+Shift+P")?.locator, paint.locator)
        XCTAssertNil(core.pressed("Option+Shift+O"))

        let taken = ItemKeys(
            kind: .app, name: notes.name, locator: notes.locator, keyword: "gp", hotkey: "")
        XCTAssertEqual(core.changeItem(taken), .invalid)
        XCTAssertEqual(core.settings()?.refusal?.contains(paint.name), true)

        core.replaceItems(kind: .app, items: [notes])
        XCTAssertEqual(core.pressed("Option+Shift+P")?.name, "Größe Paint was not found")
        XCTAssertEqual(core.pressed("Option+Shift+P")?.isChoosable, false)
        XCTAssertEqual(core.settings()?.items.first?.isGone, true)

        keys.keyword = ""
        keys.hotkey = ""
        XCTAssertEqual(core.changeItem(keys), .saved)
        XCTAssertEqual(core.settings()?.items, [])
    }

    func testAQuicklinksHotkeyIsKeptAndGivesWhatToPutInTheField() throws {
        let data = try TempFolder("settings-quicklink-hotkey")
        let core = try core(in: data)
        var google = try XCTUnwrap(core.settings()?.quicklinks.first)
        google.hotkey = "Option+G"

        XCTAssertEqual(core.changeQuicklink(at: google.address, to: google), .saved)

        XCTAssertEqual(core.settings()?.quicklinks.first, google)
        XCTAssertEqual(core.pressed("Option+G")?.fill, "g ")
    }

    func testEveryKindOfSettingChangedThroughTheCoreIsReadBack() throws {
        let data = try TempFolder("settings-change")
        let core = try core(in: data)

        XCTAssertEqual(core.setSetting(SettingKey.hotkey, to: "cmd + shift + k"), .saved)
        XCTAssertEqual(core.setSetting(SettingKey.theme, to: "Dark"), .saved)
        XCTAssertEqual(core.setSetting(SettingKey.startAtLogin, to: true), .saved)
        XCTAssertEqual(core.setSetting(SettingKey.builtInDrives, to: false), .saved)
        XCTAssertEqual(
            core.setSetting(SettingKey.excludedFolders, to: ["~/Library", "/Volumes/Café 東京"]),
            .saved)
        XCTAssertEqual(core.setSetting(SettingKey.keepClipboardHistory, to: false), .saved)
        XCTAssertEqual(core.setSetting(SettingKey.clipboardKeepDays, to: 7), .saved)
        XCTAssertEqual(core.setSetting(SettingKey.clipboardHotkey, to: "cmd+opt+v"), .saved)
        XCTAssertEqual(core.setSetting(SettingKey.searchEngine, to: "duckduckgo"), .saved)
        XCTAssertEqual(core.setSetting(SettingKey.downloadExchangeRates, to: false), .saved)

        let settings = try XCTUnwrap(core.settings())
        XCTAssertEqual(settings.hotkey, "Shift+Command+K")
        XCTAssertEqual(settings.theme, .dark)
        XCTAssertTrue(settings.startsAtLogin)
        XCTAssertFalse(settings.indexesBuiltInDrives)
        XCTAssertEqual(settings.excludedFolders, ["~/Library", "/Volumes/Café 東京"])
        XCTAssertEqual(settings.keepsClipboardHistory, false)
        XCTAssertEqual(settings.clipboardKeepDays, 7)
        XCTAssertEqual(settings.clipboardHotkey, "Option+Command+V")
        XCTAssertEqual(settings.searchEngine, "duckduckgo")
        XCTAssertFalse(settings.downloadsExchangeRates)
        let file = try String(contentsOfFile: settings.path, encoding: .utf8)
        XCTAssertTrue(file.contains("theme = \"dark\""), file)
    }

    func testAChangeTheCoreRefusesSaysWhy() throws {
        let data = try TempFolder("settings-refused")
        let core = try core(in: data)

        XCTAssertEqual(core.setSetting("general.colour", to: "red"), .unknownKey)
        XCTAssertEqual(core.setSetting(SettingKey.theme, to: true), .wrongType)
        XCTAssertEqual(core.setSetting(SettingKey.theme, to: "purple"), .invalid)
        XCTAssertEqual(core.setSetting(SettingKey.clipboardKeepDays, to: 0), .invalid)
        XCTAssertEqual(core.setSetting(SettingKey.clipboardKeepDays, to: -3), .invalid)
        XCTAssertEqual(try XCTUnwrap(core.settings()).theme, .system)
    }

    func testTheCoreSaysWhyItRefusedAChangeUntilOneIsSaved() throws {
        let data = try TempFolder("settings-refusal")
        let core = try core(in: data)
        XCTAssertNil(try XCTUnwrap(core.settings()).refusal)

        XCTAssertEqual(core.setSetting(SettingKey.hotkey, to: "K"), .invalid)
        let why = try XCTUnwrap(core.settings()?.refusal)
        XCTAssertTrue(why.contains("modifier key"), why)

        XCTAssertEqual(core.setSetting(SettingKey.theme, to: "dark"), .saved)
        XCTAssertNil(try XCTUnwrap(core.settings()).refusal)
    }

    func testAnEditInATextEditorIsReadOnceTheSettingsAreReloaded() throws {
        let data = try TempFolder("settings-reload")
        let core = try core(in: data)
        XCTAssertEqual(try XCTUnwrap(core.settings()).theme, .system)

        try write("[general]\ntheme = \"light\"\nhotkey = \"Control+F5\"\n", in: data)
        XCTAssertTrue(core.reloadSettings())

        let settings = try XCTUnwrap(core.settings())
        XCTAssertEqual(settings.theme, .light)
        XCTAssertEqual(settings.hotkey, "Control+F5")
    }

    func testAValueTheCoreCannotUseIsAProblemOnItsLine() throws {
        let data = try TempFolder("settings-problem")
        try write("[general]\n\ntheme = \"purple\"\n", in: data)
        let settings = try XCTUnwrap(core(in: data).settings())

        XCTAssertEqual(settings.theme, .system)
        XCTAssertEqual(settings.problems.count, 1)
        XCTAssertEqual(settings.problems.first?.key, "general.theme")
        XCTAssertEqual(settings.problems.first?.line, 3)
        XCTAssertFalse(settings.problems.first?.message.isEmpty ?? true)
        XCTAssertFalse(settings.isDamaged)
    }

    func testADamagedFileIsNotChangedUntilItIsReset() throws {
        let data = try TempFolder("settings-damaged")
        try write("this is [not toml", in: data)
        let core = try core(in: data)
        XCTAssertTrue(try XCTUnwrap(core.settings()).isDamaged)

        XCTAssertEqual(core.setSetting(SettingKey.theme, to: "dark"), .damaged)
        XCTAssertTrue(core.resetSettings())

        XCTAssertFalse(try XCTUnwrap(core.settings()).isDamaged)
        XCTAssertEqual(core.setSetting(SettingKey.theme, to: "dark"), .saved)
        XCTAssertTrue(FileManager.default.fileExists(atPath: data.at("settings.toml.old")))
    }
}

/// The values the app kept in UserDefaults before the settings file, moved
/// into it the first time this version starts.
final class SettingsMigrationTests: XCTestCase {
    private var suiteName = ""
    private var defaults: UserDefaults!

    override func setUpWithError() throws {
        suiteName = "io.github.dilipbk.ferrolight.tests.\(UUID().uuidString)"
        defaults = try XCTUnwrap(UserDefaults(suiteName: suiteName))
    }

    override func tearDown() {
        defaults.removePersistentDomain(forName: suiteName)
    }

    private func core(in folder: TempFolder) throws -> Core {
        let core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(folder.path))
        return core
    }

    func testTheOlderValuesAreMovedIntoTheSettingsFileAndForgotten() throws {
        let data = try TempFolder("migrate")
        let core = try core(in: data)
        defaults.set(false, forKey: "DownloadExchangeRates")
        defaults.set(true, forKey: "KeepClipboardHistory")
        defaults.set(7, forKey: "ClipboardHistoryDays")

        SettingsMigration.migrate(from: defaults, to: core)

        let settings = try XCTUnwrap(core.settings())
        XCTAssertFalse(settings.downloadsExchangeRates)
        XCTAssertEqual(settings.keepsClipboardHistory, true)
        XCTAssertEqual(settings.clipboardKeepDays, 7)
        XCTAssertNil(defaults.object(forKey: "DownloadExchangeRates"))
        XCTAssertNil(defaults.object(forKey: "KeepClipboardHistory"))
        XCTAssertNil(defaults.object(forKey: "ClipboardHistoryDays"))
    }

    func testWithNothingKeptBeforeTheSettingsKeepTheirDefaults() throws {
        let data = try TempFolder("migrate-nothing")
        let core = try core(in: data)

        SettingsMigration.migrate(from: defaults, to: core)

        let settings = try XCTUnwrap(core.settings())
        XCTAssertTrue(settings.downloadsExchangeRates)
        XCTAssertNil(settings.keepsClipboardHistory)
        XCTAssertEqual(settings.clipboardKeepDays, 30)
    }

    func testAMovedValueDoesNotOverwriteALaterChange() throws {
        let data = try TempFolder("migrate-once")
        let core = try core(in: data)
        defaults.set(false, forKey: "KeepClipboardHistory")
        SettingsMigration.migrate(from: defaults, to: core)
        XCTAssertEqual(core.setSetting(SettingKey.keepClipboardHistory, to: true), .saved)

        SettingsMigration.migrate(from: defaults, to: core)

        XCTAssertEqual(try XCTUnwrap(core.settings()).keepsClipboardHistory, true)
    }

    func testAValueTheSettingsCannotHoldIsDroppedAndTheRestMoved() throws {
        let data = try TempFolder("migrate-invalid")
        let core = try core(in: data)
        defaults.set(900, forKey: "ClipboardHistoryDays")
        defaults.set(false, forKey: "DownloadExchangeRates")

        SettingsMigration.migrate(from: defaults, to: core)

        let settings = try XCTUnwrap(core.settings())
        XCTAssertEqual(settings.clipboardKeepDays, 30)
        XCTAssertFalse(settings.downloadsExchangeRates)
        XCTAssertNil(defaults.object(forKey: "ClipboardHistoryDays"))
    }

    func testWhileTheFileIsDamagedTheOlderValuesAreKeptForLater() throws {
        let data = try TempFolder("migrate-damaged")
        try "not = [toml".write(
            toFile: data.at("settings.toml"), atomically: true, encoding: .utf8)
        let core = try core(in: data)
        defaults.set(false, forKey: "DownloadExchangeRates")

        SettingsMigration.migrate(from: defaults, to: core)

        XCTAssertEqual(defaults.object(forKey: "DownloadExchangeRates") as? Bool, false)
    }
}

/// What the app does when the settings change, worked out from the settings
/// before and after.
final class SettingsChangeTests: XCTestCase {
    private func settings(_ change: (inout AppSettings) -> Void = { _ in }) -> AppSettings {
        var settings = AppSettings.defaults
        change(&settings)
        return settings
    }

    func testAtLaunchEverySettingTheAppAppliesIsApplied() {
        XCTAssertEqual(
            settings().changes(since: nil),
            [
                .hotkey, .clipboardHotkey, .windowsHotkey, .itemHotKeys, .theme, .startAtLogin,
                .clipboardHistory,
            ])
    }

    func testNothingChangedIsNothingToDo() {
        XCTAssertEqual(settings().changes(since: settings()), [])
    }

    func testEachSettingTheAppAppliesIsAppliedWhenItChanges() {
        let before = settings()
        XCTAssertEqual(settings { $0.hotkey = "Command+Space" }.changes(since: before), [.hotkey])
        XCTAssertEqual(settings { $0.clipboardHotkey = "F5" }.changes(since: before), [.clipboardHotkey])
        XCTAssertEqual(settings { $0.windowsHotkey = "F7" }.changes(since: before), [.windowsHotkey])
        XCTAssertEqual(settings { $0.theme = .dark }.changes(since: before), [.theme])
        XCTAssertEqual(
            settings { $0.startsAtLogin = true }.changes(since: before), [.startAtLogin])
        XCTAssertEqual(
            settings { $0.keepsClipboardHistory = true }.changes(since: before),
            [.clipboardHistory])
    }

    func testTheHotkeysOfItemsAndQuicklinksAreRegisteredAgainOnlyWhenOneOfThemChanges() {
        let mail = ItemKeys(
            kind: .app, name: "Mail", locator: "/Applications/Mail.app", keyword: "m",
            hotkey: "Option+M")
        let before = settings { $0.items = [mail] }
        XCTAssertEqual(before.itemHotKeys, ["Option+M"])
        XCTAssertEqual(before.changes(since: settings()), [.itemHotKeys])

        XCTAssertEqual(settings { $0.items = [mail]; $0.items[0].keyword = "" }.changes(since: before), [])
        XCTAssertEqual(
            settings { $0.items = [mail]; $0.items[0].hotkey = "" }.changes(since: before),
            [.itemHotKeys])
        let google = settings {
            $0.items = [mail]
            $0.quicklinks = [
                Quicklink(
                    name: "Google", keyword: "g", address: "https://google.com/", hotkey: "Option+G")
            ]
        }
        XCTAssertEqual(google.itemHotKeys, ["Option+G", "Option+M"])
        XCTAssertEqual(google.changes(since: before), [.itemHotKeys])
    }

    func testTurningTheExchangeRatesOnChecksThemAndTurningThemOffDoesNot() {
        let on = settings()
        let off = settings { $0.downloadsExchangeRates = false }
        XCTAssertEqual(on.changes(since: off), [.exchangeRatesTurnedOn])
        XCTAssertEqual(off.changes(since: on), [])
    }

    func testSettingsTheCoreAppliesItselfAreNothingForTheAppToDo() {
        let before = settings()
        let after = settings {
            $0.indexedFolders = ["~/Documents"]
            $0.indexesBuiltInDrives = false
            $0.excludedFolders = ["~/Library"]
            $0.clipboardKeepDays = 7
            $0.searchEngine = "kagi"
            $0.problems = [SettingsProblem(key: "general.theme", message: "no", line: 2)]
        }
        XCTAssertEqual(after.changes(since: before), [])
    }
}
