import AppKit
import Carbon.HIToolbox

/// The window of Setup, Settings or the update check. Command-W closes it, as
/// the app has no menu bar of its own to do that, and for the same reason it
/// takes the text shortcuts, such as Command-V. Tab always finds a control.
class ControlsWindow: NSWindow {
    /// Whether Escape closes the window, as one that only tells something.
    var closesOnEscape = false

    // macOS 26 keeps the order of Tab from before a control appeared or moved,
    // as when a choice brings up a menu under it, so it is made anew each time.
    override func sendEvent(_ event: NSEvent) {
        if event.type == .keyDown, Int(event.keyCode) == kVK_Tab { recalculateKeyViewLoop() }
        KeyboardFocus.shared.saw(event)
        super.sendEvent(event)
    }

    // Opened, or back at the front: no focus ring until a key moves the focus.
    override func becomeKey() {
        KeyboardFocus.shared.windowBecameKey()
        super.becomeKey()
    }

    /// A key no control took. With nothing focused, as after a click beside the
    /// controls, AppKit's Tab reaches none of SwiftUI's, so it starts here.
    override func keyDown(with event: NSEvent) {
        if closesOnEscape, Int(event.keyCode) == kVK_Escape { return performClose(nil) }
        let isTab = Int(event.keyCode) == kVK_Tab && firstResponder === self
        let backwards = event.modifierFlags.contains(.shift)
        let end = backwards ? contentView?.previousValidKeyView : contentView?.nextValidKeyView
        guard isTab, let end, makeFirstResponder(end) else {
            return super.keyDown(with: event)
        }
    }

    override func performKeyEquivalent(with event: NSEvent) -> Bool {
        if super.performKeyEquivalent(with: event) { return true }
        if let editor = firstResponder as? NSTextView, editor.isFieldEditor,
            let action = SearchPanel.textAction(for: event)
        {
            return SearchPanel.perform(action, in: editor)
        }
        let held = event.modifierFlags.intersection(.deviceIndependentFlagsMask)
        guard held.subtracting(.capsLock) == .command, event.charactersIgnoringModifiers == "w"
        else { return false }
        performClose(nil)
        return true
    }
}
