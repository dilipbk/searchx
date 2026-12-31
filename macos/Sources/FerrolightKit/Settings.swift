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
    public static let searchEngine = "web.search_engine"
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

    public init(name: String, keyword: String, address: String) {
        self.name = name
        self.keyword = keyword
        self.address = address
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
    /// The search engine's key, such as "duckduckgo".
    public var searchEngine: String
    /// Those the file lists, in its order, or the ones that come with Ferrolight
    /// while it lists none.
    public var quicklinks: [Quicklink] = []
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
            return [.hotkey, .clipboardHotkey, .theme, .startAtLogin, .clipboardHistory]
        }
        var changes: [Change] = []
        if hotkey != before.hotkey { changes.append(.hotkey) }
        if clipboardHotkey != before.clipboardHotkey { changes.append(.clipboardHotkey) }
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
                address: Self.string(link.address, link.address_len))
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
            searchEngine: text(SettingKey.searchEngine),
            quicklinks: quicklinks,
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

    /// Changes the Quicklink at `index` of the settings to `link`, or adds it when
    /// `index` is how many there are, and saves the list; when it is refused, the
    /// settings' `refusal` says why. Writes one small file.
    @discardableResult
    public func setQuicklink(at index: Int, to link: Quicklink) -> SettingChange {
        var (name, keyword, address) = (link.name, link.keyword, link.address)
        let code = name.withUTF8 { name in
            keyword.withUTF8 { keyword in
                address.withUTF8 { address in
                    var given = FerrolightQuicklink(
                        name: name.baseAddress, name_len: name.count,
                        keyword: keyword.baseAddress, keyword_len: keyword.count,
                        address: address.baseAddress, address_len: address.count)
                    return ferrolight_core_set_quicklink(handle, index, &given)
                }
            }
        }
        return SettingChange(code: code)
    }

    /// Removes the Quicklink at `index` of the settings and saves the list.
    @discardableResult
    public func removeQuicklink(at index: Int) -> SettingChange {
        SettingChange(code: ferrolight_core_remove_quicklink(handle, index))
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
    private static func withTexts<Result>(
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
