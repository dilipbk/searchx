import AppKit
import Carbon.HIToolbox
import SwiftUI

/// The settings window, a tab for each `SettingsPage` in its toolbar, made the
/// first time it is shown and kept for the next.
/// While the hotkey is being recorded, the keys pressed in it go to the model
/// instead of the controls.
@MainActor
public final class SettingsWindow: NSObject, NSWindowDelegate {
    public let model: SettingsModel
    private var window: NSWindow?
    private var keyMonitor: Any?
    let tabs = SettingsTabs()

    public init(model: SettingsModel) {
        self.model = model
    }

    /// Shows the window in front of every other app's, at `page` if given and
    /// otherwise at the tab shown last.
    public func show(_ page: SettingsPage? = nil) {
        let window = self.window ?? makeWindow()
        // Read again, which also fits the tabs to the screen it is on now.
        model.refresh()
        if let page, let index = SettingsPage.allCases.firstIndex(of: page) {
            tabs.selectedTabViewItemIndex = index
        }
        NSApp.activate()
        window.makeKeyAndOrderFront(nil)
        tabs.clearFocus()
    }

    public var isVisible: Bool { window?.isVisible ?? false }

    private func makeWindow() -> NSWindow {
        tabs.tabStyle = .toolbar
        // Only the tab a hotkey is on says that the next keys become it.
        tabs.onSelect = { [weak self] in self?.model.cancelRecordingHotKey() }
        for page in SettingsPage.allCases {
            let view = SettingsView(
                model: model, page: page, maxHeight: { [weak self] in self?.maxHeight ?? .infinity },
                chooseFolder: { [weak self] chosen in self?.chooseFolder(chosen) },
                openFile: { [weak self] in self?.openFile() })
            let hosting = NSHostingController(rootView: view)
            hosting.sizingOptions = .preferredContentSize
            hosting.title = page.title
            let item = NSTabViewItem(viewController: hosting)
            item.label = page.title
            item.image = NSImage(systemSymbolName: page.symbol, accessibilityDescription: nil)
            tabs.addTabViewItem(item)
        }
        let window = ControlsWindow(contentViewController: tabs)
        window.styleMask = [.titled, .closable, .miniaturizable]
        window.toolbarStyle = .preference
        window.isReleasedWhenClosed = false
        window.delegate = self
        window.center()
        self.window = window
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            guard let self else { return event }
            // Only what is sent to the main actor is taken from the event.
            let key = Key(
                code: event.keyCode, modifiers: event.modifierFlags,
                windowNumber: event.windowNumber)
            let consumed = MainActor.assumeIsolated { self.consume(key) }
            return consumed ? nil : event
        }
        return window
    }

    /// The tallest a tab may be for the window to fit on the screen, with room
    /// for its title bar and toolbar.
    private var maxHeight: CGFloat {
        ((window?.screen ?? NSScreen.main)?.visibleFrame.height ?? 800) - 120
    }

    /// A taller tab makes the window grow downwards: it is moved up to stay on
    /// the screen.
    public func windowDidResize(_ notification: Notification) {
        guard let window, let screen = window.screen?.visibleFrame,
            window.frame.minY < screen.minY
        else { return }
        window.setFrameOrigin(
            NSPoint(x: window.frame.minX, y: min(screen.minY, screen.maxY - window.frame.height)))
    }

    /// What a key pressed says.
    private struct Key: Sendable {
        let code: UInt16
        let modifiers: NSEvent.ModifierFlags
        let windowNumber: Int
    }

    /// Hands a key pressed in this window to the model while it records the
    /// hotkey; Command-1 to Command-4 show the tabs. True when the key goes no
    /// further.
    private func consume(_ key: Key) -> Bool {
        guard let window, key.windowNumber == window.windowNumber else { return false }
        if model.recordHotKey(keyCode: key.code, modifiers: key.modifiers) {
            return true
        }
        let held = key.modifiers.intersection(.deviceIndependentFlagsMask)
        // By key, as a French keyboard's number row types digits only with Shift.
        guard held.subtracting(.capsLock) == .command,
            let index = [kVK_ANSI_1, kVK_ANSI_2, kVK_ANSI_3, kVK_ANSI_4].firstIndex(of: Int(key.code))
        else { return false }
        tabs.selectedTabViewItemIndex = index
        return true
    }

    public func windowWillClose(_ notification: Notification) {
        model.cancelRecordingHotKey()
        model.cancelQuicklink()
        model.cancelItem()
        model.cancelSnippet()
        model.forgetRemovedSnippet()
    }

    /// Asks for a folder in a sheet over the window.
    private func chooseFolder(_ chosen: @escaping (String) -> Void) {
        guard let window else { return }
        let panel = NSOpenPanel()
        panel.canChooseDirectories = true
        panel.canChooseFiles = false
        panel.allowsMultipleSelection = false
        panel.prompt = "Choose"
        panel.beginSheetModal(for: window) { response in
            guard response == .OK, let url = panel.url else { return }
            MainActor.assumeIsolated { chosen(url.path) }
        }
    }

    /// Opens settings.toml in the app that opens .toml files, or in TextEdit
    /// when there is none.
    private func openFile() {
        let path = model.settings.path
        guard !path.isEmpty else { return }
        let file = URL(fileURLWithPath: path)
        let workspace = NSWorkspace.shared
        if workspace.urlForApplication(toOpen: file) != nil {
            workspace.open(file)
            return
        }
        let textEdit =
            workspace.urlForApplication(withBundleIdentifier: "com.apple.TextEdit")
            ?? URL(fileURLWithPath: "/System/Applications/TextEdit.app")
        workspace.open(
            [file], withApplicationAt: textEdit, configuration: NSWorkspace.OpenConfiguration()
        ) { _, error in
            if let error {
                NSLog("Ferrolight could not open %@: %@", path, error.localizedDescription)
            }
        }
    }
}

/// The settings window's tabs. A tab opens with no control focused, so that
/// Space pressed at once changes nothing; Tab goes to the first.
final class SettingsTabs: NSTabViewController {
    /// Runs when another tab is shown.
    var onSelect: () -> Void = {}

    override func tabView(_ tabView: NSTabView, didSelect tabViewItem: NSTabViewItem?) {
        super.tabView(tabView, didSelect: tabViewItem)
        onSelect()
        clearFocus()
    }

    func clearFocus() {
        // SwiftUI focuses the first control just after the tab is shown.
        DispatchQueue.main.async { [weak self] in
            MainActor.assumeIsolated { _ = self?.view.window?.makeFirstResponder(nil) }
        }
    }
}
