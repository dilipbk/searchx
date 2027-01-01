import AppKit
import Carbon.HIToolbox

/// The window of Setup, Settings or the update check. Command-W closes it, as
/// the app has no menu bar of its own to do that, and for the same reason it
/// takes the text shortcuts, such as Command-V. Tab always finds a control, from
/// a text of many lines too.
class ControlsWindow: NSWindow {
    /// Whether Escape closes the window, as one that only tells something.
    var closesOnEscape = false

    // macOS 26 keeps the order of Tab from before a control appeared or moved,
    // as when a choice brings up a menu under it, so it is made anew each time.
    override func sendEvent(_ event: NSEvent) {
        if event.type == .keyDown, Int(event.keyCode) == kVK_Tab { recalculateKeyViewLoop() }
        KeyboardFocus.shared.saw(event)
        if event.type != .keyDown || !leavesTextArea(event) { super.sendEvent(event) }
    }

    /// Does what Tab and Escape do in every other control from a text of many lines
    /// too, which would take them to itself. Option-Tab still types a tab there.
    private func leavesTextArea(_ event: NSEvent) -> Bool {
        guard let text = firstResponder as? NSTextView, !text.isFieldEditor,
            !text.hasMarkedText(), !event.modifierFlags.contains(.option)
        else { return false }
        switch Int(event.keyCode) {
        case kVK_Escape: return performKeyEquivalent(with: event)
        case kVK_Tab where event.modifierFlags.contains(.shift): selectPreviousKeyView(nil)
        case kVK_Tab: selectNextKeyView(nil)
        default: return false
        }
        return true
    }

    /// A text of many lines stays as it is typed: macOS would otherwise make curly
    /// quotes and dashes of those in a command, and correct what is no word.
    override func makeFirstResponder(_ responder: NSResponder?) -> Bool {
        let made = super.makeFirstResponder(responder)
        if let text = firstResponder as? NSTextView, !text.isFieldEditor {
            text.isAutomaticQuoteSubstitutionEnabled = false
            text.isAutomaticDashSubstitutionEnabled = false
            text.isAutomaticTextReplacementEnabled = false
            text.isAutomaticSpellingCorrectionEnabled = false
        }
        return made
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
        if let editor = firstResponder as? NSTextView,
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
