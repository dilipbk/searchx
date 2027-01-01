import AppKit

/// Everything the running app is made of, wired together: the core, the app
/// catalogue feeding it, the home folder's file index, the exchange rates, the
/// clipboard history, the search model and panel, the hotkey and the menu-bar
/// item, all following the settings file. `--self-check` builds the same
/// objects without entering the run loop, indexing the home folder, touching
/// the data directory, the keychain or the pasteboard, or downloading anything.
@MainActor
public final class AppController: NSObject, NSMenuDelegate {
    public let core: Core
    public let catalogue: AppCatalogue
    /// Lists the pages of System Settings, given to the core as settings pages.
    public let settings: SettingsCatalogue
    public let model: SearchModel
    public let panel: SearchPanel
    /// The line that says something was copied, once the panel is hidden.
    private let copiedLine = CopiedLine()
    public let exchangeRates: ExchangeRateRefresher
    /// "Check for Updates…": asks GitHub only when chosen (ADR 0006).
    public let updates: UpdateCheckWindow
    /// The clipboard history kept in the data directory, with its key in the
    /// login keychain.
    public let clipboardHistory: ClipboardHistory
    public let paster: ClipboardPaster
    /// The open windows of the other apps, read for the core (ADR 0022).
    public let windows: OpenWindows
    public private(set) var hotKeyStatus: HotKeyStatus?
    /// The keys the hotkey is registered for, or was last tried with.
    public private(set) var hotKeyCombination = HotKeyCombination.optionSpace
    /// The settings the app last applied; nil until it starts.
    public private(set) var appliedSettings: AppSettings?

    /// The folder whose files and folders are indexed: the home folder.
    public static var homeFolder: String { NSHomeDirectory() }

    /// Where the file index, the exchange rates and the calculation history are
    /// saved: `~/Library/Application Support/io.github.dilipbk.ferrolight`.
    public static var dataDirectory: URL {
        FileManager.default.homeDirectoryForCurrentUser
            .appendingPathComponent("Library/Application Support", isDirectory: true)
            .appendingPathComponent("io.github.dilipbk.ferrolight", isDirectory: true)
    }

    /// How often the open panel and menu look at the file index for changes.
    static let followEvery: TimeInterval = 1

    /// The choices of how many days clipboard entries are kept, in the menu;
    /// the settings file takes any number from 1 to 365.
    public static let clipboardRetentionChoices = [1, 7, 30, 90]

    /// Whether the person keeps a clipboard history: nil until they have
    /// answered the question asked at first launch, so it is never on without
    /// their saying so.
    private var keepsClipboardHistory: Bool? { appliedSettings?.keepsClipboardHistory }

    /// How many days unpinned clipboard entries are kept after they were last copied.
    private var clipboardKeepDays: Int { appliedSettings?.clipboardKeepDays ?? 30 }

    /// "1 day" or "7 days".
    static func days(_ count: Int) -> String {
        count == 1 ? "1 day" : "\(count) days"
    }

    private var hotKey: HotKey?
    /// The hotkey that shows the clipboard history, while the settings name one.
    /// The hotkeys that show one list at once, by which, with what came of
    /// registering each.
    private var listHotKeys: [ListHotKey: (hotKey: HotKey, status: HotKeyStatus)] = [:]
    /// The hotkeys of the Quicklinks, the other Items and the Snippets (ADR 0020), and what
    /// registering each answered, by its keys as the settings write them.
    private var itemHotKeys: [HotKey] = []
    private var itemHotKeyStatuses: [String: HotKeyStatus] = [:]
    /// Tells the core the region again whenever the person changes it.
    private var regionObserver: NSObjectProtocol?
    private var statusItem: NSStatusItem?
    private var hotKeyMenuItem: NSMenuItem?
    /// The menu's line about the clipboard history's hotkey, hidden while there is none.
    private var listHotKeyMenuItems: [ListHotKey: NSMenuItem] = [:]
    private var indexMenuItem: NSMenuItem?
    private var exchangeRatesMenuItem: NSMenuItem?
    /// Reads the settings again whenever the file changes on disk.
    private var settingsWatcher: SettingsFileWatcher?
    /// The settings window, made the first time it is asked for.
    private var settingsWindow: SettingsWindow?
    /// First-run setup's window, while setup is being gone through.
    private var setupWindow: SetupWindow?
    /// The menu item that opens setup again while it is due.
    private var setupMenuItem: NSMenuItem?
    /// Whether indexing the folders the settings name was started.
    private var indexStarted = false
    private var pauseQueryHistoryMenuItem: NSMenuItem?
    private var watcher: FolderWatcher?
    private let scanQueue = DispatchQueue(label: "io.github.dilipbk.ferrolight.app-scan")
    private let indexQueue = DispatchQueue(
        label: "io.github.dilipbk.ferrolight.file-index", qos: .utility)
    /// What became of starting the home folder's index; nil until it is known.
    private var indexing: IndexingStart?
    /// The index status the Results on screen were last searched with.
    private var shownStatus: IndexStatus?
    /// Runs while the panel or the menu is open, to follow the file index.
    private var followTimer: Timer?
    private var menuIsOpen = false
    /// Set when FERROLIGHT_TIMING=1: when the last hotkey press arrived.
    private var hotKeyPressedAt: DispatchTime?
    private let reportsTiming = ProcessInfo.processInfo.environment["FERROLIGHT_TIMING"] == "1"

    /// Opens the clipboard history and records into it, in order, off the
    /// main thread: opening can wait for the keychain, and recording a large
    /// image takes a moment.
    private let clipboardQueue = DispatchQueue(
        label: "io.github.dilipbk.ferrolight.clipboard", qos: .userInitiated)
    /// Watches the pasteboard while the clipboard history is open and not paused.
    private var clipboardWatcher: ClipboardWatcher?
    /// Whether the clipboard history is open.
    private var clipboardIsOpen = false
    /// Why the clipboard history cannot be used, for the menu; nil while it can.
    private var clipboardProblem: String?
    /// Set when an entry was copied but not pasted, for want of the
    /// Accessibility permission.
    private var needsAccessibility = false
    private var clipboardMenuItem: NSMenuItem?
    private var pauseClipboardMenuItem: NSMenuItem?
    private var keepForMenuItems: [NSMenuItem] = []
    private var clipboardProblemMenuItem: NSMenuItem?
    private var accessibilityMenuItem: NSMenuItem?

    /// Builds every object, hidden; nil only if the core could not be created.
    /// The clipboard history's key is kept in `keys`, read only once the app
    /// starts.
    public init?(
        catalogue: AppCatalogue = AppCatalogue(), settings: SettingsCatalogue = SettingsCatalogue(),
        icons: IconProvider? = nil, keys: ClipboardKeyStore = KeychainKeyStore()
    ) {
        guard let core = Core() else { return nil }
        self.core = core
        self.catalogue = catalogue
        self.settings = settings
        let paster = ClipboardPaster(core: core)
        self.paster = paster
        // What fails is told to the model, made after what it is given to do.
        let told = ToldModel()
        let failed: @MainActor @Sendable (ActionFailure) -> Void = { told.model?.fail($0) }
        let windows = OpenWindows(core: core)
        self.windows = windows
        let model = SearchModel(
            core: core, open: { AppController.open($0, failed: failed) },
            copy: { AppController.copyToPasteboard($0, failed: failed) },
            paste: { paster.paste($0) },
            pasteText: { paster.paste(text: $0) },
            clipboardText: { NSPasteboard.general.string(forType: .string) },
            run: { command in
                CommandRunner.run(command) { told.model?.fail($0, at: command.rawValue) }
            },
            reveal: { AppController.reveal($0, failed: failed) },
            appsToOpen: AppController.appsToOpen,
            openWith: { AppController.open($0, with: $1, failed: failed) },
            hideIfInFront: { AppController.hideIfInFront($0) },
            windows: windows.actions)
        told.model = model
        paster.onFailed = failed
        self.model = model
        // The Commands this Mac can perform, found and ranked by the core.
        core.replaceItems(kind: .command, items: SystemCommand.items)
        // The core never says the rates are due while the settings turn the
        // download off; asked here too, as it is the only network request.
        exchangeRates = ExchangeRateRefresher(
            core: core, isAllowed: { core.settings()?.downloadsExchangeRates ?? false })
        updates = UpdateCheckWindow()
        clipboardHistory = ClipboardHistory(
            core: core, directory: Self.dataDirectory, keys: keys)
        panel = SearchPanel(
            model: model, icons: icons ?? IconProvider.workspace(clipboardEntries: core),
            home: Self.homeFolder)
        super.init()
        let panel = self.panel
        model.onDismiss = { [weak panel] in panel?.hide() }
        model.onFailure = { [weak self] in self?.showFailure() }
        model.onCopied = { [weak self] in self?.say(CopiedLine.words(for: $0)) }
        model.onEditQuicklink = { [weak self] in self?.editQuicklink(at: $0) }
        model.onSetKeys = { [weak self] in self?.setKeys(of: $0) }
        model.onEditSnippet = { [weak self] in self?.editSnippet($0, startingAtKeyword: $1) }
        model.onSaveAsSnippet = { [weak self] in self?.saveAsSnippet($0) }
        model.onShow = { [weak panel] in panel?.show(selectingQuery: false) }
        model.onDeleted = { [weak self] in self?.announce("Deleted. Command-Z to undo") }
        panel.onWillShow = { [weak self] in
            self?.copiedLine.hide()
            self?.model.panelShowing()
            self?.windows.read { self?.model.windowsRead() }
        }
        panel.onShow = { [weak self] in self?.panelShown() }
        panel.onHide = { [weak self] in
            self?.model.panelHidden()
            self?.followIndexWhileOnScreen()
        }
        paster.onCopiedWithoutPasting = { [weak self] in self?.copiedWithoutPasting() }
        paster.onPasted = { [weak self] in self?.pasted() }
    }

    /// The search model, for what is made before it.
    @MainActor
    private final class ToldModel {
        weak var model: SearchModel?
    }

    /// Something failed: shows the panel again if it was hidden already, as
    /// before a Command is performed, and reads the row that failed out.
    private func showFailure() {
        guard let failure = model.failure else { return }
        if !panel.isVisible { panel.show() }
        announce("\(failure.what). \(failure.why)")
    }

    /// Says `words`, and `instruction` under them if there is something to do,
    /// where the panel is or was, and reads them out.
    private func say(_ words: String, instruction: String? = nil) {
        copiedLine.show(words, instruction: instruction, in: panel.frame)
        announce([words, instruction].compactMap { $0 }.joined(separator: ". "))
    }

    /// Has VoiceOver read `text` out.
    private func announce(_ text: String) {
        NSAccessibility.post(
            element: panel, notification: .announcementRequested,
            userInfo: [
                .announcement: text,
                .priority: NSAccessibilityPriorityLevel.high.rawValue,
            ])
    }

    /// Lists the installed apps and gives them to the core; returns how many.
    @discardableResult
    public func loadApps() -> Int {
        let apps = catalogue.apps()
        core.replaceItems(kind: .app, items: apps.map { Item(name: $0.name, locator: $0.path) })
        model.refresh()
        return apps.count
    }

    /// Lists the pages of System Settings and gives them to the core; returns
    /// how many. Reads a hundred or so small files, so the app calls it off the
    /// main thread (see `start`).
    @discardableResult
    public func loadSettingsPages() -> Int {
        let pages = settings.pages()
        core.replaceItems(kind: .settingsPage, items: pages)
        return pages.count
    }

    /// Registers `combination`, Option+Space unless the settings name other
    /// keys, to toggle the panel, in place of the hotkey registered before.
    @discardableResult
    public func registerHotKey(_ combination: HotKeyCombination = .optionSpace) -> HotKeyStatus {
        hotKey?.unregister()
        let hotKey = HotKey(combination) { [weak self] in
            MainActor.assumeIsolated { self?.hotKeyPressed() }
        }
        let status = hotKey.register()
        self.hotKey = hotKey
        hotKeyCombination = combination
        hotKeyStatus = status
        hotKeyMenuItem?.title = status.menuTitle(for: combination)
        setupWindow?.model.hotKeyApplied(status)
        return status
    }

    /// A hotkey of its own for one list.
    private enum ListHotKey: UInt32, CaseIterable {
        // 1 is the hotkey's.
        case clipboard = 2
        case windows = 3

        var name: String { self == .clipboard ? "Clipboard hotkey" : "Open windows hotkey" }

        /// What to do while the keys could not be registered.
        var instead: String {
            self == .clipboard
                ? "type /clipboard in Ferrolight to see the clipboard history"
                : "type /window in Ferrolight to see your open windows"
        }
    }

    /// Registers `combination` to show `list`, in place of the keys registered for
    /// that before; nil for none.
    @discardableResult
    private func register(
        _ list: ListHotKey, _ combination: HotKeyCombination?
    ) -> HotKeyStatus? {
        listHotKeys[list]?.hotKey.unregister()
        listHotKeys[list] = combination.map {
            let hotKey = HotKey($0, id: list.rawValue) { [weak self] in
                MainActor.assumeIsolated { self?.listHotKeyPressed(list) }
            }
            return (hotKey, hotKey.register())
        }
        updateListHotKeyMenuItems()
        let status = listHotKeys[list]?.status
        if list == .clipboard { setupWindow?.model.clipboardHotKeyApplied(status) }
        return status
    }

    /// Registers the hotkeys `settings` give Items, Quicklinks and Snippets too, in place of
    /// those registered before. One that another app holds stays in the settings,
    /// which say so, and is tried again here, as at the next start.
    private func registerItemHotKeys(_ settings: AppSettings) {
        itemHotKeys.forEach { $0.unregister() }
        itemHotKeys = []
        itemHotKeyStatuses = [:]
        // The first are the hotkey's and the lists'.
        for (index, keys) in settings.itemHotKeys.enumerated() {
            guard let combination = HotKeyCombination(keys) else { continue }
            let hotKey = HotKey(combination, id: UInt32(4 + index)) { [weak self] in
                MainActor.assumeIsolated { self?.itemHotKeyPressed(keys) }
            }
            itemHotKeyStatuses[keys] = hotKey.register()
            itemHotKeys.append(hotKey)
        }
        settingsWindow?.model.hotKeyStatuses = itemHotKeyStatuses
    }

    /// Does what the core says the hotkey `keys` of an Item does.
    private func itemHotKeyPressed(_ keys: String) {
        guard let result = core.pressed(keys) else { return }
        model.press(result)
        // The field has the keyboard, so nothing else reads out what is shown.
        if let asks = SearchView.question(for: result, confirming: model.confirming) {
            announce("\(asks.question). \(asks.hint)")
        } else if !result.isChoosable {
            announce([result.name, result.note].compactMap { $0 }.joined(separator: ". "))
        }
    }

    private func updateListHotKeyMenuItems() {
        for (list, item) in listHotKeyMenuItems {
            item.isHidden = listHotKeys[list] == nil
            guard let (hotKey, status) = listHotKeys[list] else { continue }
            item.title = status.menuTitle(for: hotKey.combination, name: list.name)
        }
    }

    /// Starts the app: apps listed, and settings pages in the background, the
    /// settings, saved exchange rates and calculations loaded, settings the app
    /// kept in UserDefaults before moved into the settings file, the Mac's
    /// region given to the core, menu-bar item shown, the settings applied
    /// (the hotkey registered, the theme, starting at login, and the clipboard
    /// history opened if the person keeps one, or the question asked whether
    /// to keep one if they never answered it) and followed as the file
    /// changes, the app folders watched, the folders the settings name indexed
    /// in the background, and the exchange rates downloaded when due. The
    /// panel stays hidden until it is asked for, and finds apps at once.
    ///
    /// While the core says first-run setup is due, setup's window is shown
    /// instead, and indexing waits for its files page, so that macOS asks for
    /// Desktop, Documents and Downloads only once setup has said why.
    ///
    /// Opened from outside Applications, it first offers to move there; once
    /// moved, nothing more is started, as the moved copy takes over.
    public func start() {
        loadApps()
        loadSettingsPagesInBackground()
        if !core.setDataDirectory(Self.dataDirectory.path) {
            NSLog("Ferrolight could not use %@ for its data", Self.dataDirectory.path)
        }
        SettingsMigration.migrate(from: .standard, to: core)
        if movedToApplications() { return }
        let setupDue = core.setupDue()
        if setupDue { makeSetup() }
        followRegion()
        installStatusItem()
        applySettings()
        followSettingsFile()
        watcher = FolderWatcher(folders: catalogue.folders) { [weak self] in
            MainActor.assumeIsolated { self?.rescanApps() }
        }
        if setupDue {
            setupWindow?.show()
        } else {
            indexHomeFolder()
        }
        exchangeRates.start()
        windows.follow()
    }

    /// Offers to move the app to Applications if it is kept elsewhere and the
    /// core says this version may ask. True once it has moved: the moved copy
    /// is being opened, and this one quits.
    private func movedToApplications() -> Bool {
        guard let move = MoveToApplications.ofThisApp(),
            core.moveOfferDue(version: move.version)
        else { return false }
        NSApp.activate()
        guard move.offerAlert.runModal() == .alertFirstButtonReturn else {
            if !core.declineMoveOffer(version: move.version) {
                NSLog("Ferrolight could not record that it should stay where it is")
            }
            return false
        }
        // macOS keeps the login item for the place the app was in; the moved
        // copy sets up its own as it starts.
        let startedAtLogin = core.settings()?.startsAtLogin == true && LoginItem.turnOffToMove()
        do {
            try move.move()
        } catch {
            if startedAtLogin { LoginItem.apply(wanted: true, atLaunch: true) }
            NSLog("Ferrolight could not move to %@: %@", move.destination.path, "\(error)")
            MoveToApplications.failureAlert(error).runModal()
            return false
        }
        let configuration = NSWorkspace.OpenConfiguration()
        // This copy has the same identifier, and would be brought forward instead.
        configuration.createsNewApplicationInstance = true
        NSWorkspace.shared.openApplication(at: move.destination, configuration: configuration) {
            _, error in
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    if let error { Self.alertNotReopened(error) }
                    NSApp.terminate(nil)
                }
            }
        }
        return true
    }

    private static func alertNotReopened(_ error: Error) {
        NSLog("Ferrolight moved but could not be opened: %@", "\(error)")
        let alert = NSAlert()
        alert.messageText = "Ferrolight is now in Applications"
        alert.informativeText = "It could not be opened again by itself. Open it from there."
        alert.runModal()
    }

    /// Makes first-run setup's window, over the settings the core keeps, with
    /// macOS sensed for it.
    private func makeSetup() {
        guard let settings = SettingsModel(core: core, home: Self.homeFolder) else {
            NSLog("Ferrolight cannot set up: its data folder could not be used")
            return
        }
        settings.onChange = { [weak self] in self?.applySettings() }
        settings.onRecordingHotKey = { [weak self] recording in
            self?.hotKeyRecording(recording)
        }
        let senses = SetupModel.Senses(
            spotlightHoldsCommandSpace: { SpotlightShortcut.holdsCommandSpaceNow() },
            startIndexing: { [weak self] in self?.indexHomeFolder() },
            checkAccess: { path, done in
                // Reading a protected folder waits while macOS asks the person.
                DispatchQueue.global(qos: .userInitiated).async {
                    let allowed = (try? FileManager.default.contentsOfDirectory(atPath: path)) != nil
                    DispatchQueue.main.async { MainActor.assumeIsolated { done(allowed) } }
                }
            },
            openKeyboardSettings: {
                Self.openSystemSettings("x-apple.systempreferences:com.apple.Keyboard-Settings.extension")
            },
            openPrivacySettings: {
                Self.openSystemSettings(
                    "x-apple.systempreferences:com.apple.preference.security?Privacy_FilesAndFolders")
            },
            finish: { [weak self] in self?.finishSetup() ?? false })
        let model = SetupModel(
            settings: settings,
            folders: SetupModel.ProtectedFolder.asked(
                home: Self.homeFolder, indexed: settings.settings.indexedFolders),
            senses: senses)
        if let hotKeyStatus { model.hotKeyApplied(hotKeyStatus) }
        model.clipboardHotKeyApplied(listHotKeys[.clipboard]?.status)
        let window = SetupWindow(model: model)
        window.onClose = { [weak self] in
            // Let the window finish closing before it is let go.
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self?.setupClosed() }
            }
        }
        setupWindow = window
    }

    /// Shows first-run setup again while it is due, as from the menu-bar menu
    /// after its window was closed midway.
    @objc public func showSetup() {
        guard core.setupDue() else { return }
        if setupWindow == nil { makeSetup() }
        setupWindow?.show()
    }

    /// Records through the core that setup was finished, and starts indexing
    /// if Allow Access was never reached.
    private func finishSetup() -> Bool {
        let finished = core.finishSetup()
        if !finished { NSLog("Ferrolight could not record that setup was finished") }
        indexHomeFolder()
        return finished
    }

    private func setupClosed() {
        setupWindow = nil
        setupMenuItem?.isHidden = !core.setupDue()
    }

    private static func openSystemSettings(_ address: String) {
        if let url = URL(string: address) {
            NSWorkspace.shared.open(url)
        }
    }

    /// Applies what changed in the settings since they were last applied, or
    /// everything the app applies itself at launch: the hotkeys, the theme,
    /// starting at login and the clipboard history. The core applies the rest.
    private func applySettings() {
        guard let settings = core.settings() else { return }
        let atLaunch = appliedSettings == nil
        let changes = settings.changes(since: appliedSettings)
        appliedSettings = settings
        // Their keys may be those of a hotkey that is registered before them now.
        if changes.contains(.clipboardHotkey) { listHotKeys[.clipboard]?.hotKey.unregister() }
        if changes.contains(.windowsHotkey) { listHotKeys[.windows]?.hotKey.unregister() }
        if changes.contains(.itemHotKeys) { itemHotKeys.forEach { $0.unregister() } }
        for change in changes {
            switch change {
            case .hotkey:
                applyHotKey(settings.hotkey)
            case .clipboardHotkey:
                apply(.clipboard, settings.clipboardHotkey)
            case .windowsHotkey:
                apply(.windows, settings.windowsHotkey)
            case .itemHotKeys:
                registerItemHotKeys(settings)
            case .theme:
                NSApp.appearance = settings.theme.appearance
            case .startAtLogin:
                LoginItem.apply(wanted: settings.startsAtLogin, atLaunch: atLaunch)
            case .clipboardHistory:
                applyClipboardHistory()
            case .exchangeRatesTurnedOn:
                exchangeRates.check()
            }
        }
        exchangeRatesMenuItem?.state = settings.downloadsExchangeRates ? .on : .off
        updateClipboardMenu()
        settingsWindow?.model.refresh()
        setupWindow?.model.settings.refresh()
        model.refresh()
    }

    /// Shows the settings window, a view of settings.toml whose changes go
    /// through the core and are applied as soon as they are saved.
    @objc public func showSettings() {
        openSettings(at: nil)
    }

    /// Shows the settings window at `page`, or at the tab shown last.
    private func openSettings(at page: SettingsPage?) {
        if settingsWindow == nil {
            guard let settings = SettingsModel(core: core, home: Self.homeFolder) else {
                NSLog("Ferrolight has no settings to show: its data folder could not be used")
                return
            }
            settings.onChange = { [weak self] in self?.applySettings() }
            settings.onRecordingHotKey = { [weak self] recording in
                self?.hotKeyRecording(recording)
            }
            settings.hotKeyStatuses = itemHotKeyStatuses
            settingsWindow = SettingsWindow(model: settings)
        }
        settingsWindow?.show(page)
    }

    /// Shows the Quicklink that opens `address` in Settings, to change it.
    private func editQuicklink(at address: String) {
        openSettings(at: .web)
        settingsWindow?.model.editQuicklink(at: address)
    }

    /// Shows the Snippet called `name` in Settings, to change it, with the keyboard
    /// on its Keyword if that is what is wanted.
    private func editSnippet(_ name: String, startingAtKeyword: Bool) {
        openSettings(at: .clipboard)
        settingsWindow?.model.editSnippet(named: name, startingAtKeyword: startingAtKeyword)
    }

    /// Shows a new Snippet of `text` in Settings, to name and save it.
    private func saveAsSnippet(_ text: String) {
        openSettings(at: .clipboard)
        settingsWindow?.model.addSnippet(text: text)
    }

    /// Shows `result`, an Item, in Settings, to give it a Keyword or a hotkey.
    private func setKeys(of result: SearchResult) {
        openSettings(at: .general)
        settingsWindow?.model.editItem(
            ItemKeys(
                kind: result.kind, name: result.name, locator: result.locator, keyword: "",
                hotkey: ""))
    }

    /// Stops the hotkeys from taking the keys pressed while a new one is
    /// recorded, and registers them again when recording stops.
    private func hotKeyRecording(_ recording: Bool) {
        if recording {
            hotKey?.unregister()
            listHotKeys.values.forEach { $0.hotKey.unregister() }
            itemHotKeys.forEach { $0.unregister() }
        } else {
            registerHotKey(hotKeyCombination)
            for (list, registered) in listHotKeys { register(list, registered.hotKey.combination) }
            if let appliedSettings { registerItemHotKeys(appliedSettings) }
        }
    }

    /// Registers the hotkey the settings name, telling the person if it could
    /// not be.
    private func applyHotKey(_ text: String) {
        // The core checks the hotkey, giving Option+Space for one it cannot use.
        let combination = HotKeyCombination(text) ?? .optionSpace
        let status = registerHotKey(combination)
        // During setup its hotkey page says what went wrong instead.
        if status != .registered, setupWindow == nil {
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    Self.alertHotKeyProblem(
                        status, combination, instead: "open Ferrolight from its menu-bar icon")
                }
            }
        }
    }

    /// Registers the hotkey of `list` as the settings name it, or none, telling the
    /// person if it could not be.
    private func apply(_ list: ListHotKey, _ text: String) {
        guard let combination = HotKeyCombination(text) else {
            register(list, nil)
            return
        }
        // During setup its clipboard page says what went wrong instead.
        if let status = register(list, combination), status != .registered, setupWindow == nil {
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    Self.alertHotKeyProblem(status, combination, instead: list.instead)
                }
            }
        }
    }

    /// Opens the clipboard history if the person keeps one, and closes it if
    /// not or if they have not answered setup's question yet.
    private func applyClipboardHistory() {
        if keepsClipboardHistory == true {
            openClipboardHistory()
        } else if clipboardIsOpen {
            closeClipboardHistory()
        }
    }

    /// Reads the settings again whenever the file changes on disk, as after an
    /// edit in a text editor, and applies what changed.
    private func followSettingsFile() {
        guard let path = appliedSettings?.path, !path.isEmpty else { return }
        settingsWatcher = SettingsFileWatcher(file: URL(fileURLWithPath: path)) { [weak self] in
            MainActor.assumeIsolated { self?.reloadSettings() }
        }
    }

    private func reloadSettings() {
        if !core.reloadSettings() {
            NSLog("Ferrolight could not read its settings again")
        }
        applySettings()
    }

    /// Changes a setting through the core, which saves it in the file, then
    /// applies what changed.
    private func change(_ key: String, _ set: (Core) -> SettingChange) {
        let change = set(core)
        if change != .saved {
            NSLog("Ferrolight could not change %@: %@", key, String(describing: change))
        }
        applySettings()
    }

    /// Saves the file index before the app quits, waiting at most `timeout`
    /// seconds: a first reading of the home folder still in progress holds a
    /// save until it ends, and quitting must not wait for that.
    public func saveIndexBeforeQuitting(timeout: TimeInterval = 2) {
        guard indexing == .started else { return }
        let core = self.core
        let done = DispatchSemaphore(value: 0)
        DispatchQueue.global(qos: .userInitiated).async {
            if !core.saveIndex() {
                NSLog("Ferrolight could not save the file index")
            }
            done.signal()
        }
        if done.wait(timeout: .now() + timeout) == .timedOut {
            NSLog("Ferrolight quit before the file index was saved; it was still being read")
        }
    }

    @objc public func showPanel() {
        panel.show()
    }

    /// Shows the panel with `=` in the search field, so the Calculation History
    /// is listed at once.
    @objc public func showCalculationHistory() {
        model.showCalculationHistory()
        panel.show()
    }

    @objc private func quit() {
        NSApp.terminate(nil)
    }

    /// Turns the daily download of exchange rates off or on, and downloads them
    /// at once if they are due when it is turned on.
    @objc private func toggleExchangeRates() {
        let downloads = !(appliedSettings?.downloadsExchangeRates ?? true)
        change(SettingKey.downloadExchangeRates) {
            $0.setSetting(SettingKey.downloadExchangeRates, to: downloads)
        }
    }

    @objc private func clearCalculationHistory() {
        if !core.clearCalculations() {
            NSLog("Ferrolight could not clear the calculation history")
        }
        model.refresh()
    }

    /// Pauses remembering the Queries something is chosen for, or takes it up
    /// again; the core keeps the choice. Queries kept are still suggested.
    @objc private func toggleQueryHistoryPause() {
        core.queryHistoryIsPaused.toggle()
        updateQueryHistoryMenu()
    }

    /// Forgets every Query kept, so none is suggested any more.
    @objc private func clearQueryHistory() {
        if !core.clearQueryHistory() {
            NSLog("Ferrolight could not clear the query history")
        }
        model.refresh()
    }

    private func updateQueryHistoryMenu() {
        pauseQueryHistoryMenuItem?.state = core.queryHistoryIsPaused ? .on : .off
    }

    /// Asks first, then forgets everything learned from what was chosen, so
    /// Results are ranked as on the first day.
    @objc private func forgetLearned() {
        let alert = NSAlert()
        alert.messageText = "Forget what Ferrolight has learned?"
        alert.informativeText =
            "Results will be ranked as on the first day: what you chose for each search, and how often you opened things, is forgotten. It cannot be undone."
        alert.addButton(withTitle: "Forget")
        alert.addButton(withTitle: "Cancel")
        NSApp.activate()
        guard alert.runModal() == .alertFirstButtonReturn else { return }
        model.forgetEverythingLearned()
    }

    /// Shows the panel with `/clipboard ` in the search field and the caret
    /// after it, so the clipboard history is listed at once and typing filters it.
    @objc public func showClipboardHistory() {
        model.showClipboardHistory()
        panel.show(selectingQuery: false)
    }

    /// Turns the clipboard history on, opening it, or off, closing it and
    /// keeping what it holds.
    @objc private func toggleClipboardHistory() {
        let keeps = keepsClipboardHistory != true
        change(SettingKey.keepClipboardHistory) {
            $0.setSetting(SettingKey.keepClipboardHistory, to: keeps)
        }
    }

    /// Opens the clipboard history off the main thread, making its key on first
    /// use, then watches the pasteboard unless recording is paused.
    private func openClipboardHistory() {
        let history = clipboardHistory
        let data = Self.dataDirectory
        clipboardQueue.async { [weak self] in
            try? FileManager.default.createDirectory(at: data, withIntermediateDirectories: true)
            let opened = history.open()
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self?.clipboardHistoryOpened(opened) }
            }
        }
    }

    private func clipboardHistoryOpened(_ opened: ClipboardHistory.Opened) {
        // Turned off while it was opening.
        guard keepsClipboardHistory == true else {
            closeClipboardHistory()
            return
        }
        switch opened {
        case .opened, .startedOver:
            clipboardIsOpen = true
            clipboardProblem = nil
        case .unavailable(let reason):
            clipboardIsOpen = false
            clipboardProblem = "Clipboard history is unavailable. \(reason)."
        }
        followClipboard()
        updateClipboardMenu()
        model.refresh()
    }

    /// Stops watching the pasteboard and closes the clipboard history, keeping
    /// what it holds for when it is turned on again.
    private func closeClipboardHistory() {
        clipboardIsOpen = false
        followClipboard()
        clipboardHistory.close()
        model.refresh()
    }

    /// Watches the pasteboard while the clipboard history is open and not
    /// paused, and not at all otherwise.
    private func followClipboard() {
        guard clipboardIsOpen, !core.clipboardIsPaused else {
            clipboardWatcher?.stop()
            return
        }
        if clipboardWatcher == nil {
            clipboardWatcher = makeClipboardWatcher()
        }
        clipboardWatcher?.start()
    }

    private func makeClipboardWatcher() -> ClipboardWatcher {
        let core = self.core
        let queue = clipboardQueue
        let watcher = ClipboardWatcher(
            pasteboard: SystemPasteboard(), frontmostApp: Self.frontmostApp,
            record: { copied in
                queue.async {
                    if core.recordClipboard(copied) == .failed {
                        NSLog("Ferrolight could not record what was copied")
                    }
                }
            })
        watcher.onDenied = { [weak self] in
            NSLog("Ferrolight may not read the clipboard; clipboard history stopped watching it")
            self?.clipboardProblem =
                "Reading the clipboard is not allowed for Ferrolight in System Settings, Privacy & Security."
            self?.updateClipboardMenu()
        }
        return watcher
    }

    /// The app in front, which is the one something was just copied in.
    nonisolated static func frontmostApp() -> ClipboardSourceApp {
        let app = NSWorkspace.shared.frontmostApplication
        return ClipboardSourceApp(identifier: app?.bundleIdentifier, name: app?.localizedName)
    }

    /// Pauses recording, or resumes it. The history remembers it.
    @objc private func toggleClipboardPause() {
        if !core.setClipboardPaused(!core.clipboardIsPaused) {
            NSLog("Ferrolight could not pause or resume the clipboard history")
        }
        followClipboard()
        updateClipboardMenu()
        model.refresh()
    }

    /// Keeps clipboard entries for the number of days in the item's tag. The
    /// core forgets older entries as it saves the setting, off the main thread.
    @objc private func keepClipboardHistory(_ sender: NSMenuItem) {
        let days = sender.tag
        let core = self.core
        clipboardQueue.async { [weak self] in
            let change = core.setSetting(SettingKey.clipboardKeepDays, to: days)
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    if change != .saved {
                        NSLog("Ferrolight could not keep clipboard entries for %d days", days)
                    }
                    self?.applySettings()
                }
            }
        }
    }

    /// Deletes every clipboard entry that is not pinned.
    @objc private func clearClipboardHistory() {
        let core = self.core
        clipboardQueue.async { [weak self] in
            if !core.clearClipboard() {
                NSLog("Ferrolight could not clear the clipboard history")
            }
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self?.model.refresh() }
            }
        }
    }

    private func copiedWithoutPasting() {
        say(CopiedLine.pasteItYourself, instruction: CopiedLine.howToAllowPasting)
        needsAccessibility = true
        updateClipboardMenu()
    }

    private func pasted() {
        guard needsAccessibility else { return }
        needsAccessibility = false
        updateClipboardMenu()
    }

    /// Opens the Accessibility list in System Settings, where the person
    /// allows Ferrolight to paste for them.
    @objc private func openAccessibilitySettings() {
        let address = "x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility"
        if let url = URL(string: address) {
            NSWorkspace.shared.open(url)
        }
    }

    /// Shows in the menu whether the clipboard history is kept and paused, for
    /// how long, and anything the person should know about it.
    private func updateClipboardMenu() {
        clipboardMenuItem?.state = keepsClipboardHistory == true ? .on : .off
        pauseClipboardMenuItem?.state = clipboardIsOpen && core.clipboardIsPaused ? .on : .off
        for item in keepForMenuItems {
            item.state = item.tag == clipboardKeepDays ? .on : .off
        }
        clipboardProblemMenuItem?.title = clipboardProblem ?? ""
        clipboardProblemMenuItem?.isHidden = clipboardProblem == nil
        accessibilityMenuItem?.isHidden = !needsAccessibility
    }

    /// Gives the core the region this Mac is set to in System Settings, which
    /// decides what a currency name several currencies share means ("rupees"
    /// in Nepal are Nepalese rupees), now and whenever the person changes it.
    private func followRegion() {
        giveCoreTheRegion()
        regionObserver = NotificationCenter.default.addObserver(
            forName: NSLocale.currentLocaleDidChangeNotification, object: nil, queue: .main
        ) { [weak self] _ in
            MainActor.assumeIsolated { self?.giveCoreTheRegion() }
        }
    }

    private func giveCoreTheRegion() {
        let region = Locale.current.region?.identifier ?? ""
        if !core.setRegion(region) {
            NSLog("Ferrolight could not read currency names for the region %@", region)
        }
    }

    private func hotKeyPressed() {
        hotKeyPressedAt = reportsTiming ? DispatchTime.now() : nil
        panel.toggle()
        if let pressed = hotKeyPressedAt, panel.isVisible {
            let elapsed = Double(DispatchTime.now().uptimeNanoseconds - pressed.uptimeNanoseconds)
            print(String(format: "hotkey to panel ordered front: %.2f ms", elapsed / 1_000_000))
        }
    }

    /// Shows `list`, or hides the panel if it shows that already.
    private func listHotKeyPressed(_ list: ListHotKey) {
        let shows = list == .clipboard ? model.showsClipboardHistory : model.showsWindows
        if panel.isVisible, shows {
            panel.hide()
        } else if list == .clipboard {
            showClipboardHistory()
        } else {
            showWindows()
        }
    }

    /// Shows the panel with the open windows listed. They are read first, a few
    /// hundredths of a second, so that the first is the one before the current and
    /// Return can be pressed at once.
    private func showWindows() {
        windows.read { [weak self] in
            self?.model.showWindows()
            self?.panel.show(selectingQuery: false)
        }
    }

    /// Lists the pages of System Settings off the main thread, then shows the
    /// new Results for the Query on screen. They change only with macOS, so
    /// once at launch is enough.
    private func loadSettingsPagesInBackground() {
        let settings = self.settings
        let core = self.core
        scanQueue.async { [weak self] in
            let pages = settings.pages()
            core.replaceItems(kind: .settingsPage, items: pages)
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self?.model.refresh() }
            }
        }
    }

    /// Lists the apps again off the main thread, then shows the new Results for
    /// the Query on screen.
    private func rescanApps() {
        let catalogue = self.catalogue
        let core = self.core
        scanQueue.async { [weak self] in
            let apps = catalogue.apps()
            core.replaceItems(
                kind: .app, items: apps.map { Item(name: $0.name, locator: $0.path) })
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self?.model.refresh() }
            }
        }
    }

    /// Starts indexing the folders the settings name (the whole home folder and
    /// the built-in drives unless they say otherwise) off the main thread, saving
    /// the index in the data directory, created if missing; the core indexes them
    /// again whenever those settings change. Loading a saved index can take a
    /// moment; apps are found meanwhile, and files as soon as it is loaded or, the
    /// first time, as each folder is read.
    private func indexHomeFolder() {
        guard !indexStarted else { return }
        indexStarted = true
        let core = self.core
        let home = Self.homeFolder
        let data = Self.dataDirectory
        indexQueue.async { [weak self] in
            let outcome: IndexingStart
            do {
                try FileManager.default.createDirectory(
                    at: data, withIntermediateDirectories: true)
                core.setDrives(BuiltInDrives.folders())
                outcome = core.indexFolders(home: home, dataDirectory: data.path)
            } catch {
                NSLog("Ferrolight could not create %@: %@", data.path, error.localizedDescription)
                outcome = .couldNotStart
            }
            if outcome != .started {
                NSLog("Ferrolight could not index %@: %@", home, String(describing: outcome))
            }
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self?.homeFolderIndexing(outcome) }
            }
        }
    }

    private func homeFolderIndexing(_ outcome: IndexingStart) {
        indexing = outcome
        followIndex()
    }

    /// One line for the menu-bar menu about the file index.
    static func indexMenuTitle(_ status: IndexStatus, indexing: IndexingStart?) -> String {
        if let indexing, indexing != .started {
            return "File index unavailable"
        }
        let files = status.files == 1 ? "1 file" : "\(status.files.formatted()) files"
        switch status.state {
        case .idle:
            return "Indexing files…"
        case .scanning:
            // A first reading counts up from its first folder.
            return status.files == 0 ? "Indexing files…" : "Indexing… \(files)"
        case .watching, .notWatching:
            return "\(files) indexed"
        }
    }

    private func panelShown() {
        // The index may have changed while the panel was hidden.
        shownStatus = core.indexStatus()
        model.refresh()
        followIndexWhileOnScreen()
    }

    /// Follows the file index once a second while the panel or the menu is open,
    /// and not at all while both are hidden.
    private func followIndexWhileOnScreen() {
        let wanted = panel.isVisible || menuIsOpen
        if wanted, followTimer == nil {
            let timer = Timer(timeInterval: Self.followEvery, repeats: true) { [weak self] _ in
                MainActor.assumeIsolated { self?.followIndex() }
            }
            // Common modes, so it also fires while the menu is tracking the mouse.
            RunLoop.main.add(timer, forMode: .common)
            followTimer = timer
        } else if !wanted {
            followTimer?.invalidate()
            followTimer = nil
        }
    }

    /// Shows the index status in the menu, and searches the Query on screen
    /// again if the index changed since it was last searched.
    private func followIndex() {
        let status = core.indexStatus()
        indexMenuItem?.title = Self.indexMenuTitle(status, indexing: indexing)
        if panel.isVisible, status != shownStatus {
            shownStatus = status
            model.refresh()
        }
    }

    public func menuWillOpen(_ menu: NSMenu) {
        menuIsOpen = true
        setupMenuItem?.isHidden = !core.setupDue()
        followIndex()
        followIndexWhileOnScreen()
        updateClipboardMenu()
        updateQueryHistoryMenu()
    }

    public func menuDidClose(_ menu: NSMenu) {
        menuIsOpen = false
        followIndexWhileOnScreen()
    }

    /// The status item's image: Ferrolight's glyph, which macOS tints (ADR 0010).
    static func menuBarImage() -> NSImage {
        MenuBarGlyph.image()
    }

    private func installStatusItem() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        if let button = item.button {
            button.image = Self.menuBarImage()
        }
        let menu = NSMenu()
        menu.delegate = self
        let show = NSMenuItem(
            title: "Show Ferrolight", action: #selector(AppController.showPanel), keyEquivalent: "")
        show.target = self
        menu.addItem(show)
        let setup = NSMenuItem(
            title: "Continue setup…", action: #selector(AppController.showSetup), keyEquivalent: "")
        setup.target = self
        setup.isHidden = setupWindow == nil
        menu.addItem(setup)
        setupMenuItem = setup
        let history = NSMenuItem(
            title: "Show calculation history",
            action: #selector(AppController.showCalculationHistory), keyEquivalent: "")
        history.target = self
        history.toolTip =
            "The calculations whose answers you copied with Return, newest first. Typing = in Ferrolight shows them too."
        menu.addItem(history)
        let clipboard = NSMenuItem(
            title: "Show clipboard history",
            action: #selector(AppController.showClipboardHistory), keyEquivalent: "")
        clipboard.target = self
        clipboard.toolTip =
            "What you copied, pinned entries first, then newest first. Typing /clipboard, or just /c, in Ferrolight shows it too."
        menu.addItem(clipboard)
        menu.addItem(.separator())
        let hotKeyLine = NSMenuItem(
            title: (hotKeyStatus ?? .registered).menuTitle(for: hotKeyCombination), action: nil,
            keyEquivalent: "")
        hotKeyLine.isEnabled = false
        menu.addItem(hotKeyLine)
        hotKeyMenuItem = hotKeyLine
        for list in ListHotKey.allCases {
            let line = NSMenuItem(title: "", action: nil, keyEquivalent: "")
            line.isEnabled = false
            menu.addItem(line)
            listHotKeyMenuItems[list] = line
        }
        updateListHotKeyMenuItems()
        let indexLine = NSMenuItem(
            title: Self.indexMenuTitle(core.indexStatus(), indexing: indexing), action: nil,
            keyEquivalent: "")
        indexLine.isEnabled = false
        menu.addItem(indexLine)
        indexMenuItem = indexLine
        menu.addItem(.separator())
        let rates = NSMenuItem(
            title: "Download exchange rates", action: #selector(AppController.toggleExchangeRates),
            keyEquivalent: "")
        rates.target = self
        rates.state = appliedSettings?.downloadsExchangeRates ?? true ? .on : .off
        rates.toolTip =
            "Once a day, download central banks' exchange rates, blended by Frankfurter (frankfurter.dev), to convert currencies. Nothing about you is sent."
        menu.addItem(rates)
        exchangeRatesMenuItem = rates
        let clear = NSMenuItem(
            title: "Clear calculation history",
            action: #selector(AppController.clearCalculationHistory), keyEquivalent: "")
        clear.target = self
        clear.toolTip = "Type = to see the calculations whose answers you copied."
        menu.addItem(clear)
        let pauseQueries = NSMenuItem(
            title: "Pause query history",
            action: #selector(AppController.toggleQueryHistoryPause), keyEquivalent: "")
        pauseQueries.target = self
        pauseQueries.toolTip =
            "Ferrolight offers what you searched for before as you type it again. While paused, nothing new is kept; what is kept is still offered."
        menu.addItem(pauseQueries)
        pauseQueryHistoryMenuItem = pauseQueries
        let clearQueries = NSMenuItem(
            title: "Clear query history",
            action: #selector(AppController.clearQueryHistory), keyEquivalent: "")
        clearQueries.target = self
        clearQueries.toolTip =
            "Forget every search Ferrolight offers as you type. Shift-Command-Delete on one forgets just that one."
        menu.addItem(clearQueries)
        let forget = NSMenuItem(
            title: "Forget what Ferrolight learned…",
            action: #selector(AppController.forgetLearned), keyEquivalent: "")
        forget.target = self
        forget.toolTip =
            "Ferrolight puts first what you chose before for the same search, and leads with what you open often. This forgets all of it. Shift-Command-Delete on a row forgets just that one."
        menu.addItem(forget)
        menu.addItem(.separator())
        addClipboardItems(to: menu)
        menu.addItem(.separator())
        let settingsItem = NSMenuItem(
            title: "Settings…", action: #selector(AppController.showSettings), keyEquivalent: ",")
        settingsItem.target = self
        settingsItem.toolTip =
            "The hotkey, appearance, folders, clipboard history, web search and privacy. Every setting is also in settings.toml."
        menu.addItem(settingsItem)
        let updatesItem = NSMenuItem(
            title: "Check for Updates…",
            action: #selector(UpdateCheckWindow.checkForUpdates(_:)), keyEquivalent: "")
        updatesItem.target = updates
        updatesItem.toolTip =
            "Ask GitHub whether a newer version of Ferrolight has been released. Ferrolight only asks when you choose this, and sends nothing about you."
        menu.addItem(updatesItem)
        let quitItem = NSMenuItem(
            title: "Quit Ferrolight", action: #selector(AppController.quit), keyEquivalent: "q")
        quitItem.target = self
        menu.addItem(quitItem)
        item.menu = menu
        statusItem = item
    }

    /// The clipboard history's items in the menu-bar menu: whether it is kept,
    /// paused and for how long, clearing it, and a line for anything the person
    /// should know, hidden while there is nothing.
    private func addClipboardItems(to menu: NSMenu) {
        let keeps = NSMenuItem(
            title: "Clipboard history", action: #selector(AppController.toggleClipboardHistory),
            keyEquivalent: "")
        keeps.target = self
        keeps.toolTip =
            "Keep what you copy, encrypted on this Mac, to find it again with /clipboard. Turning it off stops recording and keeps what is there."
        menu.addItem(keeps)
        clipboardMenuItem = keeps
        let pause = NSMenuItem(
            title: "Pause clipboard history",
            action: #selector(AppController.toggleClipboardPause), keyEquivalent: "")
        pause.target = self
        menu.addItem(pause)
        pauseClipboardMenuItem = pause
        let keepFor = NSMenuItem(title: "Keep for", action: nil, keyEquivalent: "")
        let choices = NSMenu()
        keepForMenuItems = Self.clipboardRetentionChoices.map { count in
            let item = NSMenuItem(
                title: Self.days(count), action: #selector(AppController.keepClipboardHistory(_:)),
                keyEquivalent: "")
            item.target = self
            item.tag = count
            choices.addItem(item)
            return item
        }
        keepFor.submenu = choices
        menu.addItem(keepFor)
        let clear = NSMenuItem(
            title: "Clear clipboard history",
            action: #selector(AppController.clearClipboardHistory), keyEquivalent: "")
        clear.target = self
        clear.toolTip = "Delete every entry that is not pinned."
        menu.addItem(clear)
        let problem = NSMenuItem(title: "", action: nil, keyEquivalent: "")
        problem.isEnabled = false
        menu.addItem(problem)
        clipboardProblemMenuItem = problem
        let accessibility = NSMenuItem(
            title: "Copied. Allow Ferrolight in Accessibility to paste directly",
            action: #selector(AppController.openAccessibilitySettings), keyEquivalent: "")
        accessibility.target = self
        accessibility.toolTip =
            "Opens Privacy & Security, Accessibility in System Settings. Until Ferrolight is allowed there, Return puts the entry on the clipboard for you to paste."
        menu.addItem(accessibility)
        accessibilityMenuItem = accessibility
        updateClipboardMenu()
    }

    /// Opens a Result: an app is launched, a file opens in its default app, a
    /// folder opens in Finder, a settings page in System Settings, a web
    /// search in the default browser, and a Quicklink there or in the app its
    /// address belongs to. `failed` is told of a path that is no longer
    /// there; what macOS cannot open once it took it, macOS says itself. An answer, a clipboard entry or a Command is never opened: the
    /// search model copies, pastes or runs it instead.
    static func open(_ result: SearchResult, failed: @MainActor (ActionFailure) -> Void) {
        if result.kind == .webSearch {
            // Opened in the default browser: the first time anything is sent.
            guard let url = URL(string: result.locator), NSWorkspace.shared.open(url) else {
                NSLog("Ferrolight could not open the web search %@", result.locator)
                failed(.notOpened("Couldn't search the web for \(result.name)"))
                return
            }
            return
        }
        guard result.kind.isItem, result.kind != .command else { return }
        if result.kind == .quicklink {
            let url = URL(string: result.locator)
            let what = "Couldn't open \(result.name)"
            if let url, let scheme = url.scheme, NSWorkspace.shared.urlForApplication(toOpen: url) == nil {
                failed(.noApp(what, opens: scheme))
                return
            }
            guard let url, NSWorkspace.shared.open(url) else {
                // Named, not by its address: the words typed for it are kept nowhere (ADR 0019).
                NSLog("Ferrolight could not open the Quicklink %@", result.name)
                failed(.notOpened(what))
                return
            }
            return
        }
        if result.kind == .settingsPage {
            guard let url = URL(string: result.locator), NSWorkspace.shared.open(url) else {
                NSLog("Ferrolight could not open the settings page %@", result.locator)
                failed(.notOpened("Couldn't open \(result.name)"))
                return
            }
            return
        }
        let path = result.locator
        guard FileManager.default.fileExists(atPath: path) else {
            NSLog("Ferrolight could not open %@: it is no longer there", path)
            failed(.gone("Couldn't open \(result.name)"))
            return
        }
        let url = URL(fileURLWithPath: path)
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.activates = true
        switch result.kind {
        case .app:
            NSWorkspace.shared.openApplication(
                at: url, configuration: configuration, completionHandler: logFailure(opening: path))
        case .file, .folder:
            // A folder's default app is Finder.
            NSWorkspace.shared.open(
                url, configuration: configuration, completionHandler: logFailure(opening: path))
        case .answer, .clipboard, .settingsPage, .suggestion, .command, .webSearch, .scope,
            .quicklink, .snippet, .window:
            break
        }
    }

    /// Hides `result` if it is the app in front, as its own menu's Hide does; false
    /// if it is not.
    static func hideIfInFront(_ result: SearchResult) -> Bool {
        guard let app = NSWorkspace.shared.frontmostApplication, let place = app.bundleURL,
            isSamePlace(place, URL(fileURLWithPath: result.locator))
        else { return false }
        return app.hide()
    }

    /// Whether two paths lead to one app: /Applications/Safari.app is a link to
    /// where macOS runs Safari from.
    nonisolated static func isSamePlace(_ first: URL, _ second: URL) -> Bool {
        first.resolvingSymlinksInPath().path == second.resolvingSymlinksInPath().path
    }

    /// Shows an app, file or folder selected in a Finder window. `failed` is told
    /// of a path that is no longer there.
    static func reveal(_ result: SearchResult, failed: @MainActor (ActionFailure) -> Void) {
        guard [.app, .file, .folder].contains(result.kind) else { return }
        guard FileManager.default.fileExists(atPath: result.locator) else {
            NSLog("Ferrolight could not reveal %@: it is no longer there", result.locator)
            failed(.gone("Couldn't show \(result.name) in Finder"))
            return
        }
        NSWorkspace.shared.activateFileViewerSelecting([URL(fileURLWithPath: result.locator)])
    }

    /// The apps macOS says can open a file or folder, as Finder's Open With
    /// lists them, the default one marked; none for any other Result.
    nonisolated private static func appsToOpen(_ result: SearchResult) -> [OpenWithApp] {
        guard result.kind == .file || result.kind == .folder,
            FileManager.default.fileExists(atPath: result.locator)
        else { return [] }
        let item = URL(fileURLWithPath: result.locator)
        let workspace = NSWorkspace.shared
        let defaultApp = workspace.urlForApplication(toOpen: item)?.standardizedFileURL.path
        return workspace.urlsForApplications(toOpen: item).map { app in
            let path = app.standardizedFileURL.path
            var name = FileManager.default.displayName(atPath: path)
            if name.hasSuffix(".app") { name = String(name.dropLast(4)) }
            return OpenWithApp(name: name, path: path, isDefault: path == defaultApp)
        }
    }

    /// Opens a file or folder with `app`, as Finder's Open With does. `failed` is
    /// told of a path that is no longer there.
    static func open(
        _ result: SearchResult, with app: OpenWithApp, failed: @MainActor (ActionFailure) -> Void
    ) {
        guard result.kind == .file || result.kind == .folder else { return }
        let path = result.locator
        guard FileManager.default.fileExists(atPath: path) else {
            NSLog("Ferrolight could not open %@: it is no longer there", path)
            failed(.gone("Couldn't open \(result.name) with \(app.name)"))
            return
        }
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.activates = true
        NSWorkspace.shared.open(
            [URL(fileURLWithPath: path)], withApplicationAt: URL(fileURLWithPath: app.path),
            configuration: configuration, completionHandler: logFailure(opening: path))
    }

    /// Puts an answer's text, or a path or name, on the general pasteboard as
    /// plain text, for the person to paste. While a clipboard history is kept, the watcher records
    /// it like any other copy.
    private static func copyToPasteboard(_ text: String, failed: @MainActor (ActionFailure) -> Void) {
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        if !pasteboard.setString(text, forType: .string) {
            NSLog("Ferrolight could not copy the text")
            failed(.notCopied(text))
        }
    }

    nonisolated private static func logFailure(
        opening path: String
    ) -> @Sendable (NSRunningApplication?, Error?) -> Void {
        { _, error in
            if let error {
                NSLog("Ferrolight could not open %@: %@", path, error.localizedDescription)
            }
        }
    }

    private static func alertHotKeyProblem(
        _ status: HotKeyStatus, _ combination: HotKeyCombination, instead: String
    ) {
        let alert = NSAlert()
        alert.alertStyle = .warning
        let keys = combination.symbols
        switch status {
        case .takenByAnotherApp:
            alert.messageText = "\(keys) is already used by another app"
            alert.informativeText =
                "Ferrolight could not take \(keys) because another app holds it. Quit that app or change its shortcut, or choose another hotkey in Ferrolight's settings. Until then, \(instead)."
        default:
            alert.messageText = "Ferrolight could not set up \(keys)"
            alert.informativeText =
                "\(status.menuTitle(for: combination)). Until you choose other keys, \(instead)."
        }
        NSApp.activate()
        alert.runModal()
    }
}

extension AppController: NSMenuItemValidation {
    /// Pausing and clearing the clipboard history are offered only while it is
    /// open; every other item with an action always.
    public func validateMenuItem(_ menuItem: NSMenuItem) -> Bool {
        switch menuItem.action {
        case #selector(AppController.toggleClipboardPause)?,
            #selector(AppController.clearClipboardHistory)?:
            return clipboardIsOpen
        default:
            return true
        }
    }
}
