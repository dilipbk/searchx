import AppKit
import SwiftUI

/// First-run setup's window, brought in front of every other app's. While
/// the hotkey is being recorded, the keys pressed in it go to the model.
/// Closing it before the last page leaves setup due, so it comes back at the
/// next launch, or from the menu-bar menu.
@MainActor
public final class SetupWindow: NSObject, NSWindowDelegate {
    public let model: SetupModel
    /// Runs when the window closes, whichever page it was on.
    public var onClose: () -> Void = {}
    private var window: NSWindow?
    private var keyMonitor: Any?

    public init(model: SetupModel) {
        self.model = model
    }

    public var isVisible: Bool { window?.isVisible ?? false }

    /// Shows the window in front of every other app's.
    public func show() {
        let window = self.window ?? makeWindow()
        NSApp.activate()
        window.makeKeyAndOrderFront(nil)
    }

    public func close() {
        window?.performClose(nil)
    }

    private func makeWindow() -> NSWindow {
        let view = SetupView(model: model, close: { [weak self] in self?.close() })
        let window = NSWindow(contentViewController: NSHostingController(rootView: view))
        window.title = "Set Up Ferrolight"
        window.styleMask = [.titled, .closable]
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

    /// What a key pressed says.
    private struct Key: Sendable {
        let code: UInt16
        let modifiers: NSEvent.ModifierFlags
        let windowNumber: Int
    }

    /// Hands a key pressed in this window to the model while it records the
    /// hotkey. True when the key goes no further.
    private func consume(_ key: Key) -> Bool {
        guard let window, key.windowNumber == window.windowNumber else { return false }
        return model.settings.recordHotKey(keyCode: key.code, modifiers: key.modifiers)
    }

    public func windowWillClose(_ notification: Notification) {
        model.settings.cancelRecordingHotKey()
        if let keyMonitor {
            NSEvent.removeMonitor(keyMonitor)
            self.keyMonitor = nil
        }
        self.window = nil
        onClose()
    }
}
