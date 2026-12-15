import AppKit
import Carbon.HIToolbox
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
    private var actionListChanges: AnyCancellable?
    /// Whether a click began on the answer drawn in the search field.
    private var isPressingInlineAnswer = false

    /// Called each time the panel is about to be shown, before it is ordered
    /// front and its Query selected.
    public var onWillShow: () -> Void = {}
    /// Called each time the panel is shown, after it is ordered front.
    public var onShow: () -> Void = {}
    /// Called each time the panel is hidden.
    public var onHide: () -> Void = {}
    /// Runs each change to the panel's height. `--measure` replaces it to time
    /// them; otherwise it just runs the change.
    var resizing: (_ resize: () -> Void) -> Void = { $0() }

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
                size: Self.windowSize(
                    forGlassHeight: SearchView.height(resultCount: 0, showsNoMatches: false))),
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
        // The window's shadow draws a dark hairline round the glass's edge;
        // the glass casts a shadow of its own into the margin round it.
        hasShadow = false
        isMovableByWindowBackground = false
        animationBehavior = .none
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        contentView = Self.margin(around: Self.glass(holding: hosting))

        // Each is published before the change lands; the Query is already set.
        resultChanges = model.$results.sink { [weak self] results in
            guard let self else { return }
            self.fitHeight(
                SearchView.height(
                    results: results, query: self.model.query,
                    correction: self.model.correction, actionList: self.model.actionList))
        }
        // Each search closes the list Command-K opened, before its Results land;
        // closing a list that was not open changes nothing, and taking it as a
        // change would size the panel for the old Results and the new Query.
        actionListChanges = model.$actionList
            .removeDuplicates(by: { $0 == nil && $1 == nil })
            .sink { [weak self] list in
                guard let self else { return }
                self.fitHeight(
                    SearchView.height(
                        results: self.model.results, query: self.model.query,
                        correction: self.model.correction, actionList: list))
            }
    }

    /// The Liquid Glass the panel is made of (ADR 0010), holding `content`:
    /// regular and untinted, so the person's own choice of clear or tinted
    /// glass applies.
    static func glass(holding content: NSView) -> NSGlassEffectView {
        let glass = NSGlassEffectView()
        glass.style = .regular
        glass.cornerRadius = SearchView.cornerRadius
        glass.contentView = content
        return glass
    }

    /// The clear space on each side of the glass, inside the window.
    ///
    /// Glass draws its rim and its shadow just outside its own edge. A window
    /// the size of the glass cuts them off: the shadow showed only in the
    /// window's square corners, and cut round, the glass had no rim or
    /// shadow at all and looked faint. With room round it, the glass looks as
    /// the system's own glass does.
    static let glassMargin: CGFloat = 32

    /// The size of the window that holds glass `height` tall.
    static func windowSize(forGlassHeight height: CGFloat) -> NSSize {
        NSSize(width: SearchView.width + 2 * glassMargin, height: height + 2 * glassMargin)
    }

    /// A clear view holding `glass` with `glassMargin` on every side, the
    /// glass following the view's size. Nothing clips the glass.
    static func margin(around glass: NSGlassEffectView) -> NSView {
        let size = windowSize(forGlassHeight: SearchView.height(resultCount: 0, showsNoMatches: false))
        let view = NSView(frame: NSRect(origin: .zero, size: size))
        glass.frame = view.bounds.insetBy(dx: glassMargin, dy: glassMargin)
        glass.autoresizingMask = [.width, .height]
        view.addSubview(glass)
        return view
    }

    /// The glass the panel is made of.
    var glass: NSGlassEffectView? {
        contentView?.subviews.first as? NSGlassEffectView
    }

    /// Where the glass is, in screen coordinates.
    var glassFrame: NSRect {
        frame.insetBy(dx: Self.glassMargin, dy: Self.glassMargin)
    }

    // A borderless panel cannot become key unless it says so, and the search
    // window needs the keyboard.
    override public var canBecomeKey: Bool { true }

    /// The search field's own editor, with no text checking.
    private lazy var queryFieldEditor = QueryFieldEditor()

    // The search field is edited by an editor of its own that checks nothing
    // as it is typed into; anything else gets the window's.
    override public func fieldEditor(_ createFlag: Bool, for object: Any?) -> NSText? {
        if object is QueryTextField { return queryFieldEditor }
        return super.fieldEditor(createFlag, for: object)
    }

    /// Shows the panel on the screen the pointer is on, horizontally centred and
    /// in the upper third, with the Query field focused and any Query selected,
    /// so typing replaces it; or, without `selectingQuery`, with the caret after
    /// it, so typing adds to it.
    public func show(selectingQuery: Bool = true) {
        onWillShow()
        // Command may already be held, or let go while the panel was hidden.
        model.showsRowShortcuts = Self.showsRowShortcuts(NSEvent.modifierFlags)
        placeOnPointerScreen()
        makeKeyAndOrderFront(nil)
        focusQueryField(selectingQuery: selectingQuery)
        onShow()
    }

    /// Hides the panel. A Command asking before it runs stops asking, so it
    /// is not still asking when the panel is shown again, the list Command-K
    /// opened closes, and the rows stop showing their shortcuts.
    public func hide() {
        let wasVisible = isVisible
        orderOut(nil)
        model.cancelConfirmation()
        model.closeActions()
        model.showsRowShortcuts = false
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

    /// Whether a key equivalent is Shift-Command-Delete, which forgets what
    /// was learned that put the selected Result where it is.
    static func isForgetKey(_ event: NSEvent) -> Bool {
        guard event.type == .keyDown, let key = event.charactersIgnoringModifiers
        else { return false }
        let modifiers = event.modifierFlags.intersection([.command, .shift, .option, .control])
        // The Delete key, which deletes backwards, types DEL.
        return modifiers == [.command, .shift] && key == "\u{7F}"
    }

    /// The top row's digit keys, 1 to 9, and the keypad's.
    private static let digitKeys: [Int: Int] = [
        kVK_ANSI_1: 1, kVK_ANSI_2: 2, kVK_ANSI_3: 3, kVK_ANSI_4: 4, kVK_ANSI_5: 5,
        kVK_ANSI_6: 6, kVK_ANSI_7: 7, kVK_ANSI_8: 8, kVK_ANSI_9: 9,
        kVK_ANSI_Keypad1: 1, kVK_ANSI_Keypad2: 2, kVK_ANSI_Keypad3: 3, kVK_ANSI_Keypad4: 4,
        kVK_ANSI_Keypad5: 5, kVK_ANSI_Keypad6: 6, kVK_ANSI_Keypad7: 7, kVK_ANSI_Keypad8: 8,
        kVK_ANSI_Keypad9: 9,
    ]

    /// The row, 1 to 9, that a key equivalent opens: Command and a digit key.
    /// The key is found by where it is, not by what it types, so Command-1 is
    /// the same key on every keyboard layout, French included, where it types
    /// "&". Nil for any other key.
    static func rowNumber(for event: NSEvent) -> Int? {
        guard event.type == .keyDown else { return nil }
        let modifiers = event.modifierFlags.intersection([.command, .shift, .option, .control])
        guard modifiers == .command else { return nil }
        return digitKeys[Int(event.keyCode)]
    }

    /// Whether the rows show their shortcuts with `modifiers` held: Command
    /// alone, as Command and a digit opens a row.
    static func showsRowShortcuts(_ modifiers: NSEvent.ModifierFlags) -> Bool {
        modifiers.intersection([.command, .shift, .option, .control]) == .command
    }

    /// What a key equivalent does with the selected Result.
    enum ActionKey: Equatable {
        /// Command-K: opens the list of what can be done with it, or closes it.
        case list
        /// A key that does one of those at once.
        case action(ResultAction)
    }

    /// What a key equivalent does with the selected Result: Command-K opens
    /// the list of actions, Command-Return reveals it in Finder,
    /// Option-Command-C copies its path and Shift-Command-C its name. Nil for
    /// any other key.
    static func actionKey(for event: NSEvent) -> ActionKey? {
        guard event.type == .keyDown else { return nil }
        let modifiers = event.modifierFlags.intersection([.command, .shift, .option, .control])
        let key = event.charactersIgnoringModifiers?.lowercased()
        let code = Int(event.keyCode)
        if modifiers == .command {
            if code == kVK_Return || code == kVK_ANSI_KeypadEnter {
                return .action(.revealInFinder)
            }
            return key == "k" ? .list : nil
        }
        if modifiers == [.command, .option] {
            return key == "c" ? .action(.copyPath) : nil
        }
        if modifiers == [.command, .shift] {
            return key == "c" ? .action(.copyName) : nil
        }
        return nil
    }

    // Ferrolight has no Edit menu, whose key equivalents would otherwise send
    // the text actions, so the panel sends them to the search field itself.
    // Command-C copies the field's selected text, never the selected Result.
    // Command-P and Command-Delete pin and delete a selected clipboard entry;
    // with anything else selected, Command-Delete deletes the Query back to its
    // start, as in any text field. Shift-Command-Delete forgets what was
    // learned that put the selected Result where it is. Command-1 to Command-9
    // open the Result on that row, as a click on it does, while the Results are
    // shown. Command-K lists what can be done with the selected Result, and
    // Command-Return, Option-Command-C and Shift-Command-C do some of it at once.
    override public func performKeyEquivalent(with event: NSEvent) -> Bool {
        if model.actionList == nil, let row = Self.rowNumber(for: event),
            let index = SearchView.resultIndex(
                ofRow: row, in: model.results, query: model.query)
        {
            model.activate(at: index)
            return true
        }
        switch Self.actionKey(for: event) {
        case .list?:
            if model.toggleActions() { return true }
        case .action(let action)?:
            if model.perform(action) { return true }
        case nil:
            break
        }
        if Self.isForgetKey(event), model.forgetSelection() {
            return true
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
        // delegate, so the model is given the text the field now holds.
        if performed, model.fieldText != editor.string {
            model.edit(fieldText: editor.string)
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
    // field keeps the keyboard. Holding Command alone shows the rows'
    // shortcuts, whichever view has the keyboard.
    override public func sendEvent(_ event: NSEvent) {
        switch event.type {
        case .flagsChanged:
            let shows = Self.showsRowShortcuts(event.modifierFlags)
            if model.showsRowShortcuts != shows { model.showsRowShortcuts = shows }
            super.sendEvent(event)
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

    /// Makes the glass `height` tall, keeping its top edge where it is.
    private func fitHeight(_ height: CGFloat) {
        let size = Self.windowSize(forGlassHeight: height)
        guard frame.height != size.height else { return }
        resizing {
            let top = frame.maxY
            setFrame(
                NSRect(x: frame.minX, y: top - size.height, width: size.width, height: size.height),
                display: isVisible)
        }
        // The resize lays the contents out there and then, while the change
        // that asked for it has not landed yet: the model announces each
        // change before making it. Told again, SwiftUI draws the change itself
        // once it has landed, before the frame is drawn.
        model.objectWillChange.send()
    }

    private func placeOnPointerScreen() {
        let pointer = NSEvent.mouseLocation
        guard
            let screen = NSScreen.screens.first(where: { NSMouseInRect(pointer, $0.frame, false) })
                ?? NSScreen.main ?? NSScreen.screens.first
        else { return }
        let visible = screen.visibleFrame
        // The glass's top edge, not the window's, sits a fifth of the way down.
        let top = visible.maxY - (visible.height * 0.2).rounded() + Self.glassMargin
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
        if field.stringValue != model.fieldText {
            field.stringValue = model.fieldText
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

/// The editor the Query is typed in. A launcher's search box needs no
/// spelling or grammar checking, no substitutions, completion, predictions,
/// link or data detection, maths completion or Writing Tools: each would only
/// cost time on every keystroke, or change what was typed.
final class QueryFieldEditor: NSTextView {
    convenience init() {
        self.init(frame: .zero)
        isFieldEditor = true
        isContinuousSpellCheckingEnabled = false
        isGrammarCheckingEnabled = false
        isAutomaticSpellingCorrectionEnabled = false
        isAutomaticQuoteSubstitutionEnabled = false
        isAutomaticDashSubstitutionEnabled = false
        isAutomaticTextReplacementEnabled = false
        isAutomaticTextCompletionEnabled = false
        isAutomaticLinkDetectionEnabled = false
        isAutomaticDataDetectionEnabled = false
        smartInsertDeleteEnabled = false
        enabledTextCheckingTypes = 0
        inlinePredictionType = .no
        mathExpressionCompletionType = .no
        writingToolsBehavior = .none
        insertionPointColor = Heat.color
    }

    // Kept off: the field sets up its editor for each edit, Writing Tools
    // included.
    override var writingToolsBehavior: NSWritingToolsBehavior {
        get { .none }
        set {}
    }
}
