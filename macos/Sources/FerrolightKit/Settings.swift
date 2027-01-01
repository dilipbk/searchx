import FerrolightCore
import Foundation

/// The dotted keys of the settings in settings.toml (ADR 0005).
public enum SettingKey {
    public static let hotkey = "general.hotkey"
    public static let theme = "general.theme"
    public static let startAtLogin = "general.start_at_login"
    public static let indexedFolders = "files.indexed_folders"
    public static let builtInDrives = "files.built_in_drives"
    public static let excludedFolders = "files.excluded_folders"
    public static let keepClipboardHistory = "clipboard.keep_history"
    public static let clipboardKeepDays = "clipboard.keep_days"
    public static let clipboardHotkey = "clipboard.hotkey"
    public static let showWindowsInSearch = "windows.show_in_search"
    public static let windowsHotkey = "windows.hotkey"
    public static let searchEngine = "web.search_engine"
    public static let quicklinks = "web.quicklinks"
    public static let items = "items"
    public static let snippets = "snippets"
    public static let downloadExchangeRates = "privacy.download_exchange_rates"
}

/// Whether Ferrolight is light, dark, or as macOS is set.
public enum Theme: String, Equatable, Sendable, CaseIterable {
    case system, light, dark
}

/// Something in the settings file that could not be used.
public struct SettingsProblem: Equatable, Sendable {
    /// The dotted key of the setting, or a table's name; empty for the whole file.
    public let key: String
    /// What is wrong, in a sentence a person can act on.
    public let message: String
    /// The line it is on, counting from 1; nil when not known.
    public let line: Int?

    public init(key: String, message: String, line: Int?) {
        self.key = key
        self.message = message
        self.line = line
    }
}

/// A Quicklink of the settings (ADR 0019).
public struct Quicklink: Equatable, Sendable {
    /// The name shown and searched for, such as "Google".
    public var name: String
    /// The one word that finds it at once, such as "g"; empty for none.
    public var keyword: String
    /// What it opens, with `{query}` where the words typed for it go.
    public var address: String
    /// The keys that open it from any app, as the file writes them; empty for none.
    public var hotkey: String

    public init(name: String, keyword: String, address: String, hotkey: String = "") {
        self.name = name
        self.keyword = keyword
        self.address = address
        self.hotkey = hotkey
    }
}

/// An app, file, folder, settings page or Command with a Keyword, a hotkey or
/// both in the settings (ADR 0020).
public struct ItemKeys: Equatable, Sendable {
    public var kind: Kind
    /// What to call it where it is listed, even when it is gone.
    public var name: String
    /// Where it is, as its Results have it.
    public var locator: String
    /// The one word that finds it at once, such as "ps"; empty for none.
    public var keyword: String
    /// The keys that open it from any app, as the file writes them; empty for none.
    public var hotkey: String
    /// Whether it is not found any more, which only the core says.
    public var isGone: Bool

    public init(
        kind: Kind, name: String, locator: String, keyword: String, hotkey: String,
        isGone: Bool = false
    ) {
        self.kind = kind
        self.name = name
        self.locator = locator
        self.keyword = keyword
        self.hotkey = hotkey
        self.isGone = isGone
    }

    /// Whether it is about the same Item as `other`, whatever keys each has.
    func isSame(as other: ItemKeys) -> Bool {
        kind == other.kind && locator == other.locator
    }
}

/// The settings as the core read them at one moment. The core applies the
/// folders, the clipboard's days, the search engine and the exchange rates
/// itself; the app applies the hotkeys, the theme, starting at login and
/// keeping a clipboard history.
public struct AppSettings: Equatable, Sendable {
    /// The keys that show and hide Ferrolight, as the file writes them, such
    /// as "Option+Space".
    public var hotkey: String
    public var theme: Theme
    public var startsAtLogin: Bool
    public var indexedFolders: [String]
    /// Whether this Mac's built-in drives are indexed with the home folder.
    public var indexesBuiltInDrives: Bool
    public var excludedFolders: [String]
    /// Nil until the person has been asked.
    public var keepsClipboardHistory: Bool?
    public var clipboardKeepDays: Int
    /// The keys that show the clipboard history at once, as `hotkey`; empty for none.
    public var clipboardHotkey: String
    /// Whether an ordinary search finds open windows; `/window` always does.
    public var showsWindowsInSearch = true
    /// The keys that show the open windows at once, as `hotkey`; empty for none.
    public var windowsHotkey = ""
    /// The search engine's key, such as "duckduckgo".
    public var searchEngine: String
    /// Those the file lists, in its order, or the ones that come with Ferrolight
    /// while it lists none.
    public var quicklinks: [Quicklink] = []
    /// The other Items with a Keyword or a hotkey, in the order of the file.
    public var items: [ItemKeys] = []
    /// The Snippets, by name.
    public var snippets: [Snippet] = []
    public var downloadsExchangeRates: Bool
    /// What in the file could not be used, in the order of its lines.
    public var problems: [SettingsProblem]
    /// Whether the file is not TOML at all, so every setting has its default.
    public var isDamaged: Bool
    /// Where the file is, for opening it in a text editor.
    public var path: String
    /// Why the core refused the last change asked of it, in words a person can
    /// act on; nil once a change is saved, and after a reload or a reset.
    public var refusal: String?

    /// The hotkeys of the Quicklinks, the other Items and the Snippets, no two the same, as the
    /// file writes them (ADR 0020).
    var itemHotKeys: [String] {
        (quicklinks.map(\.hotkey) + items.map(\.hotkey) + snippets.map(\.hotkey)).filter { !$0.isEmpty }
    }

    /// Every setting's default, as a new file gives them; for tests.
    static let defaults = AppSettings(
        hotkey: "Option+Space", theme: .system, startsAtLogin: false, indexedFolders: ["~"],
        indexesBuiltInDrives: true, excludedFolders: [], keepsClipboardHistory: nil, clipboardKeepDays: 30,
        clipboardHotkey: "", searchEngine: "google", downloadsExchangeRates: true, problems: [],
        isDamaged: false,
        path: "", refusal: nil)

    /// Something the app does because a setting changed.
    public enum Change: Equatable, Sendable {
        /// Register the hotkey again.
        case hotkey
        /// Register the clipboard history's hotkey again, or none.
        case clipboardHotkey
        /// Register the open windows' hotkey again, or none.
        case windowsHotkey
        /// Register the hotkeys of the Quicklinks, the other Items and the Snippets again.
        case itemHotKeys
        /// Show Ferrolight light, dark or as macOS is set.
        case theme
        /// Start Ferrolight when the person logs in, or stop doing so.
        case startAtLogin
        /// Open the clipboard history, close it, or ask whether to keep one.
        case clipboardHistory
        /// Download the exchange rates now if they are due.
        case exchangeRatesTurnedOn
    }

    /// What the app does now that the settings are these, having applied
    /// `before`; with no settings before, at launch, everything it applies.
    public func changes(since before: AppSettings?) -> [Change] {
        guard let before else {
            return [
                .hotkey, .clipboardHotkey, .windowsHotkey, .itemHotKeys, .theme, .startAtLogin,
                .clipboardHistory,
            ]
        }
        var changes: [Change] = []
        if hotkey != before.hotkey { changes.append(.hotkey) }
        if clipboardHotkey != before.clipboardHotkey { changes.append(.clipboardHotkey) }
        if windowsHotkey != before.windowsHotkey { changes.append(.windowsHotkey) }
        if itemHotKeys != before.itemHotKeys { changes.append(.itemHotKeys) }
        if theme != before.theme { changes.append(.theme) }
        if startsAtLogin != before.startsAtLogin { changes.append(.startAtLogin) }
        if keepsClipboardHistory != before.keepsClipboardHistory {
            changes.append(.clipboardHistory)
        }
        if downloadsExchangeRates, !before.downloadsExchangeRates {
            changes.append(.exchangeRatesTurnedOn)
        }
        return changes
    }
}

/// What became of changing a setting.
public enum SettingChange: Equatable, Sendable {
    /// Changed, saved and applied.
    case saved
    /// The key is not a setting.
    case unknownKey
    /// The setting takes another kind of value.
    case wrongType
    /// The value is not one the setting can take.
    case invalid
    /// The file is not TOML, so it was not changed: fix it, or reset it.
    case damaged
    /// No data directory, or the file could not be written.
    case failed

    init(code: UInt32) {
        switch code {
        case UInt32(FERROLIGHT_SET_SETTING_SAVED): self = .saved
        case UInt32(FERROLIGHT_SET_SETTING_UNKNOWN_KEY): self = .unknownKey
        case UInt32(FERROLIGHT_SET_SETTING_WRONG_TYPE): self = .wrongType
        case UInt32(FERROLIGHT_SET_SETTING_INVALID): self = .invalid
        case UInt32(FERROLIGHT_SET_SETTING_DAMAGED): self = .damaged
        default: self = .failed
        }
    }
}

// The settings file, kept by the core in the data directory.
extension Core {
    /// The settings as they are now; nil without a data directory. Read them
    /// again after changing one.
    public func settings() -> AppSettings? {
        guard let settings = ferrolight_core_settings(handle) else { return nil }
        defer { ferrolight_settings_free(settings) }

        func withKey<T>(_ key: String, _ body: (UnsafePointer<UInt8>?, Int) -> T) -> T {
            var key = key
            return key.withUTF8 { body($0.baseAddress, $0.count) }
        }
        func bool(_ key: String) -> Bool? {
            var value = false
            let found = withKey(key) { ferrolight_settings_bool(settings, $0, $1, &value) }
            return found ? value : nil
        }
        func number(_ key: String) -> Int? {
            var value: UInt32 = 0
            let found = withKey(key) { ferrolight_settings_number(settings, $0, $1, &value) }
            return found ? Int(value) : nil
        }
        func text(_ key: String) -> String {
            var length = 0
            let pointer = withKey(key) { ferrolight_settings_text(settings, $0, $1, &length) }
            return Self.string(pointer, length)
        }
        func list(_ key: String) -> [String] {
            let count = withKey(key) { ferrolight_settings_list_count(settings, $0, $1) }
            return (0..<count).map { index in
                var length = 0
                let pointer = withKey(key) {
                    ferrolight_settings_list_item(settings, $0, $1, index, &length)
                }
                return Self.string(pointer, length)
            }
        }

        let problems = (0..<ferrolight_settings_problem_count(settings)).compactMap {
            index -> SettingsProblem? in
            var problem = FerrolightSettingsProblem()
            guard ferrolight_settings_problem(settings, index, &problem) else { return nil }
            return SettingsProblem(
                key: Self.string(problem.key, problem.key_len),
                message: Self.string(problem.message, problem.message_len),
                line: problem.line == 0 ? nil : Int(problem.line))
        }
        let quicklinks = (0..<ferrolight_settings_quicklink_count(settings)).compactMap {
            index -> Quicklink? in
            var link = FerrolightQuicklink()
            guard ferrolight_settings_quicklink(settings, index, &link) else { return nil }
            return Quicklink(
                name: Self.string(link.name, link.name_len),
                keyword: Self.string(link.keyword, link.keyword_len),
                address: Self.string(link.address, link.address_len),
                hotkey: Self.string(link.hotkey, link.hotkey_len))
        }
        let items = (0..<ferrolight_settings_item_count(settings)).compactMap {
            index -> ItemKeys? in
            var item = FerrolightItemKeys()
            guard ferrolight_settings_item(settings, index, &item),
                let kind = Kind(code: item.kind)
            else { return nil }
            return ItemKeys(
                kind: kind,
                name: Self.string(item.name, item.name_len),
                locator: Self.string(item.locator, item.locator_len),
                keyword: Self.string(item.keyword, item.keyword_len),
                hotkey: Self.string(item.hotkey, item.hotkey_len),
                isGone: item.gone)
        }
        let snippets = (0..<ferrolight_settings_snippet_count(settings)).compactMap {
            index -> Snippet? in
            var snippet = FerrolightSnippet()
            guard ferrolight_settings_snippet(settings, index, &snippet) else { return nil }
            return Snippet(
                name: Self.string(snippet.name, snippet.name_len),
                text: Self.string(snippet.text, snippet.text_len),
                keyword: Self.string(snippet.keyword, snippet.keyword_len),
                hotkey: Self.string(snippet.hotkey, snippet.hotkey_len))
        }
        var pathLength = 0
        let path = Self.string(ferrolight_settings_path(settings, &pathLength), pathLength)
        var refusalLength = 0
        let refusal = ferrolight_settings_refusal(settings, &refusalLength).map {
            Self.string($0, refusalLength)
        }

        return AppSettings(
            hotkey: text(SettingKey.hotkey),
            theme: Theme(rawValue: text(SettingKey.theme)) ?? .system,
            startsAtLogin: bool(SettingKey.startAtLogin) ?? false,
            indexedFolders: list(SettingKey.indexedFolders),
            indexesBuiltInDrives: bool(SettingKey.builtInDrives) ?? true,
            excludedFolders: list(SettingKey.excludedFolders),
            keepsClipboardHistory: bool(SettingKey.keepClipboardHistory),
            clipboardKeepDays: number(SettingKey.clipboardKeepDays) ?? 30,
            clipboardHotkey: text(SettingKey.clipboardHotkey),
            showsWindowsInSearch: bool(SettingKey.showWindowsInSearch) ?? true,
            windowsHotkey: text(SettingKey.windowsHotkey),
            searchEngine: text(SettingKey.searchEngine),
            quicklinks: quicklinks,
            items: items,
            snippets: snippets,
            downloadsExchangeRates: bool(SettingKey.downloadExchangeRates) ?? true,
            problems: problems,
            isDamaged: ferrolight_settings_damaged(settings),
            path: path, refusal: refusal)
    }

    /// Changes the true-or-false setting `key` and saves it. Writes one small file.
    @discardableResult
    public func setSetting(_ key: String, to value: Bool) -> SettingChange {
        var key = key
        return SettingChange(
            code: key.withUTF8 {
                ferrolight_core_set_setting_bool(handle, $0.baseAddress, $0.count, value)
            })
    }

    /// Changes the number setting `key` and saves it; a number below 0 or past
    /// what the core holds is invalid. Writes one small file.
    @discardableResult
    public func setSetting(_ key: String, to value: Int) -> SettingChange {
        guard let number = UInt32(exactly: value) else { return .invalid }
        var key = key
        return SettingChange(
            code: key.withUTF8 {
                ferrolight_core_set_setting_number(handle, $0.baseAddress, $0.count, number)
            })
    }

    /// Changes the text setting `key`, such as the hotkey or a choice, and
    /// saves it as the core writes it. Writes one small file.
    @discardableResult
    public func setSetting(_ key: String, to value: String) -> SettingChange {
        var key = key
        var value = value
        let code = key.withUTF8 { keyBytes in
            value.withUTF8 { valueBytes in
                ferrolight_core_set_setting_text(
                    handle, keyBytes.baseAddress, keyBytes.count, valueBytes.baseAddress,
                    valueBytes.count)
            }
        }
        return SettingChange(code: code)
    }

    /// Changes the list setting `key`, such as the folders, and saves it.
    /// Writes one small file.
    @discardableResult
    public func setSetting(_ key: String, to value: [String]) -> SettingChange {
        var key = key
        let code = Self.withTexts(value) { texts, count in
            key.withUTF8 {
                ferrolight_core_set_setting_list(handle, $0.baseAddress, $0.count, texts, count)
            }
        }
        return SettingChange(code: code)
    }

    /// Changes the Quicklink of the settings that opens `address` to `link`, or
    /// removes it for nil; with no `address`, adds `link`. Saves the list; when
    /// it is refused, the settings' `refusal` says why. Writes one small file.
    @discardableResult
    public func changeQuicklink(at address: String?, to link: Quicklink?) -> SettingChange {
        let parts = [
            address ?? "", link?.name ?? "", link?.keyword ?? "", link?.address ?? "",
            link?.hotkey ?? "",
        ]
        let code = Self.withTexts(parts) { texts, _ -> UInt32 in
            guard let texts else { return UInt32(FERROLIGHT_SET_SETTING_FAILED) }
            let given = FerrolightQuicklink(
                name: texts[1].text, name_len: texts[1].len,
                keyword: texts[2].text, keyword_len: texts[2].len,
                address: texts[3].text, address_len: texts[3].len,
                hotkey: texts[4].text, hotkey_len: texts[4].len)
            return withUnsafePointer(to: given) {
                ferrolight_core_change_quicklink(
                    handle, texts[0].text, texts[0].len, link == nil ? nil : $0)
            }
        }
        return SettingChange(code: code)
    }

    /// Gives the Item of the Kind and at the locator of `item` its Keyword and
    /// hotkey, in place of any it has; with neither, it is taken off the list.
    /// When it is refused, the settings' `refusal` says why, naming what has the
    /// Keyword or the hotkey already. Writes one small file.
    @discardableResult
    public func changeItem(_ item: ItemKeys) -> SettingChange {
        let parts = [item.name, item.locator, item.keyword, item.hotkey]
        let code = Self.withTexts(parts) { texts, _ -> UInt32 in
            guard let texts else { return UInt32(FERROLIGHT_SET_SETTING_FAILED) }
            let given = FerrolightItemKeys(
                name: texts[0].text, name_len: texts[0].len,
                locator: texts[1].text, locator_len: texts[1].len,
                keyword: texts[2].text, keyword_len: texts[2].len,
                hotkey: texts[3].text, hotkey_len: texts[3].len,
                kind: item.kind.code, gone: false)
            return withUnsafePointer(to: given) { ferrolight_core_change_item(handle, $0) }
        }
        return SettingChange(code: code)
    }

    /// Tells the core where this Mac's built-in drives are, and any other place
    /// on it a person keeps files outside the home folder: while the settings
    /// index the home folder and `files.built_in_drives` is on, the next
    /// `indexFolders` indexes them too.
    @discardableResult
    public func setDrives(_ paths: [String]) -> Bool {
        Self.withTexts(paths) { ferrolight_core_set_drives(handle, $0, $1) }
    }

    /// Calls `body` with `items` as the core takes a list of texts: none is null.
    static func withTexts<Result>(
        _ items: [String], _ body: (UnsafePointer<FerrolightText>?, Int) -> Result
    ) -> Result {
        // Every item's bytes, one after another, so all stay alive through the call.
        var bytes: [UInt8] = []
        var ranges: [Range<Int>] = []
        for item in items {
            let start = bytes.count
            bytes.append(contentsOf: item.utf8)
            ranges.append(start..<bytes.count)
        }
        return bytes.withUnsafeBufferPointer { buffer in
            let texts = ranges.map { range in
                FerrolightText(
                    text: range.isEmpty ? nil : buffer.baseAddress.map { $0 + range.lowerBound },
                    len: range.count)
            }
            return texts.withUnsafeBufferPointer { list in
                body(list.isEmpty ? nil : list.baseAddress, list.count)
            }
        }
    }

    /// Reads the settings file again, as after an edit in a text editor, and
    /// applies what the core applies. False without a data directory.
    @discardableResult
    public func reloadSettings() -> Bool {
        ferrolight_core_reload_settings(handle)
    }

    /// Replaces the settings file with every setting's default, keeping the
    /// old one beside it as settings.toml.old. False if it could not be written.
    @discardableResult
    public func resetSettings() -> Bool {
        ferrolight_core_reset_settings(handle)
    }

    /// Whether first-run setup is still to be gone through on this Mac: the
    /// core keeps that beside settings.toml, never in it, so a settings file
    /// copied from another Mac still leads to setup here. False without a
    /// data directory.
    public func setupDue() -> Bool {
        ferrolight_core_setup_due(handle)
    }

    /// Records that first-run setup was finished on this Mac. False without a
    /// data directory, or if the record could not be written. Writes one small file.
    @discardableResult
    public func finishSetup() -> Bool {
        ferrolight_core_finish_setup(handle)
    }

    /// Whether `version` of the app may offer to move itself to Applications:
    /// true until the offer was turned down for that same version. False
    /// without a data directory.
    public func moveOfferDue(version: String) -> Bool {
        var version = version
        return version.withUTF8 {
            ferrolight_core_move_offer_due(handle, $0.baseAddress, $0.count)
        }
    }

    /// Records that the offer to move was turned down for `version`. False
    /// without a data directory, or if the record could not be written. Writes
    /// one small file.
    @discardableResult
    public func declineMoveOffer(version: String) -> Bool {
        var version = version
        return version.withUTF8 {
            ferrolight_core_decline_move_offer(handle, $0.baseAddress, $0.count)
        }
    }
}

/// Moves the values the app kept in UserDefaults before settings.toml into
/// it, once: each is forgotten as soon as the settings hold it, or cannot.
public enum SettingsMigration {
    /// The UserDefaults keys of the older app and the settings they became.
    static let keys: [(defaultsKey: String, setting: String)] = [
        ("DownloadExchangeRates", SettingKey.downloadExchangeRates),
        ("KeepClipboardHistory", SettingKey.keepClipboardHistory),
        ("ClipboardHistoryDays", SettingKey.clipboardKeepDays),
    ]

    /// Moves every older value in `defaults` into the settings `core` keeps.
    /// One that could not be saved, as while the file is damaged, is kept to
    /// be moved the next time.
    public static func migrate(from defaults: UserDefaults, to core: Core) {
        for (defaultsKey, setting) in keys {
            guard let value = defaults.object(forKey: defaultsKey) else { continue }
            let change: SettingChange
            if setting == SettingKey.clipboardKeepDays {
                change = core.setSetting(setting, to: (value as? Int) ?? 0)
            } else if let flag = value as? Bool {
                change = core.setSetting(setting, to: flag)
            } else {
                change = .wrongType
            }
            switch change {
            case .damaged, .failed:
                NSLog("Ferrolight could not move %@ into its settings yet", defaultsKey)
            case .saved, .unknownKey, .wrongType, .invalid:
                defaults.removeObject(forKey: defaultsKey)
            }
        }
    }
}
