import AppKit

/// Everything the running app is made of, wired together: the core, the app
/// catalogue feeding it, the home folder's file index, the exchange rates, the
/// search model and panel, the hotkey and the menu-bar item. `--self-check`
/// builds the same objects without entering the run loop, indexing the home
/// folder, touching the data directory or downloading anything.
@MainActor
public final class AppController: NSObject, NSMenuDelegate {
    public let core: Core
    public let catalogue: AppCatalogue
    public let model: SearchModel
    public let panel: SearchPanel
    public let exchangeRates: ExchangeRateRefresher
    public private(set) var hotKeyStatus: HotKeyStatus?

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

    /// The UserDefaults key of whether the exchange rates may be downloaded.
    nonisolated static let downloadsExchangeRatesKey = "DownloadExchangeRates"

    /// Whether the exchange rates may be downloaded: on unless the person turned
    /// it off in the menu. Kept in UserDefaults for now; it moves to the settings
    /// file when settings arrive (piece 8).
    nonisolated public static var downloadsExchangeRates: Bool {
        get { UserDefaults.standard.object(forKey: downloadsExchangeRatesKey) as? Bool ?? true }
        set { UserDefaults.standard.set(newValue, forKey: downloadsExchangeRatesKey) }
    }

    private var hotKey: HotKey?
    /// Tells the core the region again whenever the person changes it.
    private var regionObserver: NSObjectProtocol?
    private var statusItem: NSStatusItem?
    private var hotKeyMenuItem: NSMenuItem?
    private var indexMenuItem: NSMenuItem?
    private var exchangeRatesMenuItem: NSMenuItem?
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

    /// Builds every object, hidden; nil only if the core could not be created.
    public init?(catalogue: AppCatalogue = AppCatalogue(), icons: IconProvider = .workspace) {
        guard let core = Core() else { return nil }
        self.core = core
        self.catalogue = catalogue
        model = SearchModel(
            core: core, open: AppController.open, copy: AppController.copyToPasteboard)
        exchangeRates = ExchangeRateRefresher(
            core: core, isAllowed: { AppController.downloadsExchangeRates })
        panel = SearchPanel(model: model, icons: icons, home: Self.homeFolder)
        super.init()
        let panel = self.panel
        model.onDismiss = { [weak panel] in panel?.hide() }
        panel.onShow = { [weak self] in self?.panelShown() }
        panel.onHide = { [weak self] in self?.followIndexWhileOnScreen() }
    }

    /// Lists the installed apps and gives them to the core; returns how many.
    @discardableResult
    public func loadApps() -> Int {
        let apps = catalogue.apps()
        core.replaceItems(kind: .app, items: apps.map { Item(name: $0.name, locator: $0.path) })
        model.refresh()
        return apps.count
    }

    /// Registers Option+Space to toggle the panel.
    @discardableResult
    public func registerHotKey() -> HotKeyStatus {
        let hotKey = HotKey { [weak self] in
            MainActor.assumeIsolated { self?.hotKeyPressed() }
        }
        let status = hotKey.register()
        self.hotKey = hotKey
        hotKeyStatus = status
        hotKeyMenuItem?.title = status.menuTitle
        return status
    }

    /// Starts the app: apps listed, the saved exchange rates and calculations
    /// loaded, the Mac's region given to the core, menu-bar item shown, hotkey
    /// registered, the app folders watched, the home folder indexed in the
    /// background and the exchange rates downloaded when due. The panel stays
    /// hidden until it is asked for, and finds apps at once.
    public func start() {
        loadApps()
        if !core.setDataDirectory(Self.dataDirectory.path) {
            NSLog("Ferrolight could not use %@ for its data", Self.dataDirectory.path)
        }
        followRegion()
        installStatusItem()
        let status = registerHotKey()
        if status != .registered {
            DispatchQueue.main.async { Self.alertHotKeyProblem(status) }
        }
        watcher = FolderWatcher(folders: catalogue.folders) { [weak self] in
            MainActor.assumeIsolated { self?.rescanApps() }
        }
        indexHomeFolder()
        exchangeRates.start()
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
        Self.downloadsExchangeRates.toggle()
        exchangeRatesMenuItem?.state = Self.downloadsExchangeRates ? .on : .off
        if Self.downloadsExchangeRates {
            exchangeRates.check()
        }
    }

    @objc private func clearCalculationHistory() {
        if !core.clearCalculations() {
            NSLog("Ferrolight could not clear the calculation history")
        }
        model.refresh()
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

    /// Starts indexing the home folder off the main thread, saving the index in
    /// the data directory, created if missing. Loading a saved index can take a
    /// moment; apps are found meanwhile, and files as soon as it is loaded or,
    /// the first time, as each folder is read.
    private func indexHomeFolder() {
        let core = self.core
        let home = Self.homeFolder
        let data = Self.dataDirectory
        indexQueue.async { [weak self] in
            let outcome: IndexingStart
            do {
                try FileManager.default.createDirectory(
                    at: data, withIntermediateDirectories: true)
                outcome = core.indexFolder(home, dataDirectory: data.path)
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
        followIndex()
        followIndexWhileOnScreen()
    }

    public func menuDidClose(_ menu: NSMenu) {
        menuIsOpen = false
        followIndexWhileOnScreen()
    }

    private func installStatusItem() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        if let button = item.button {
            let image = NSImage(
                systemSymbolName: "magnifyingglass", accessibilityDescription: "Ferrolight")
            image?.isTemplate = true
            button.image = image
        }
        let menu = NSMenu()
        menu.delegate = self
        let show = NSMenuItem(
            title: "Show Ferrolight", action: #selector(AppController.showPanel), keyEquivalent: "")
        show.target = self
        menu.addItem(show)
        let history = NSMenuItem(
            title: "Show calculation history",
            action: #selector(AppController.showCalculationHistory), keyEquivalent: "")
        history.target = self
        history.toolTip =
            "The calculations whose answers you copied with Return, newest first. Typing = in Ferrolight shows them too."
        menu.addItem(history)
        menu.addItem(.separator())
        let hotKeyLine = NSMenuItem(
            title: hotKeyStatus?.menuTitle ?? "Hotkey: \(HotKey.optionSpace)", action: nil,
            keyEquivalent: "")
        hotKeyLine.isEnabled = false
        menu.addItem(hotKeyLine)
        hotKeyMenuItem = hotKeyLine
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
        rates.state = Self.downloadsExchangeRates ? .on : .off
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
        menu.addItem(.separator())
        let quitItem = NSMenuItem(
            title: "Quit Ferrolight", action: #selector(AppController.quit), keyEquivalent: "q")
        quitItem.target = self
        menu.addItem(quitItem)
        item.menu = menu
        statusItem = item
    }

    /// Opens a Result: an app is launched, a file opens in its default app and a
    /// folder opens in Finder. A path that is no longer there is only logged. An
    /// answer is never opened: the search model copies it instead.
    nonisolated private static func open(_ result: SearchResult) {
        guard result.kind != .answer, result.kind != .clipboard else { return }
        let path = result.locator
        guard FileManager.default.fileExists(atPath: path) else {
            NSLog("Ferrolight could not open %@: it is no longer there", path)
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
        case .answer, .clipboard:
            break
        }
    }

    /// Puts an answer's text on the general pasteboard as plain text. It is not
    /// pasted into the app the person was in: that comes with clipboard history.
    nonisolated private static func copyToPasteboard(_ text: String) {
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        if !pasteboard.setString(text, forType: .string) {
            NSLog("Ferrolight could not copy the answer")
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

    private static func alertHotKeyProblem(_ status: HotKeyStatus) {
        let alert = NSAlert()
        alert.alertStyle = .warning
        switch status {
        case .takenByAnotherApp:
            alert.messageText = "\(HotKey.optionSpace) is already used by another app"
            alert.informativeText =
                "Ferrolight could not take Option+Space because another app holds it. Quit that app or change its shortcut, then reopen Ferrolight. Until then, open Ferrolight from its menu-bar icon."
        default:
            alert.messageText = "Ferrolight could not set up \(HotKey.optionSpace)"
            alert.informativeText =
                "\(status.menuTitle). Open Ferrolight from its menu-bar icon instead."
        }
        NSApp.activate()
        alert.runModal()
    }
}
