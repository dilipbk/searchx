import AppKit

/// Everything the running app is made of, wired together: the core, the app
/// catalogue feeding it, the search model and panel, the hotkey and the menu-bar
/// item. `--self-check` builds the same objects without entering the run loop.
@MainActor
public final class AppController: NSObject {
    public let core: Core
    public let catalogue: AppCatalogue
    public let model: SearchModel
    public let panel: SearchPanel
    public private(set) var hotKeyStatus: HotKeyStatus?

    private var hotKey: HotKey?
    private var statusItem: NSStatusItem?
    private var hotKeyMenuItem: NSMenuItem?
    private var watcher: FolderWatcher?
    private let scanQueue = DispatchQueue(label: "io.github.dilipbk.ferrolight.app-scan")
    /// Set when FERROLIGHT_TIMING=1: when the last hotkey press arrived.
    private var hotKeyPressedAt: DispatchTime?
    private let reportsTiming = ProcessInfo.processInfo.environment["FERROLIGHT_TIMING"] == "1"

    /// Builds every object, hidden; nil only if the core could not be created.
    public init?(catalogue: AppCatalogue = AppCatalogue(), icons: IconProvider = .workspace) {
        guard let core = Core() else { return nil }
        self.core = core
        self.catalogue = catalogue
        model = SearchModel(core: core, open: AppController.open)
        panel = SearchPanel(model: model, icons: icons)
        super.init()
        let panel = self.panel
        model.onDismiss = { [weak panel] in panel?.hide() }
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

    /// Starts the app: apps listed, menu-bar item shown, hotkey registered and the
    /// app folders watched. The panel stays hidden until it is asked for.
    public func start() {
        loadApps()
        installStatusItem()
        let status = registerHotKey()
        if status != .registered {
            DispatchQueue.main.async { Self.alertHotKeyProblem(status) }
        }
        watcher = FolderWatcher(folders: catalogue.folders) { [weak self] in
            MainActor.assumeIsolated { self?.rescanApps() }
        }
    }

    @objc public func showPanel() {
        panel.show()
    }

    @objc private func quit() {
        NSApp.terminate(nil)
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

    private func installStatusItem() {
        let item = NSStatusBar.system.statusItem(withLength: NSStatusItem.squareLength)
        if let button = item.button {
            let image = NSImage(
                systemSymbolName: "magnifyingglass", accessibilityDescription: "Ferrolight")
            image?.isTemplate = true
            button.image = image
        }
        let menu = NSMenu()
        let show = NSMenuItem(
            title: "Show Ferrolight", action: #selector(AppController.showPanel), keyEquivalent: "")
        show.target = self
        menu.addItem(show)
        menu.addItem(.separator())
        let hotKeyLine = NSMenuItem(
            title: hotKeyStatus?.menuTitle ?? "Hotkey: \(HotKey.optionSpace)", action: nil,
            keyEquivalent: "")
        hotKeyLine.isEnabled = false
        menu.addItem(hotKeyLine)
        hotKeyMenuItem = hotKeyLine
        menu.addItem(.separator())
        let quitItem = NSMenuItem(
            title: "Quit Ferrolight", action: #selector(AppController.quit), keyEquivalent: "q")
        quitItem.target = self
        menu.addItem(quitItem)
        item.menu = menu
        statusItem = item
    }

    nonisolated private static func open(_ result: SearchResult) {
        let url = URL(fileURLWithPath: result.locator)
        let configuration = NSWorkspace.OpenConfiguration()
        configuration.activates = true
        NSWorkspace.shared.openApplication(at: url, configuration: configuration) { _, error in
            if let error {
                NSLog("Ferrolight could not open %@: %@", result.locator, error.localizedDescription)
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
