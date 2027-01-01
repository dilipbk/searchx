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
    /// Loads what the Preview shows, while the panel is showing.
    let preview: PreviewLoader
    /// Where the pointer is over the panel, for Flick's eyes in a Tip.
    let pointer = PanelPointer()
    private var resultChanges: AnyCancellable?
    private var actionListChanges: AnyCancellable?
    private var previewChanges: AnyCancellable?
    /// Whether a click began on the answer drawn in the search field.
    private var isPressingInlineAnswer = false
    /// Whether the press of Command-Z held down undid a delete.
    private var undidDelete = false

    /// Called each time the panel is about to be shown, before it is ordered
    /// front and its Query selected.
    public var onWillShow: () -> Void = {}
    /// Called each time the panel is shown, after it is ordered front.
    public var onShow: () -> Void = {}
    /// Called each time the panel is hidden.
    public var onHide: () -> Void = {}
    /// Runs each change to the panel's size. `--measure` replaces it to time
    /// them; otherwise it just runs the change.
    var resizing: (_ resize: () -> Void) -> Void = { $0() }

    /// Creates a hidden panel showing `model`, with icons from `icons` and paths
    /// inside `home` written from `~`.
    public init(model: SearchModel, icons: IconProvider, home: String = NSHomeDirectory()) {
        self.model = model
        preview = PreviewLoader(model: model)
        let hosting = NSHostingView(
            rootView: SearchView(
                model: model, icons: icons, home: home, preview: preview, pointer: pointer))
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
        // The window's shadow draws a dark hairline round the glass's edge.
        hasShadow = false
        isMovableByWindowBackground = false
        animationBehavior = .none
        collectionBehavior = [.canJoinAllSpaces, .fullScreenAuxiliary, .ignoresCycle]
        contentView = Self.roundCut(holding: Self.glass(holding: hosting))
        if let contentView { pointer.watch(contentView) }

        // Each is published before the change lands; the Query is already set.
        resultChanges = model.$results.sink { [weak self] in self?.fit(results: $0) }
        // Each search closes the list Command-K opened, before its Results land;
        // closing a list that was not open changes nothing, and taking it as a
        // change would size the panel for the old Results and the new Query.
        actionListChanges = model.$actionList
            .removeDuplicates(by: { $0 == nil && $1 == nil })
            .sink { [weak self] in self?.fit(actionList: .some($0)) }
        previewChanges = model.$showsPreview.sink { [weak self] in self?.fit(showsPreview: $0) }
    }

    /// The Liquid Glass the panel is made of (ADR 0010), holding `content`
    /// over a veil that keeps its text readable over a bright wallpaper:
    /// regular and untinted, so the person's own choice of clear or tinted
    /// glass applies.
    static func glass(holding content: NSView) -> NSGlassEffectView {
        let glass = NSGlassEffectView()
        glass.style = .regular
        glass.cornerRadius = SearchView.cornerRadius
        glass.contentView = LegibilityVeil(holding: content)
        return glass
    }

    /// A view cut to the glass's round corners, filled by `glass`.
    ///
    /// Bare glass as a borderless window's content view leaves the window
    /// square: macOS shades the corners outside the glass and shadows the
    /// square outline. Cut round, the window is transparent outside the
    /// corners.
    static func roundCut(holding glass: NSGlassEffectView) -> NSView {
        let cut = NSView()
        cut.wantsLayer = true
        cut.layer?.cornerRadius = SearchView.cornerRadius
        cut.layer?.cornerCurve = .continuous
        cut.layer?.masksToBounds = true
        glass.frame = cut.bounds
        glass.autoresizingMask = [.width, .height]
        cut.addSubview(glass)
        return cut
    }

    /// The glass the panel is made of.
    var glass: NSGlassEffectView? {
        contentView?.subviews.first as? NSGlassEffectView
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
        preview.begin()
        onShow()
    }

    /// Hides the panel. A Command asking before it runs stops asking, so it
    /// is not still asking when the panel is shown again, the list Command-K
    /// opened closes, the rows stop showing their shortcuts, and what was read
    /// for the Preview is forgotten.
    public func hide() {
        let wasVisible = isVisible
        orderOut(nil)
        pointer.location = nil
        preview.forget()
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
    /// field, and in a field of Settings: Command-A selects all, Command-C copies, Command-X cuts,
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
        /// Command-Y: shows the Preview or hides it, whatever is selected.
        case preview
        /// A key that does one of those at once.
        case action(ResultAction)
    }

    /// Whether the key scrolls a text in the Preview down (Option-Down)
    /// or up (Option-Up); nil for any other key. The arrows alone move the
    /// selection.
    static func scrollsPreview(for event: NSEvent) -> Bool? {
        let modifiers = event.modifierFlags.intersection([.command, .shift, .option, .control])
        guard event.type == .keyDown, modifiers == .option else { return nil }
        switch Int(event.keyCode) {
        case kVK_DownArrow: return true
        case kVK_UpArrow: return false
        default: return nil
        }
    }

    /// What a key equivalent does with the selected Result: Command-K opens
    /// the list of actions, Command-Y shows or hides the Preview of it,
    /// Command-Return reveals it in Finder, Command-W closes an open window,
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
            switch key {
            case "k": return .list
            case "y": return .preview
            case "w": return .action(.closeWindow)
            default: return nil
            }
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
    // learned that put the selected Result where it is. While a deleted clipboard
    // entry can be put back, Command-Z does that. Command-1 to Command-9
    // open the Result on that row, as a click on it does, while the Results are
    // shown. Command-Y shows or hides the Preview. Command-K lists what can be
    // done with the selected Result, Command-W closes the open window selected, and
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
        case .preview?:
            // Once for each press: held down, it would flicker and save each time.
            if !event.isARepeat { model.togglePreview() }
            return true
        case .action(.closeWindow)? where event.isARepeat:
            // Held down, it would close one window after another.
            return true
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
        let textAction = Self.textAction(for: event)
        if textAction == Self.undoAction, undoesDelete(isRepeat: event.isARepeat) {
            return true
        }
        if let textAction, performTextAction(textAction) {
            return true
        }
        return super.performKeyEquivalent(with: event)
    }

    /// Command-Z: whether it undid a delete. A repeat of a press that did is taken
    /// too, so held down it does not go on to undo what was typed.
    private func undoesDelete(isRepeat: Bool) -> Bool {
        if !isRepeat { undidDelete = model.undoDelete() }
        return undidDelete
    }

    /// Sends `action` to the field editor of the search field being edited,
    /// and on along the responder chain; false if no field is being edited.
    private func performTextAction(_ action: Selector) -> Bool {
        guard let editor = firstResponder as? NSTextView, editor.isFieldEditor else {
            return false
        }
        let performed = Self.perform(action, in: editor)
        // Undoing changes the field's text without telling the field's
        // delegate, so the model is given the text the field now holds.
        if performed, model.fieldText != editor.string {
            model.edit(fieldText: editor.string)
        }
        return performed
    }

    /// Does what `textAction` gave for a key in `editor`, a field's; false if
    /// nothing took it.
    static func perform(_ action: Selector, in editor: NSTextView) -> Bool {
        editor.tryToPerform(action, with: editor.window) || undoOrRedo(action, in: editor)
    }

    /// Undoes or redoes in `editor` through its undo manager, for when nothing
    /// along the responder chain took undo: or redo:; false for any other action.
    private static func undoOrRedo(_ action: Selector, in editor: NSTextView) -> Bool {
        guard let undoManager = editor.undoManager else { return false }
        switch action {
        case undoAction:
            if undoManager.canUndo { undoManager.undo() }
        case redoAction:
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
        case .keyDown:
            if let down = Self.scrollsPreview(for: event),
                (firstResponder as? NSTextView)?.hasMarkedText() != true,
                preview.scroll(down: down)
            {
                return
            }
            super.sendEvent(event)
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

    /// Sizes the panel to what the model shows, with what is about to change
    /// given, keeping its top edge and its middle where they are.
    private func fit(
        results: [SearchResult]? = nil, actionList: ActionList?? = nil, showsPreview: Bool? = nil
    ) {
        let showsPreview = showsPreview ?? model.showsPreview
        let widths = SearchView.widths(showsPreview: showsPreview, widest: model.widestPanel)
        let size = NSSize(
            width: widths.results + widths.preview,
            height: SearchView.height(
                results: results ?? model.results, query: model.query,
                correction: model.correction, actionList: actionList ?? model.actionList,
                showsPreview: showsPreview, isReading: model.isReadingWindows))
        guard frame.size != size else { return }
        resizing {
            let left = frame.minX + ((frame.width - size.width) / 2).rounded()
            setFrame(
                NSRect(
                    x: left, y: frame.maxY - size.height, width: size.width, height: size.height),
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
        if model.widestPanel != visible.width {
            model.widestPanel = visible.width
            fit()
        }
        let top = visible.maxY - (visible.height * CGFloat(Tokens.Panel.topFraction)).rounded()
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
