import AppKit
import Carbon.HIToolbox
import Combine

/// What the settings window shows and changes: the settings as the core read
/// them, changed only through the core, which decides what can be used and
/// says why it refused anything (ADR 0004, ADR 0005).
@MainActor
public final class SettingsModel: ObservableObject {
    /// Where the settings are read from and changed: the core, or for
    /// screenshots, settings held in memory.
    public struct Store {
        public var read: () -> AppSettings?
        public var write: (_ key: String, _ value: SettingValue) -> SettingChange
        /// Changes the Quicklink at `address`, or adds one for no address;
        /// removes it for no link.
        public var changeQuicklink: (_ address: String?, _ link: Quicklink?) -> SettingChange
        /// Gives an Item its Keyword and hotkey; takes it off the list with neither.
        public var changeItem: (_ item: ItemKeys) -> SettingChange
        /// Changes the Snippet called `name`, or adds one for no name; removes it
        /// for no snippet.
        public var changeSnippet: (_ name: String?, _ snippet: Snippet?) -> SettingChange
        public var reset: () -> Bool

        public init(
            read: @escaping () -> AppSettings?,
            write: @escaping (_ key: String, _ value: SettingValue) -> SettingChange,
            changeQuicklink: @escaping (_ address: String?, _ link: Quicklink?) -> SettingChange,
            changeItem: @escaping (_ item: ItemKeys) -> SettingChange,
            changeSnippet: @escaping (_ name: String?, _ snippet: Snippet?) -> SettingChange,
            reset: @escaping () -> Bool
        ) {
            self.read = read
            self.write = write
            self.changeQuicklink = changeQuicklink
            self.changeItem = changeItem
            self.changeSnippet = changeSnippet
            self.reset = reset
        }

        /// The settings `core` keeps in its data directory.
        public static func core(_ core: Core) -> Store {
            Store(
                read: { core.settings() },
                write: { key, value in
                    switch value {
                    case .bool(let flag): return core.setSetting(key, to: flag)
                    case .number(let number): return core.setSetting(key, to: number)
                    case .text(let text): return core.setSetting(key, to: text)
                    case .list(let list): return core.setSetting(key, to: list)
                    }
                },
                changeQuicklink: { core.changeQuicklink(at: $0, to: $1) },
                changeItem: { core.changeItem($0) },
                changeSnippet: { core.changeSnippet(named: $0, to: $1) },
                reset: { core.resetSettings() })
        }
    }

    /// Why a change was not made, shown beside the setting it was for.
    public struct Notice: Equatable, Sendable {
        /// The dotted key of the setting.
        public let key: String
        /// The core's reason, in words a person can act on.
        public let text: String
    }

    /// A Quicklink as a person is typing it, before it is saved.
    public struct QuicklinkEdit: Equatable, Sendable {
        /// The address the settings have it at; nil for one being added.
        public let savedAddress: String?
        public var link: Quicklink
    }

    /// A Snippet as a person is typing it, before it is saved.
    public struct SnippetEdit: Equatable, Sendable {
        /// The name the settings have it by; nil for one being added.
        public let savedName: String?
        public var snippet: Snippet
        /// Whether the keyboard starts on its Keyword instead of its name.
        var startsAtKeyword = false
    }

    /// A Snippet that was removed, which Undo puts back.
    public struct RemovedSnippet: Equatable, Sendable {
        public let snippet: Snippet
        /// Where it was in the list.
        let index: Int
    }

    @Published public private(set) var settings: AppSettings
    /// Why the last change was not made; nil once one is.
    @Published public private(set) var notice: Notice?
    /// The dotted key of the hotkey that the next keys pressed in the window
    /// become; nil while none is being recorded.
    @Published public private(set) var recordingHotKey: String?
    /// Whether the next keys pressed in the window become a hotkey.
    public var isRecordingHotKey: Bool { recordingHotKey != nil }

    /// The Quicklink being added or changed; nil while none is.
    @Published public var quicklinkEdit: QuicklinkEdit?
    /// The Item being given a Keyword or a hotkey, as it is typed; nil while none is.
    @Published public var itemEdit: ItemKeys?
    /// The Snippet being added or changed; nil while none is.
    @Published public var snippetEdit: SnippetEdit?
    /// The Snippet removed last, offered back in its place until the list changes
    /// again or the window closes.
    @Published public private(set) var removedSnippet: RemovedSnippet?
    /// What registering each hotkey of an Item, a Quicklink or a Snippet answered, by its keys
    /// as the file writes them; the app says.
    @Published public var hotKeyStatuses: [String: HotKeyStatus] = [:]

    /// Runs after each change is saved, for the app to apply it.
    public var onChange: () -> Void = {}
    /// Runs as recording a hotkey starts and stops, so the app can stop the
    /// hotkeys in use from taking the keys pressed meanwhile.
    public var onRecordingHotKey: (Bool) -> Void = { _ in }

    private let store: Store
    /// The home folder, written as `~` in the folders added.
    private let home: String

    /// A model over `store`'s settings, `settings` until they are read again.
    public init(settings: AppSettings, store: Store, home: String) {
        self.settings = settings
        self.store = store
        self.home = home
    }

    /// A model over the settings `core` keeps; nil without a data directory.
    public convenience init?(core: Core, home: String) {
        let store = Store.core(core)
        guard let settings = store.read() else { return nil }
        self.init(settings: settings, store: store, home: home)
    }

    /// The choices of how many days clipboard entries are kept, with the one
    /// the file holds if it is another.
    var keepDaysChoices: [Int] {
        Array(Set([1, 7, 30, 90, 365, settings.clipboardKeepDays])).sorted()
    }

    /// Reads the settings again, as after the file was edited elsewhere. The
    /// Quicklink or Snippet being changed is left if it is no longer there.
    public func refresh() {
        if let read = store.read() {
            if read.snippets != settings.snippets { removedSnippet = nil }
            settings = read
        }
        if let address = quicklinkEdit?.savedAddress, quicklink(at: address) == nil {
            quicklinkEdit = nil
        }
        if let name = snippetEdit?.savedName, snippet(named: name) == nil { snippetEdit = nil }
    }

    /// Makes the keys `text` names, as the settings file writes them, such as
    /// "Command+Space", the hotkey.
    public func setHotKey(_ text: String) {
        set(SettingKey.hotkey, .text(text))
    }

    /// Makes the keys `text` names the ones that show the clipboard history;
    /// none when it is empty.
    public func setClipboardHotKey(_ text: String) {
        set(SettingKey.clipboardHotkey, .text(text))
    }

    /// Makes the keys `text` names the ones that show the open windows; none when
    /// it is empty.
    public func setWindowsHotKey(_ text: String) {
        set(SettingKey.windowsHotkey, .text(text))
    }

    public func setShowsWindowsInSearch(_ shows: Bool) {
        set(SettingKey.showWindowsInSearch, .bool(shows))
    }

    public func setTheme(_ theme: Theme) {
        set(SettingKey.theme, .text(theme.rawValue))
    }

    public func setStartsAtLogin(_ starts: Bool) {
        set(SettingKey.startAtLogin, .bool(starts))
    }

    public func setKeepsClipboardHistory(_ keeps: Bool) {
        set(SettingKey.keepClipboardHistory, .bool(keeps))
    }

    public func setClipboardKeepDays(_ days: Int) {
        set(SettingKey.clipboardKeepDays, .number(days))
    }

    /// Chooses the search engine by its key, such as "duckduckgo".
    public func setSearchEngine(_ engine: String) {
        set(SettingKey.searchEngine, .text(engine))
    }

    public func setDownloadsExchangeRates(_ downloads: Bool) {
        set(SettingKey.downloadExchangeRates, .bool(downloads))
    }

    public func setIndexesBuiltInDrives(_ indexes: Bool) {
        set(SettingKey.builtInDrives, .bool(indexes))
    }

    /// Adds the folder at `path` to the list setting `key`, written from `~`
    /// when it is in the home folder, so the file works on another Mac.
    public func addFolder(_ path: String, to key: String) {
        set(key, .list(folders(key) + [Self.folderText(path, home: home)]))
    }

    /// Removes the folder at `index` from the list setting `key`.
    public func removeFolder(at index: Int, from key: String) {
        var list = folders(key)
        guard list.indices.contains(index) else { return }
        list.remove(at: index)
        set(key, .list(list))
    }

    /// Starts adding a Quicklink, which `saveQuicklink` saves.
    public func addQuicklink() {
        notice = nil
        quicklinkEdit = QuicklinkEdit(
            savedAddress: nil, link: Quicklink(name: "", keyword: "", address: ""))
    }

    /// Starts changing the Quicklink at `address`, which `saveQuicklink` saves;
    /// nothing while there is none, or the file cannot be changed.
    public func editQuicklink(at address: String) {
        guard !settings.isDamaged, let link = quicklink(at: address) else { return }
        notice = nil
        quicklinkEdit = QuicklinkEdit(savedAddress: address, link: link)
    }

    /// Saves the Quicklink being added or changed; one the core refuses is
    /// explained and stays as it was typed.
    public func saveQuicklink() {
        cancelRecordingHotKey()
        guard let edit = quicklinkEdit,
            isSaved(store.changeQuicklink(edit.savedAddress, edit.link), for: SettingKey.quicklinks)
        else { return }
        quicklinkEdit = nil
        onChange()
    }

    /// Stops adding or changing a Quicklink, keeping the list as it is.
    public func cancelQuicklink() {
        guard quicklinkEdit != nil else { return }
        cancelRecordingHotKey()
        notice = nil
        quicklinkEdit = nil
    }

    /// Removes the Quicklink at `address`.
    public func removeQuicklink(at address: String) {
        if isSaved(store.changeQuicklink(address, nil), for: SettingKey.quicklinks) { onChange() }
    }

    /// Starts giving `item` a Keyword or a hotkey, from those it has in the
    /// settings if any, which `saveItem` saves; nothing while the file cannot be
    /// changed.
    public func editItem(_ item: ItemKeys) {
        guard !settings.isDamaged else { return }
        cancelRecordingHotKey()
        notice = nil
        itemEdit = settings.items.first { $0.isSame(as: item) } ?? item
    }

    /// Saves the Item being changed; what the core refuses is explained and
    /// stays as it was typed.
    public func saveItem() {
        cancelRecordingHotKey()
        guard let edit = itemEdit, isSaved(store.changeItem(edit), for: SettingKey.items)
        else { return }
        itemEdit = nil
        onChange()
    }

    /// Stops changing an Item, keeping what it has.
    public func cancelItem() {
        guard itemEdit != nil else { return }
        cancelRecordingHotKey()
        notice = nil
        itemEdit = nil
    }

    /// Takes the Keyword and the hotkey from `item`.
    public func removeItem(_ item: ItemKeys) {
        var item = item
        item.keyword = ""
        item.hotkey = ""
        if isSaved(store.changeItem(item), for: SettingKey.items) { onChange() }
    }

    /// Starts adding a Snippet, of a copied `text` if given, which `saveSnippet`
    /// saves; nothing while the file cannot be changed.
    public func addSnippet(text: String = "") {
        guard !settings.isDamaged, !keepsSnippet() else { return }
        cancelRecordingHotKey()
        notice = nil
        snippetEdit = SnippetEdit(savedName: nil, snippet: Snippet(name: "", text: text))
    }

    /// Starts changing the Snippet called `name`, which `saveSnippet` saves;
    /// nothing while there is none, or the file cannot be changed.
    public func editSnippet(named name: String, startingAtKeyword: Bool = false) {
        guard !settings.isDamaged, let snippet = snippet(named: name), !keepsSnippet()
        else { return }
        cancelRecordingHotKey()
        notice = nil
        snippetEdit = SnippetEdit(
            savedName: name, snippet: snippet, startsAtKeyword: startingAtKeyword)
    }

    /// Whether a Snippet is on the form already, which then says to save or cancel it
    /// first: another asked for from the panel would lose its text, which can be long.
    private func keepsSnippet() -> Bool {
        guard snippetEdit != nil else { return false }
        notice = Notice(key: SettingKey.snippets, text: "Save or cancel this one first.")
        return true
    }

    /// Saves the Snippet being added or changed; one the core refuses is
    /// explained and stays as it was typed.
    public func saveSnippet() {
        cancelRecordingHotKey()
        guard let edit = snippetEdit,
            isSaved(store.changeSnippet(edit.savedName, edit.snippet), for: SettingKey.snippets)
        else { return }
        snippetEdit = nil
        onChange()
    }

    /// Stops adding or changing a Snippet, keeping the list as it is.
    public func cancelSnippet() {
        guard snippetEdit != nil else { return }
        cancelRecordingHotKey()
        notice = nil
        snippetEdit = nil
    }

    /// Removes the Snippet called `name`, which `undoRemovingSnippet` puts back.
    public func removeSnippet(named name: String) {
        guard let index = settings.snippets.firstIndex(where: { $0.name == name }) else { return }
        let removed = RemovedSnippet(snippet: settings.snippets[index], index: index)
        guard isSaved(store.changeSnippet(name, nil), for: SettingKey.snippets) else { return }
        removedSnippet = removed
        onChange()
    }

    /// Puts back the Snippet removed last.
    public func undoRemovingSnippet() {
        guard let removed = removedSnippet,
            isSaved(store.changeSnippet(nil, removed.snippet), for: SettingKey.snippets)
        else { return }
        onChange()
    }

    /// Stops offering the Snippet removed last, as when the window closes.
    public func forgetRemovedSnippet() {
        removedSnippet = nil
    }

    private func snippet(named name: String) -> Snippet? {
        settings.snippets.first { $0.name == name }
    }

    /// Why the keys `hotkey` of an Item, a Quicklink or a Snippet do not work; nil while they
    /// do, and before they are registered.
    func hotKeyProblem(_ hotkey: String) -> String? {
        guard let combination = HotKeyCombination(hotkey) else { return nil }
        return hotKeyStatuses[hotkey]?.problem(with: combination)
    }

    /// The hotkey of the setting `key`, or of the form it is on while it is typed.
    func hotKey(_ key: String) -> String {
        switch key {
        case SettingKey.clipboardHotkey: return settings.clipboardHotkey
        case SettingKey.windowsHotkey: return settings.windowsHotkey
        case SettingKey.quicklinks: return quicklinkEdit?.link.hotkey ?? ""
        case SettingKey.items: return itemEdit?.hotkey ?? ""
        case SettingKey.snippets: return snippetEdit?.snippet.hotkey ?? ""
        default: return settings.hotkey
        }
    }

    /// Removes the hotkey of the setting `key`, or of the form it is on.
    func removeHotKey(_ key: String) {
        if key == SettingKey.clipboardHotkey { setClipboardHotKey("") }
        if key == SettingKey.windowsHotkey { setWindowsHotKey("") }
        _ = setFormHotKey(key, "")
    }

    /// Gives the form of the list `key` the hotkey `text`; false if `key` is a
    /// setting of its own.
    private func setFormHotKey(_ key: String, _ text: String) -> Bool {
        switch key {
        case SettingKey.quicklinks: quicklinkEdit?.link.hotkey = text
        case SettingKey.items: itemEdit?.hotkey = text
        case SettingKey.snippets: snippetEdit?.snippet.hotkey = text
        default: return false
        }
        return true
    }

    private func quicklink(at address: String) -> Quicklink? {
        settings.quicklinks.first { $0.address == address }
    }

    /// Starts taking the next keys pressed as the hotkey whose setting is `key`.
    public func startRecordingHotKey(_ key: String = SettingKey.hotkey) {
        guard recordingHotKey != key else { return }
        notice = nil
        let started = !isRecordingHotKey
        recordingHotKey = key
        if started { onRecordingHotKey(true) }
    }

    /// Stops recording, keeping the hotkeys as they are.
    public func cancelRecordingHotKey() {
        guard isRecordingHotKey else { return }
        recordingHotKey = nil
        onRecordingHotKey(false)
    }

    /// Takes the key `keyCode` pressed with `modifiers` held as the hotkey
    /// being recorded: Escape alone stops recording, and keys the core
    /// refuses are explained while recording goes on, except on a form, which
    /// saves them with the rest. False, doing nothing,
    /// while not recording, so the key goes where it would have.
    @discardableResult
    public func recordHotKey(keyCode: UInt16, modifiers: NSEvent.ModifierFlags) -> Bool {
        guard let key = recordingHotKey else { return false }
        let held = modifiers.intersection([.control, .option, .shift, .command])
        if Int(keyCode) == kVK_Escape, held.isEmpty {
            notice = nil
            cancelRecordingHotKey()
            return true
        }
        let text = HotKeyCombination.settingText(keyCode: keyCode, modifiers: modifiers)
        if setFormHotKey(key, text) {
            notice = nil
            cancelRecordingHotKey()
            return true
        }
        guard write(key, .text(text)) else { return true }
        // Recording stops before the change is applied, so the new hotkey is
        // the one registered.
        recordingHotKey = nil
        onRecordingHotKey(false)
        onChange()
        return true
    }

    /// Replaces the settings file with every setting's default, keeping the
    /// old one beside it as settings.toml.old.
    public func reset() {
        guard store.reset() else {
            notice = Notice(key: "", text: "The settings file could not be written.")
            return
        }
        notice = nil
        forgetRemovedSnippet()
        refresh()
        onChange()
    }

    /// `path` as the settings file writes a folder: `~` for the home folder
    /// and `~/` followed by the rest for a folder in it, otherwise in full.
    public static func folderText(_ path: String, home: String) -> String {
        let home = home.count > 1 && home.hasSuffix("/") ? String(home.dropLast()) : home
        if path == home { return "~" }
        if path.hasPrefix(home + "/") { return "~/" + path.dropFirst(home.count + 1) }
        return path
    }

    private func folders(_ key: String) -> [String] {
        key == SettingKey.excludedFolders ? settings.excludedFolders : settings.indexedFolders
    }

    private func set(_ key: String, _ value: SettingValue) {
        if write(key, value) { onChange() }
    }

    /// Asks the store to change `key`; true if it was saved.
    private func write(_ key: String, _ value: SettingValue) -> Bool {
        isSaved(store.write(key, value), for: key)
    }

    /// Reads the settings back after the `change` asked for `key`; true if it
    /// was saved, and otherwise the core's reason is the notice.
    private func isSaved(_ change: SettingChange, for key: String) -> Bool {
        refresh()
        guard change == .saved else {
            notice = Notice(
                key: key,
                text: settings.refusal ?? "The setting could not be changed (\(change)).")
            return false
        }
        notice = nil
        return true
    }
}

/// A value for a setting, of the kind it takes.
public enum SettingValue: Equatable, Sendable {
    case bool(Bool)
    case number(Int)
    case text(String)
    case list([String])
}
