import AppKit
import SwiftUI

/// The borderless floating panel the search window lives in.
public final class SearchPanel: NSPanel {
    /// Creates a hidden panel hosting `content`, sized to fit it.
    public init(content: SearchView) {
        let hosting = NSHostingView(rootView: content)
        let size = hosting.fittingSize
        super.init(
            contentRect: NSRect(origin: .zero, size: size),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: true
        )
        isFloatingPanel = true
        level = .floating
        hidesOnDeactivate = false
        isOpaque = false
        backgroundColor = .clear
        hasShadow = true
        isMovableByWindowBackground = false
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary]
        contentView = hosting
    }

    // A borderless panel cannot become key unless it says so, and the search
    // window needs the keyboard.
    override public var canBecomeKey: Bool { true }

    // Esc closes the window; for now, with no hotkey to bring it back, that quits.
    override public func cancelOperation(_ sender: Any?) {
        NSApp.terminate(sender)
    }
}
