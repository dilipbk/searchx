import AppKit
import Combine
import SwiftUI

/// The borderless floating panel the search window lives in.
///
/// Created once at launch and kept hidden, so showing it is instant. It floats
/// over other windows on every Space, full-screen apps included, takes the
/// keyboard without activating Ferrolight, and hides on Esc or as soon as it
/// stops being the key window.
@MainActor
public final class SearchPanel: NSPanel {
    private let model: SearchModel
    private var resultChanges: AnyCancellable?
    /// Whether a click began on the answer drawn in the search field.
    private var isPressingInlineAnswer = false

    /// Called each time the panel is shown, after it is ordered front.
    public var onShow: () -> Void = {}
    /// Called each time the panel is hidden.
    public var onHide: () -> Void = {}

    /// Creates a hidden panel showing `model`, with icons from `icons` and paths
    /// inside `home` written from `~`.
    public init(model: SearchModel, icons: IconProvider, home: String = NSHomeDirectory()) {
        self.model = model
        let hosting = NSHostingView(
            rootView: SearchView(model: model, icons: icons, home: home))
        // The panel sets its own size from the number of rows, keeping its top edge
        // where it is; the hosting view must not resize the window from below.
        hosting.sizingOptions = []
        super.init(
            contentRect: NSRect(
                origin: .zero,
                size: NSSize(
                    width: SearchView.width,
                    height: SearchView.height(resultCount: 0, showsNoMatches: false))),
            styleMask: [.borderless, .nonactivatingPanel],
            backing: .buffered,
            defer: true
        )
        isFloatingPanel = true
        level = .floating
        hidesOnDeactivate = false
        isReleasedWhenClosed = false
        isOpaque = false
        backgroundColor = .clear
        hasShadow = true
        isMovableByWindowBackground = false
        animationBehavior = .none
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        contentView = hosting

        resultChanges = model.$results.sink { [weak self] results in
            guard let self else { return }
            // Published before the change lands; the Query is already set.
            let query = self.model.query
            let showsNoMatches =
                results.isEmpty && !query.trimmingCharacters(in: .whitespaces).isEmpty
            // An answer drawn in the field takes no row.
            let rows = SearchView.listedRows(results, query: query).count
            self.fitHeight(SearchView.height(resultCount: rows, showsNoMatches: showsNoMatches))
        }
    }

    // A borderless panel cannot become key unless it says so, and the search
    // window needs the keyboard.
    override public var canBecomeKey: Bool { true }

    /// Shows the panel on the screen the pointer is on, horizontally centred and
    /// in the upper third, with the Query field focused and any Query selected,
    /// so typing replaces it; or, without `selectingQuery`, with the caret after
    /// it, so typing adds to it.
    public func show(selectingQuery: Bool = true) {
        placeOnPointerScreen()
        makeKeyAndOrderFront(nil)
        focusQueryField(selectingQuery: selectingQuery)
        onShow()
    }

    public func hide() {
        let wasVisible = isVisible
        orderOut(nil)
        if wasVisible { onHide() }
    }

    /// Shows the panel if it is hidden, and hides it if it is showing.
    public func toggle() {
        if isVisible { hide() } else { show() }
    }

    // Esc when the field is not the first responder.
    override public func cancelOperation(_ sender: Any?) {
        model.cancel()
    }

    /// The action of the undo and redo shortcuts, as an Edit menu sends them.
    static let undoAction = Selector(("undo:"))
    static let redoAction = Selector(("redo:"))

    /// The standard text action a key equivalent stands for in the search
    /// field: Command-A selects all, Command-C copies, Command-X cuts,
    /// Command-V pastes, Command-Z undoes and Shift-Command-Z redoes. Nil for
    /// any other key.
    static func textAction(for event: NSEvent) -> Selector? {
        guard event.type == .keyDown, let key = event.charactersIgnoringModifiers?.lowercased()
        else { return nil }
        let modifiers = event.modifierFlags.intersection([.command, .shift, .option, .control])
        if modifiers == [.command, .shift] {
            return key == "z" ? redoAction : nil
        }
        guard modifiers == .command else { return nil }
        switch key {
        case "a": return #selector(NSText.selectAll(_:))
        case "c": return #selector(NSText.copy(_:))
        case "x": return #selector(NSText.cut(_:))
        case "v": return #selector(NSText.paste(_:))
        case "z": return undoAction
        default: return nil
        }
    }

    /// What a key equivalent does to the selected clipboard entry.
    enum ClipboardKey: Equatable {
        /// Command-P: pins it, or unpins it.
        case pin
        /// Command-Delete: deletes it.
        case delete
    }

    /// The clipboard action a key equivalent stands for: Command-P pins and
    /// Command-Delete deletes. Nil for any other key.
    static func clipboardKey(for event: NSEvent) -> ClipboardKey? {
        guard event.type == .keyDown, let key = event.charactersIgnoringModifiers?.lowercased()
        else { return nil }
        let modifiers = event.modifierFlags.intersection([.command, .shift, .option, .control])
        guard modifiers == .command else { return nil }
        switch key {
        case "p": return .pin
        // The Delete key, which deletes backwards, types DEL.
        case "\u{7F}": return .delete
        default: return nil
        }
    }

    /// What a key equivalent does about why the Results are ranked as they are.
    enum RankingKey: Equatable {
        /// Command-I: shows or hides why each app, file and folder is where it is.
        case toggleWhy
        /// Shift-Command-Delete: forgets the Pick that puts the selected Result
        /// first for this Query.
        case forgetPick
    }

    /// The ranking action a key equivalent stands for: Command-I shows or
    /// hides why, and Shift-Command-Delete forgets a Pick. Nil for any other key.
    static func rankingKey(for event: NSEvent) -> RankingKey? {
        guard event.type == .keyDown, let key = event.charactersIgnoringModifiers?.lowercased()
        else { return nil }
        let modifiers = event.modifierFlags.intersection([.command, .shift, .option, .control])
        if modifiers == .command, key == "i" { return .toggleWhy }
        // The Delete key, which deletes backwards, types DEL.
        if modifiers == [.command, .shift], key == "\u{7F}" { return .forgetPick }
        return nil
    }

    // Ferrolight has no Edit menu, whose key equivalents would otherwise send
    // the text actions, so the panel sends them to the search field itself.
    // Command-C copies the field's selected text, never the selected Result.
    // Command-P and Command-Delete pin and delete a selected clipboard entry;
    // with anything else selected, Command-Delete deletes the Query back to its
    // start, as in any text field. Command-I shows or hides why each Result is
    // where it is, and Shift-Command-Delete forgets the selected Result's Pick.
    override public func performKeyEquivalent(with event: NSEvent) -> Bool {
        if let key = Self.rankingKey(for: event) {
            if key == .toggleWhy {
                model.toggleWhy()
                return true
            }
            if model.forgetPickOfSelection() { return true }
        }
        if let key = Self.clipboardKey(for: event) {
            let done =
                key == .pin ? model.togglePinOfSelection() : model.deleteSelection()
            if done { return true }
        }
        if let action = Self.textAction(for: event), performTextAction(action) {
            return true
        }
        return super.performKeyEquivalent(with: event)
    }

    /// Sends `action` to the field editor of the search field being edited,
    /// and on along the responder chain; false if no field is being edited.
    private func performTextAction(_ action: Selector) -> Bool {
        guard let editor = firstResponder as? NSTextView, editor.isFieldEditor else {
            return false
        }
        var performed = editor.tryToPerform(action, with: self)
        if !performed {
            performed = undoOrRedo(action, in: editor)
        }
        // Undoing changes the field's text without telling the field's
        // delegate, so the model is given the Query the field now holds.
        if performed, model.query != editor.string {
            model.query = editor.string
        }
        return performed
    }

    /// Undoes or redoes in `editor` through its undo manager, for when nothing
    /// along the responder chain took undo: or redo:; false for any other action.
    private func undoOrRedo(_ action: Selector, in editor: NSTextView) -> Bool {
        guard let undoManager = editor.undoManager else { return false }
        switch action {
        case Self.undoAction:
            if undoManager.canUndo { undoManager.undo() }
        case Self.redoAction:
            if undoManager.canRedo { undoManager.redo() }
        default:
            return false
        }
        return true
    }

    // Clicking another window or app hides the panel.
    override public func resignKey() {
        super.resignKey()
        hide()
    }

    // A click on the answer drawn in the search field copies it, as Return
    // does. It is taken here, before the field editor drawn over it would
    // place the caret. Any other click is handled as usual, then the search
    // field keeps the keyboard.
    override public func sendEvent(_ event: NSEvent) {
        switch event.type {
        case .leftMouseDown:
            if queryField?.inlineAnswerContains(windowPoint: event.locationInWindow) == true {
                isPressingInlineAnswer = true
                return
            }
            super.sendEvent(event)
            keepQueryFieldEditing()
        case .leftMouseDragged where isPressingInlineAnswer:
            return
        case .leftMouseUp where isPressingInlineAnswer:
            isPressingInlineAnswer = false
            if queryField?.inlineAnswerContains(windowPoint: event.locationInWindow) == true {
                // The answer in the field is always the first Result.
                model.activate(at: 0)
            }
        default:
            super.sendEvent(event)
        }
    }

    private func fitHeight(_ height: CGFloat) {
        guard frame.height != height else { return }
        let top = frame.maxY
        setFrame(
            NSRect(x: frame.minX, y: top - height, width: SearchView.width, height: height),
            display: isVisible)
        invalidateShadow()
    }

    private func placeOnPointerScreen() {
        let pointer = NSEvent.mouseLocation
        guard
            let screen = NSScreen.screens.first(where: { NSMouseInRect(pointer, $0.frame, false) })
                ?? NSScreen.main ?? NSScreen.screens.first
        else { return }
        let visible = screen.visibleFrame
        let top = visible.maxY - (visible.height * 0.2).rounded()
        setFrameTopLeftPoint(NSPoint(x: (visible.midX - frame.width / 2).rounded(), y: top))
    }

    /// The Query field, once the panel's contents are laid out.
    var queryField: QueryTextField? {
        contentView.flatMap(Self.queryField(in:))
    }

    private func focusQueryField(selectingQuery: Bool) {
        guard let field = queryField else { return }
        // The Query may have been set while the panel was hidden, as "Show
        // calculation history" does, before SwiftUI put it in the field.
        if field.stringValue != model.query {
            field.stringValue = model.query
        }
        makeFirstResponder(field)
        if selectingQuery {
            field.currentEditor()?.selectAll(nil)
        } else {
            let end = (field.stringValue as NSString).length
            field.currentEditor()?.selectedRange = NSRange(location: end, length: 0)
        }
    }

    /// Makes the search field the first responder again, with the caret after
    /// the Query, if a click left it without the keyboard.
    private func keepQueryFieldEditing() {
        guard isVisible, !(firstResponder is NSTextView), let field = queryField else { return }
        makeFirstResponder(field)
        let end = (field.stringValue as NSString).length
        field.currentEditor()?.selectedRange = NSRange(location: end, length: 0)
    }

    private static func queryField(in view: NSView) -> QueryTextField? {
        if let field = view as? QueryTextField { return field }
        for subview in view.subviews {
            if let field = queryField(in: subview) { return field }
        }
        return nil
    }
}
