import AppKit
import Carbon.HIToolbox
import Combine

/// First-run setup: a welcome, then one question to a page, with Back and Continue. Every
/// answer is saved through the core as the settings window saves it, and the
/// core records when setup is finished and says whether it is due (ADR 0004).
/// Which pages there are and their order is this model's; what macOS decides
/// (whether the hotkey could be registered, whether Spotlight still holds
/// ⌘Space, whether a folder may be read) is sensed through `Senses`.
@MainActor
public final class SetupModel: ObservableObject {
    /// A page of setup, in the order they are shown.
    public enum Page: Equatable, Sendable, CaseIterable {
        /// What Ferrolight is, in a sentence.
        case welcome
        /// The keys that open Ferrolight.
        case hotkey
        /// Turning off Spotlight's ⌘Space, only when ⌘Space was chosen.
        case spotlight
        /// Reading file names, and the folders macOS asks about.
        case files
        /// Whether to keep a clipboard history, for how long, and the keys that
        /// show it, if any.
        case clipboard
        /// Whether Ferrolight starts at login.
        case startAtLogin
        /// How to try it; setup is finished on reaching it.
        case done
    }

    /// The hotkeys offered.
    public enum HotKeyChoice: Equatable, Sendable {
        case optionSpace
        case commandSpace
        /// Keys the person recorded.
        case other

        /// How the settings file writes the choice; nil for recorded keys.
        var settingText: String? {
            switch self {
            case .optionSpace: return "Option+Space"
            case .commandSpace: return "Command+Space"
            case .other: return nil
            }
        }
    }

    /// A folder macOS asks the person about before an app may read it.
    public struct ProtectedFolder: Equatable, Sendable, Identifiable {
        /// Its name, such as "Desktop".
        public let name: String
        public let path: String
        public var id: String { path }

        public init(name: String, path: String) {
            self.name = name
            self.path = path
        }

        /// Desktop, Documents and Downloads in `home` that lie in, or hold, a
        /// folder in `indexed` (each as the settings write it, from `~`) and
        /// exist on this Mac.
        public static func asked(home: String, indexed: [String]) -> [ProtectedFolder] {
            let home = home.count > 1 && home.hasSuffix("/") ? String(home.dropLast()) : home
            let roots = indexed.map { folder -> String in
                if folder == "~" { return home }
                if folder.hasPrefix("~/") { return home + "/" + folder.dropFirst(2) }
                return folder
            }
            return ["Desktop", "Documents", "Downloads"].compactMap { name in
                let path = home + "/" + name
                let indexed = roots.contains {
                    $0 == path || path.hasPrefix($0 + "/") || $0.hasPrefix(path + "/")
                }
                var isFolder: ObjCBool = false
                guard indexed,
                    FileManager.default.fileExists(atPath: path, isDirectory: &isFolder),
                    isFolder.boolValue
                else { return nil }
                return ProtectedFolder(name: name, path: path)
            }
        }
    }

    /// Whether Ferrolight may read a protected folder, as far as it knows.
    public enum FolderAccess: Equatable, Sendable {
        /// Not asked yet: Allow Access has not been clicked.
        case notAsked
        /// macOS is asking the person.
        case asking
        case allowed
        case denied
    }

    /// What setup senses and does through macOS.
    public struct Senses {
        /// Whether Spotlight's "Show Spotlight search" shortcut is on and is ⌘Space.
        public var spotlightHoldsCommandSpace: @MainActor () -> Bool
        /// Starts indexing the folders the settings name, so that macOS asks
        /// about the protected ones now.
        public var startIndexing: @MainActor () -> Void
        /// Finds out whether the folder at `path` may be read, which can wait
        /// for the person to answer macOS, then calls back on the main actor.
        public var checkAccess:
            @MainActor (_ path: String, _ done: @escaping @MainActor (Bool) -> Void) -> Void
        /// Opens System Settings at Keyboard, where Spotlight's shortcut is.
        public var openKeyboardSettings: @MainActor () -> Void
        /// Opens System Settings at Privacy & Security, Files and Folders.
        public var openPrivacySettings: @MainActor () -> Void
        /// Records through the core that setup was finished; false if it could not.
        public var finish: @MainActor () -> Bool

        public init(
            spotlightHoldsCommandSpace: @escaping @MainActor () -> Bool,
            startIndexing: @escaping @MainActor () -> Void,
            checkAccess: @escaping @MainActor (
                _ path: String, _ done: @escaping @MainActor (Bool) -> Void
            ) -> Void,
            openKeyboardSettings: @escaping @MainActor () -> Void,
            openPrivacySettings: @escaping @MainActor () -> Void,
            finish: @escaping @MainActor () -> Bool
        ) {
            self.spotlightHoldsCommandSpace = spotlightHoldsCommandSpace
            self.startIndexing = startIndexing
            self.checkAccess = checkAccess
            self.openKeyboardSettings = openKeyboardSettings
            self.openPrivacySettings = openPrivacySettings
            self.finish = finish
        }

        /// Senses nothing and does nothing: Spotlight is off, no folder answers.
        public static var inert: Senses {
            Senses(
                spotlightHoldsCommandSpace: { false }, startIndexing: {}, checkAccess: { _, _ in },
                openKeyboardSettings: {}, openPrivacySettings: {}, finish: { false })
        }
    }

    /// The settings, read from and changed through the core, with the hotkey's
    /// recording as the settings window has it.
    public let settings: SettingsModel
    /// The protected folders the indexed folders reach, in the order shown.
    public let folders: [ProtectedFolder]

    @Published public private(set) var page: Page = .welcome
    /// What became of registering the hotkey last; nil until it is known.
    @Published public private(set) var hotKeyStatus: HotKeyStatus?
    /// What became of registering the clipboard history's hotkey last; nil
    /// until it is known, and while there is none.
    @Published public private(set) var clipboardHotKeyStatus: HotKeyStatus?
    @Published public private(set) var spotlightHoldsCommandSpace = true
    @Published private var accesses: [String: FolderAccess] = [:]
    /// Whether the core has recorded that setup was finished.
    @Published public private(set) var isFinished = false

    private let senses: Senses
    private var indexingStarted = false
    private var settingsChanged: AnyCancellable?

    public init(settings: SettingsModel, folders: [ProtectedFolder], senses: Senses) {
        self.settings = settings
        self.folders = folders
        self.senses = senses
        // The pages and their buttons depend on the settings, so a change to
        // them is a change to this model.
        settingsChanged = settings.objectWillChange.sink { [weak self] _ in
            MainActor.assumeIsolated { self?.objectWillChange.send() }
        }
    }

    // MARK: Pages

    /// The pages, in order: Spotlight's only while ⌘Space is the hotkey.
    public var pages: [Page] {
        Page.allCases.filter { $0 != .spotlight || hotKeyChoice == .commandSpace }
    }

    /// The page's place among the pages, counting from 0.
    public var pageIndex: Int { pages.firstIndex(of: page) ?? 0 }

    public var canGoBack: Bool { pageIndex > 0 }

    /// Whether Continue may be clicked: not while a hotkey is being recorded,
    /// nor while the one that opens Ferrolight could not be registered, not
    /// before Allow Access, and not before the clipboard question is answered.
    public var canContinue: Bool {
        switch page {
        case .hotkey:
            return !settings.isRecordingHotKey && (hotKeyStatus == nil || hotKeyStatus == .registered)
        case .files:
            return folders.isEmpty || indexingStarted
        case .clipboard:
            return !settings.isRecordingHotKey && settings.settings.keepsClipboardHistory != nil
        case .welcome, .spotlight, .startAtLogin, .done:
            return true
        }
    }

    public func goForward() {
        guard canContinue, pageIndex + 1 < pages.count else { return }
        show(pages[pageIndex + 1])
    }

    public func goBack() {
        guard canGoBack else { return }
        show(pages[pageIndex - 1])
    }

    /// Goes straight to `page`, if it is one of the pages, as when setup is
    /// shown for one question again or drawn for a screenshot.
    public func open(_ page: Page) {
        guard pages.contains(page) else { return }
        show(page)
    }

    private func show(_ next: Page) {
        // Only the page a hotkey is on says that the next keys become it.
        settings.cancelRecordingHotKey()
        page = next
        switch next {
        case .spotlight:
            checkSpotlight()
        case .files where indexingStarted:
            recheckAccess()
        case .done:
            if !isFinished { isFinished = senses.finish() }
        default:
            break
        }
    }

    // MARK: Hotkey

    /// Which of the offered hotkeys the settings hold.
    public var hotKeyChoice: HotKeyChoice {
        let chosen = HotKeyCombination(settings.settings.hotkey)
        for choice in [HotKeyChoice.optionSpace, .commandSpace] {
            if let text = choice.settingText, chosen == HotKeyCombination(text) { return choice }
        }
        return .other
    }

    /// The hotkey as menus write it, such as "⌥Space".
    public var hotKeySymbols: String {
        HotKeyCombination(settings.settings.hotkey)?.symbols ?? settings.settings.hotkey
    }

    /// Makes Option-Space or Command-Space the hotkey; the app registers it
    /// and says how that went through `hotKeyApplied`.
    public func chooseHotKey(_ choice: HotKeyChoice) {
        guard let text = choice.settingText else { return startRecordingHotKey() }
        settings.cancelRecordingHotKey()
        hotKeyStatus = nil
        settings.setHotKey(text)
    }

    /// Starts taking the next keys pressed as the hotkey.
    public func startRecordingHotKey() {
        hotKeyStatus = nil
        settings.startRecordingHotKey()
    }

    /// What became of registering the hotkey, from the app.
    public func hotKeyApplied(_ status: HotKeyStatus) {
        hotKeyStatus = status
    }

    /// Why the hotkey cannot be used, in a sentence; nil while it can.
    public var hotKeyProblem: String? { Self.problem(hotKeyStatus, settings.settings.hotkey) }

    /// Why the keys of the hotkey `text`, registered with `status`, cannot be used.
    private static func problem(_ status: HotKeyStatus?, _ text: String) -> String? {
        let symbols = HotKeyCombination(text)?.symbols ?? text
        switch status {
        case .takenByAnotherApp?:
            return "Another app already uses \(symbols). Choose other keys."
        case .failed(let code)?:
            return "\(symbols) could not be set up (error \(code)). Choose other keys."
        case .registered?, nil:
            return nil
        }
    }

    // MARK: Spotlight

    /// Looks again at whether Spotlight still holds ⌘Space.
    public func checkSpotlight() {
        let holds = senses.spotlightHoldsCommandSpace()
        if holds != spotlightHoldsCommandSpace { spotlightHoldsCommandSpace = holds }
    }

    public func openKeyboardSettings() {
        senses.openKeyboardSettings()
    }

    // MARK: Files

    /// Whether Ferrolight may read `folder`, as far as it knows.
    public func access(_ folder: ProtectedFolder) -> FolderAccess {
        accesses[folder.path] ?? .notAsked
    }

    /// Whether Allow Access has been clicked.
    public var accessAsked: Bool { indexingStarted }

    /// Starts indexing, once, so macOS asks about each protected folder now,
    /// and finds out what the person answers.
    public func allowAccess() {
        if !indexingStarted {
            indexingStarted = true
            senses.startIndexing()
        }
        recheckAccess()
    }

    /// Finds out again whether each folder not yet allowed may be read, as
    /// after the person changed it in System Settings.
    public func recheckAccess() {
        guard indexingStarted else { return }
        for folder in folders where access(folder) != .allowed && access(folder) != .asking {
            if accesses[folder.path] == nil { accesses[folder.path] = .asking }
            senses.checkAccess(folder.path) { [weak self] allowed in
                guard let self else { return }
                let access: FolderAccess = allowed ? .allowed : .denied
                if self.accesses[folder.path] != access { self.accesses[folder.path] = access }
            }
        }
    }

    /// Whether a folder was refused, so Privacy & Security is offered.
    public var anyDenied: Bool { folders.contains { access($0) == .denied } }

    public func openPrivacySettings() {
        senses.openPrivacySettings()
    }

    // MARK: Clipboard and login

    public func setKeepsClipboardHistory(_ keeps: Bool) {
        // The hotkey is offered only with a history to show.
        settings.cancelRecordingHotKey()
        settings.setKeepsClipboardHistory(keeps)
    }

    public func setClipboardKeepDays(_ days: Int) {
        settings.setClipboardKeepDays(days)
    }

    /// What became of registering the clipboard history's hotkey, from the
    /// app; nil once there is none.
    public func clipboardHotKeyApplied(_ status: HotKeyStatus?) {
        clipboardHotKeyStatus = status
    }

    /// Why the clipboard history's hotkey cannot be used, in a sentence; nil
    /// while it can, while there is none and while other keys are recorded.
    public var clipboardHotKeyProblem: String? {
        settings.isRecordingHotKey
            ? nil : Self.problem(clipboardHotKeyStatus, settings.settings.clipboardHotkey)
    }

    public func setStartsAtLogin(_ starts: Bool) {
        settings.setStartsAtLogin(starts)
    }

    // MARK: Done

    /// The last page's invitation, with the chosen hotkey.
    public var tryItText: String { "Press \(hotKeySymbols) to try it." }
}

/// Spotlight's "Show Spotlight search" shortcut, which macOS keeps as entry 64
/// of AppleSymbolicHotKeys in the com.apple.symbolichotkeys preferences. No
/// app may change it, so setup only reads it.
public enum SpotlightShortcut {
    /// Entry 64: Show Spotlight search.
    static let entry = "64"
    /// The Command key's flag in a symbolic hotkey's modifiers.
    static let command = 0x10_0000
    /// Every modifier flag a symbolic hotkey can hold: Shift, Control, Option, Command.
    static let modifiers = 0x2_0000 | 0x4_0000 | 0x8_0000 | 0x10_0000

    /// Whether `hotKeys`, the AppleSymbolicHotKeys dictionary, leaves
    /// Spotlight on ⌘Space: true with no entry for it, as macOS starts, and
    /// false once it is turned off or moved to other keys.
    public static func holdsCommandSpace(_ hotKeys: [String: Any]?) -> Bool {
        guard let shortcut = hotKeys?[Self.entry] as? [String: Any] else { return true }
        if let enabled = shortcut["enabled"] as? NSNumber, !enabled.boolValue { return false }
        guard let value = shortcut["value"] as? [String: Any],
            let parameters = (value["parameters"] as? [Any])?.compactMap({
                ($0 as? NSNumber)?.intValue
            }),
            parameters.count >= 3
        else { return true }
        return parameters[1] == kVK_Space && parameters[2] & modifiers == command
    }

    /// The AppleSymbolicHotKeys dictionary as macOS has it now.
    public static func read() -> [String: Any]? {
        let domain = "com.apple.symbolichotkeys" as CFString
        CFPreferencesAppSynchronize(domain)
        return CFPreferencesCopyAppValue("AppleSymbolicHotKeys" as CFString, domain)
            as? [String: Any]
    }

    /// Whether Spotlight holds ⌘Space now.
    public static func holdsCommandSpaceNow() -> Bool {
        holdsCommandSpace(read())
    }
}
