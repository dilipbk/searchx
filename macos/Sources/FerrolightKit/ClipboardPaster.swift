import AppKit
import ApplicationServices

/// Pastes a clipboard entry or a Snippet into the app in front: puts it on the
/// general pasteboard, then presses Command-V for the person.
///
/// The search panel never makes Ferrolight the active app, so once it hides,
/// the app the person was in has the keyboard again and takes the paste.
/// Pressing keys for the person needs the Accessibility permission: the first
/// time it is missing, macOS is asked to show the person where to allow it,
/// and until it is allowed the entry is only put on the pasteboard, for the
/// person to paste. No keystroke is ever posted without the permission.
@MainActor
public final class ClipboardPaster {
    /// How long after the panel hides Command-V is pressed, so the app that was
    /// in front has the keyboard again.
    static let pasteDelay: TimeInterval = 0.05

    /// The UserDefaults key of whether the Accessibility permission was asked
    /// for. Kept in UserDefaults for now; it moves to the settings file when
    /// settings arrive (piece 8).
    nonisolated static let askedForAccessibilityKey = "AskedForAccessibility"

    /// The virtual key code of the V key on an ANSI keyboard (kVK_ANSI_V).
    nonisolated static let vKey: CGKeyCode = 9

    private let core: Core
    /// Called when an entry was put on the pasteboard but not pasted, because
    /// Ferrolight may not press keys for the person.
    public var onCopiedWithoutPasting: () -> Void = {}
    /// Called with what to say when an entry could not be put on the pasteboard.
    public var onFailed: @MainActor (ActionFailure) -> Void = { _ in }
    /// Called when an entry was put on the pasteboard and is being pasted.
    public var onPasted: () -> Void = {}

    public init(core: Core) {
        self.core = core
    }

    /// Puts entry `request.entryID` on the pasteboard, as plain text or with
    /// its formatting, and pastes it if Ferrolight may press keys.
    public func paste(_ request: ClipboardPaste) {
        guard let entry = core.clipboardEntry(request.entryID) else {
            NSLog("Ferrolight could not paste clipboard entry %@: it is gone", "\(request.entryID)")
            onFailed(
                ActionFailure(what: "Couldn't paste it", why: "It is no longer in the clipboard history"))
            return
        }
        paste(Self.items(for: entry.content, keepingFormatting: request.keepsFormatting))
    }

    /// Puts `text`, a Snippet filled in, on the pasteboard, and pastes it if
    /// Ferrolight may press keys.
    public func paste(text: String) {
        paste(Self.items(forSnippet: text))
    }

    private func paste(_ items: [NSPasteboardItem]) {
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        guard pasteboard.writeObjects(items) else {
            NSLog("Ferrolight could not put what it was to paste on the pasteboard")
            onFailed(
                ActionFailure(what: "Couldn't paste it", why: "The clipboard did not take it. Try again"))
            return
        }
        guard Self.mayPressKeys() else {
            onCopiedWithoutPasting()
            return
        }
        DispatchQueue.main.asyncAfter(deadline: .now() + Self.pasteDelay) {
            Self.pressCommandV()
        }
        onPasted()
    }

    /// Whether Ferrolight may press keys for the person. The first time it may
    /// not, macOS is asked to show the person where to allow it, once.
    static func mayPressKeys() -> Bool {
        if AXIsProcessTrusted() { return true }
        asksForAccessibility()
        return false
    }

    /// Has macOS ask the person for the Accessibility permission, the first time
    /// only; false, doing nothing, once it has.
    @discardableResult
    static func asksForAccessibility() -> Bool {
        let defaults = UserDefaults.standard
        guard !defaults.bool(forKey: askedForAccessibilityKey) else { return false }
        defaults.set(true, forKey: askedForAccessibilityKey)
        // kAXTrustedCheckOptionPrompt's value.
        let options = ["AXTrustedCheckOptionPrompt": true] as CFDictionary
        AXIsProcessTrustedWithOptions(options)
        return true
    }

    /// Presses and releases Command-V.
    nonisolated static func pressCommandV() {
        let source = CGEventSource(stateID: .combinedSessionState)
        let down = CGEvent(keyboardEventSource: source, virtualKey: vKey, keyDown: true)
        let up = CGEvent(keyboardEventSource: source, virtualKey: vKey, keyDown: false)
        // Only Command, even while the person still holds Option from Option-Return.
        down?.flags = .maskCommand
        up?.flags = .maskCommand
        down?.post(tap: .cgSessionEventTap)
        up?.post(tap: .cgSessionEventTap)
    }

    /// The pasteboard item the text of a Snippet is written as. It stays out of
    /// Ferrolight's own history, and is marked for others to skip (ADR 0021).
    static func items(forSnippet text: String) -> [NSPasteboardItem] {
        let items = items(for: .text(text), keepingFormatting: false)
        for mark in PasteboardTypes.transientMarks {
            items.first?.setData(Data(), forType: NSPasteboard.PasteboardType(mark))
        }
        return items
    }

    /// The pasteboard items `content` is written as: text, rich text and the
    /// files' paths as plain text; rich text also with its RTF and HTML when
    /// `keepingFormatting`; an image as its bytes in its own format; files also
    /// as file URLs, one item each. The first item carries Ferrolight's own
    /// mark, so the clipboard watcher does not record the entry again.
    static func items(for content: ClipboardContent, keepingFormatting: Bool) -> [NSPasteboardItem] {
        var items: [NSPasteboardItem] = []
        switch content {
        case .text(let text):
            let item = NSPasteboardItem()
            item.setString(text, forType: .string)
            items = [item]
        case .richText(let plain, let html, let rtf):
            let item = NSPasteboardItem()
            item.setString(plain, forType: .string)
            if keepingFormatting {
                if let rtf { item.setData(rtf, forType: .rtf) }
                if let html { item.setData(html, forType: .html) }
            }
            items = [item]
        case .image(let data, let format, _, _):
            let item = NSPasteboardItem()
            item.setData(data, forType: NSPasteboard.PasteboardType(format.typeIdentifier))
            items = [item]
        case .files(let paths):
            items = paths.map { path in
                let item = NSPasteboardItem()
                item.setString(URL(fileURLWithPath: path).absoluteString, forType: .fileURL)
                item.setString(path, forType: .string)
                return item
            }
        }
        items.first?.setData(Data(), forType: NSPasteboard.PasteboardType(PasteboardTypes.ferrolight))
        return items
    }
}
