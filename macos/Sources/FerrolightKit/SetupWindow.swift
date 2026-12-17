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
    private let icon: NSImage

    /// Setup over `model`, welcoming with `icon`, the app's own.
    public init(
        model: SetupModel, icon: NSImage = NSApplication.shared.applicationIconImage
    ) {
        self.model = model
        self.icon = icon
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
        let view = SetupView(model: model, icon: icon, close: { [weak self] in self?.close() })
        let hosting = NSHostingController(rootView: view)
        // Sized here: SwiftUI would sometimes add the title bar's height.
        hosting.sizingOptions = []
        let window = ControlsWindow(contentViewController: hosting)
        window.title = "Set Up Ferrolight"
        // The page runs to the top, under a title bar that only closes it.
        window.styleMask = [.titled, .closable, .fullSizeContentView]
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        window.isMovableByWindowBackground = true
        window.setContentSize(SetupView.size)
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
