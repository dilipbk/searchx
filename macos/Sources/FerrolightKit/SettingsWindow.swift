import AppKit
import SwiftUI

/// The settings window, made the first time it is shown and kept for the next.
/// While the hotkey is being recorded, the keys pressed in it go to the model
/// instead of the controls.
@MainActor
public final class SettingsWindow: NSObject, NSWindowDelegate {
    public let model: SettingsModel
    private var window: NSWindow?
    private var keyMonitor: Any?

    public init(model: SettingsModel) {
        self.model = model
    }

    /// Shows the window in front of every other app's.
    public func show() {
        let window = self.window ?? makeWindow()
        NSApp.activate()
        window.makeKeyAndOrderFront(nil)
    }

    public var isVisible: Bool { window?.isVisible ?? false }

    private func makeWindow() -> NSWindow {
        let view = SettingsView(
            model: model,
            chooseFolder: { [weak self] chosen in self?.chooseFolder(chosen) },
            openFile: { [weak self] in self?.openFile() })
        let window = NSWindow(contentViewController: NSHostingController(rootView: view))
        window.title = "Ferrolight Settings"
        window.styleMask = [.titled, .closable, .miniaturizable]
        window.isReleasedWhenClosed = false
        window.delegate = self
        window.center()
        self.window = window
        keyMonitor = NSEvent.addLocalMonitorForEvents(matching: .keyDown) { [weak self] event in
            MainActor.assumeIsolated { () -> NSEvent? in
                guard let self else { return event }
                return self.keyDown(event)
            }
        }
        return window
    }

    /// Hands a key pressed in this window to the model while it records the
    /// hotkey; closes the window on Command-W, as the app has no menu bar of
    /// its own to do it. Returns the event when it goes on to the controls.
    private func keyDown(_ event: NSEvent) -> NSEvent? {
        guard let window, event.window === window else { return event }
        if model.recordHotKey(keyCode: event.keyCode, modifiers: event.modifierFlags) {
            return nil
        }
        let held = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
        if held == .command, event.charactersIgnoringModifiers == "w" {
            window.performClose(nil)
            return nil
        }
        return event
    }

    public func windowWillClose(_ notification: Notification) {
        model.cancelRecordingHotKey()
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
