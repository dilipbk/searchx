import AppKit
import Combine
import Foundation

/// A clipboard entry chosen to be pasted into the app the person was in.
public struct ClipboardPaste: Sendable, Hashable {
    /// The entry's id.
    public let entryID: Int64
    /// Whether to paste it with its original formatting (Option-Return), or as
    /// plain text (Return).
    public let keepsFormatting: Bool

    public init(entryID: Int64, keepsFormatting: Bool) {
        self.entryID = entryID
        self.keepsFormatting = keepsFormatting
    }
}

/// A Tip as the Preview shows it.
public struct ShownTip: Equatable, Sendable {
    public let tip: Tip
    /// Whether it changes in motion, as one the timer brought does: Flick
    /// lowers the old sign and raises the new one. Shown when the panel opens,
    /// or again after a Result was selected, it is there at once.
    public let changesInMotion: Bool
    /// Counts the Tips shown, so the same Tip shown again is told apart.
    public let number: Int
}

/// What the search window shows and what its keys do: the Query, the Results the
/// core returned for it, and which Result is selected.
///
/// It decides nothing about the Results (ADR 0004): it passes the Query to the
/// core and keeps what comes back, in the order it comes back, with any Instant
/// Answer first because the core put it there, and clipboard entries filtered
/// and ordered by the core too. With nothing typed, the core lists the apps,
/// files and folders opened most. Opening one tells the core it was chosen for
/// the Query, and the core learns from that how to rank them next time. A
/// Command is run, and learned about, the same way; one that cannot be undone
/// asks first, in its own row, and runs only when chosen again. Command-K
/// lists, in place of the Results, what else can be done with the selected
/// one, such as revealing it in Finder or opening it with another app.
@MainActor
public final class SearchModel: ObservableObject {
    /// The most Results asked of the core for one Query.
    public static let resultLimit = 50

    /// The Query typed so far, a Scope that narrows it included. Setting it
    /// asks the core and selects the Result it says to; with nothing typed,
    /// none. What names a Scope that has just become one is kept, for Backspace
    /// and Esc to put back.
    @Published public var query: String = "" {
        didSet {
            let before = chip
            scopeIsWritten = false
            search()
            if let scope {
                if before == nil {
                    typedBeforeScope = scope.prefix.trimmingCharacters(in: .whitespaces)
                }
            } else {
                typedBeforeScope = ""
            }
        }
    }

    @Published public private(set) var results: [SearchResult] = []

    /// The position of the selected Result in `results`; nil when there are
    /// none, and with nothing typed until the down arrow or the pointer
    /// selects one, so a panel opened only to look has nothing chosen.
    @Published public private(set) var selectedIndex: Int? {
        didSet {
            keepConfirmationOnlyWhileSelected()
            keepTip()
        }
    }

    /// The Command asking before it runs, such as Restart: chosen once, it is
    /// run only if chosen again while still selected. Nil while none is asking.
    @Published public private(set) var confirming: SearchResult?

    /// What could not be done with the selected Result, said on its row until
    /// something is typed, another is selected, it is chosen again or the panel
    /// is hidden; nil while nothing failed.
    @Published public private(set) var failure: ActionFailure?

    /// The Result last chosen, while it stays selected: the one a failure is about.
    private var chosen: SearchResult?

    /// Called when `failure` was set: the panel is shown again if it was hidden
    /// already, as before a Command is performed.
    public var onFailure: () -> Void = {}

    /// Called with the text of an answer, a path or a name, or the name of a Snippet,
    /// once it was copied, just before the panel is hidden (rulebook, E11).
    public var onCopied: (String) -> Void = { _ in }

    /// Called with an Item to give a Keyword or a hotkey in the settings, just after
    /// the panel is hidden.
    public var onSetKeys: (SearchResult) -> Void = { _ in }

    /// Called when a hotkey pressed in any app has something to show in the panel.
    public var onShow: () -> Void = {}

    /// What an Item's hotkey shows in place of the Query's Results, until something
    /// is typed or the panel is shown anew: a Command asking before it runs, an Item
    /// that could not be opened, or a notice that names one that is gone.
    private var shownByHotKey: SearchResult?
    /// The Result a hotkey opened last, which a failure told later is about.
    private var openedByHotKey: SearchResult?

    /// Called with the address of a Quicklink as the settings have it, to change
    /// it there, just after the panel is hidden.
    public var onEditQuicklink: (String) -> Void = { _ in }

    /// Called with the name of a Snippet to change in the settings, and whether it
    /// is for its Keyword or hotkey, just after the panel is hidden.
    public var onEditSnippet: (_ name: String, _ startingAtKeyword: Bool) -> Void = { _, _ in }

    /// Called with a copied text to make a Snippet of in the settings, just after
    /// the panel is hidden.
    public var onSaveAsSnippet: (String) -> Void = { _ in }

    /// How many clipboard entries deleted can still be put back with Command-Z,
    /// which the field offers while there is one (rulebook, E12): for a few seconds
    /// after each, or until something is typed or the panel is hidden.
    @Published public private(set) var deletedToUndo = 0

    /// Called when a clipboard entry was deleted and can be put back.
    public var onDeleted: () -> Void = {}

    /// Called with what was done with an open window while the panel stays, which
    /// VoiceOver is told: its row only changes or goes.
    public var onWindowDone: (String) -> Void = { _ in }

    /// Calls `end` once after `seconds`, and returns what stops it; replaced by the tests.
    var startUndoTimer: (_ seconds: TimeInterval, _ end: @escaping @MainActor () -> Void) -> () -> Void =
        { seconds, end in
            let timer = Timer(timeInterval: seconds, repeats: false) { _ in
                MainActor.assumeIsolated { end() }
            }
            RunLoop.main.add(timer, forMode: .common)
            return { timer.invalidate() }
        }

    /// Stops the timer that ends the offer to undo a delete; nil while there is none.
    private var stopUndoTimer: (() -> Void)?

    /// Whether each of the first nine rows shows its shortcut, Command-1 to
    /// Command-9: while Command alone is held.
    @Published public var showsRowShortcuts = false

    /// The list Command-K opens in place of the Results, of what can be done
    /// with the selected Result; nil while the Results are shown. The arrows,
    /// Return and Esc work in it while it is open.
    @Published public private(set) var actionList: ActionList? {
        didSet { keepTip() }
    }

    /// Whether the Preview is on: the core keeps it, also after a restart.
    @Published public private(set) var showsPreview: Bool {
        didSet { keepTip() }
    }

    /// The Tip the Preview shows in place of a Result (ADR 0013): while the
    /// panel shows, the Preview is on, a Result is listed as a row and none is
    /// selected; nil otherwise, so that selecting a Result replaces it at once.
    @Published public private(set) var tip: ShownTip?

    /// Whether Flick moves: while a Tip shows on the screen and Reduce Motion
    /// is off. Nothing moves while the panel is hidden.
    @Published public private(set) var tipMoves = false

    /// Whether Reduce Motion is on; replaced by the tests and the screenshots.
    public var reducesMotion: () -> Bool = {
        NSWorkspace.shared.accessibilityDisplayShouldReduceMotion
    }

    /// Starts a repeating timer calling `tick` every `period` seconds, and
    /// returns what stops it; replaced by the tests.
    var startTipTimer: (_ period: TimeInterval, _ tick: @escaping @MainActor () -> Void) -> () -> Void =
        { period, tick in
            let timer = Timer(timeInterval: period, repeats: true) { _ in
                MainActor.assumeIsolated { tick() }
            }
            // A Tip a little late is no matter; the Mac may group the wakeups.
            timer.tolerance = 0.5
            RunLoop.main.add(timer, forMode: .common)
            return { timer.invalidate() }
        }

    /// Whether the panel is on the screen, from `panelShowing` to `panelHidden`.
    private var isOnScreen = false
    /// The Tip last shown since the panel opened, shown again, without a fade,
    /// when nothing is selected again; nil until one is asked for.
    private var tipThisOpening: Tip?
    /// How many Tips have been shown, so that each one shown is told apart.
    private var tipsShown = 0
    /// Stops the timer that brings the next Tip; nil while it is not running.
    private var stopTipTimer: (() -> Void)?

    /// How wide the panel may be on the screen it is on; the panel says.
    @Published public internal(set) var widestPanel: CGFloat = .infinity

    /// The Completion of the Query: the text the core says would finish it as
    /// the first Result's name, drawn in grey after it; Tab types it. Empty
    /// when there is none.
    @Published public private(set) var completion: String = ""

    /// The Correction the core searched for in place of the Query, drawn as
    /// "Showing results for" above the Results; the field keeps what was typed
    /// (ADR 0009). Empty when the Query was searched as typed.
    @Published public private(set) var correction: String = ""

    /// The Scope the core says the Query is narrowed to, once a space ends the
    /// letters that name it; nil while there is none.
    @Published public private(set) var scope: ChosenScope?

    /// Whether the Scope is written out in the search field as typed instead of
    /// shown as its icon: after the panel reopens with the last Query selected,
    /// so that typing replaces all of it, the Scope too. Any change to the
    /// Query ends it.
    @Published public private(set) var scopeIsWritten = false

    /// What was typed before the Scope was entered, which leaving it puts back;
    /// empty when it was not typed, as from the menu.
    private var typedBeforeScope = ""

    /// The Result the core says to select at first.
    private var selectedByCore = 0

    /// The Scope shown as its icon before the search field, if any.
    public var chip: ChosenScope? {
        scopeIsWritten ? nil : scope
    }

    /// What the search field holds: the Query after the Scope shown before
    /// it, or the whole Query when there is none.
    public var fieldText: String {
        guard let chip, query.hasPrefix(chip.prefix) else { return query }
        return String(query.utf8.dropFirst(chip.prefix.utf8.count)) ?? query
    }

    /// How long the Query is kept while the panel is hidden: reopened sooner,
    /// it is still there, selected; reopened later, the panel starts empty.
    public static let keepsQueryFor: TimeInterval = 60

    /// Whether the open windows are being read because the panel was shown, so that the
    /// core has them only as they were before.
    private var awaitsWindows = false
    /// How many times the panel has had them read.
    private var windowReadings = 0
    /// The keys pressed while the open windows are awaited, done once they are listed.
    private var heldKeys: [() -> Void] = []

    /// How many open windows were asked to close and have not answered.
    private var closing = 0
    /// Those that answered that they are still open, in the order they were closed.
    private var stillOpen: [SearchResult] = []

    /// When the panel was last hidden, while it is.
    private var hiddenAt: Date?

    /// Called when the window should go away: after choosing a Result, or on Esc.
    public var onDismiss: () -> Void = {}

    let core: Core
    private let open: (SearchResult) -> Void
    private let copy: (String) -> Void
    private let paste: (ClipboardPaste) -> Void
    private let pasteText: (String) -> Void
    private let clipboardText: () -> String?
    private let run: (SystemCommand) -> Void
    private let reveal: (SearchResult) -> Void
    private let appsToOpen: (SearchResult) -> [OpenWithApp]
    private let openWith: (SearchResult, OpenWithApp) -> Void
    private let hideIfInFront: (SearchResult) -> Bool
    private let windows: WindowActions

    /// A model asking `core` for Results, calling `open` with an app, file,
    /// folder, settings page or web search chosen, `copy` with the text of an
    /// answer chosen or a path or name to copy, `paste` with a clipboard entry
    /// chosen, `pasteText` with the text of a Snippet chosen, `clipboardText` for
    /// the text on the clipboard, only when a Snippet pastes it, `run` with a Command chosen, `reveal` with an app, file or
    /// folder to show in Finder, `appsToOpen` for the apps macOS offers to
    /// open a file or folder with, `openWith` with one to open and the app
    /// chosen for it, and `hideIfInFront` with an app whose hotkey was pressed,
    /// which it hides if that is the app in front, saying whether it was; `windows`
    /// does what is done with an open window.
    public init(
        core: Core, open: @escaping (SearchResult) -> Void, copy: @escaping (String) -> Void,
        paste: @escaping (ClipboardPaste) -> Void = { _ in },
        pasteText: @escaping (String) -> Void = { _ in },
        clipboardText: @escaping () -> String? = { nil },
        run: @escaping (SystemCommand) -> Void = { _ in },
        reveal: @escaping (SearchResult) -> Void = { _ in },
        appsToOpen: @escaping (SearchResult) -> [OpenWithApp] = { _ in [] },
        openWith: @escaping (SearchResult, OpenWithApp) -> Void = { _, _ in },
        hideIfInFront: @escaping (SearchResult) -> Bool = { _ in false },
        windows: WindowActions = WindowActions()
    ) {
        self.core = core
        showsPreview = core.showsPreview
        self.open = open
        self.copy = copy
        self.paste = paste
        self.pasteText = pasteText
        self.clipboardText = clipboardText
        self.run = run
        self.reveal = reveal
        self.appsToOpen = appsToOpen
        self.openWith = openWith
        self.hideIfInFront = hideIfInFront
        self.windows = windows
    }

    /// What was asked to be done with the Result last chosen failed. Said at
    /// once by what does it, the panel stays; said later, once the panel is
    /// hidden, as by a Command, `onFailure` has it shown again. Nothing is said
    /// once that Result is no longer the selected one, nor when `locator` is
    /// given and is not its.
    public func fail(_ failure: ActionFailure, at locator: String? = nil) {
        guard let about = chosen ?? openedByHotKey, locator == nil || locator == about.locator
        else { return }
        if chosen == nil {
            // Its row is not among the Results: it was opened from another app.
            showAlone(about)
            chosen = about
        }
        self.failure = failure
        onFailure()
    }

    /// Does `action` with `result`; false if it failed at once.
    private func does(_ result: SearchResult, _ action: () -> Void) -> Bool {
        chosen = result
        openedByHotKey = nil
        failure = nil
        action()
        return failure == nil
    }

    private func forgetFailure() {
        chosen = nil
        if failure != nil { failure = nil }
    }

    public var selectedResult: SearchResult? {
        selectedIndex.flatMap { results.indices.contains($0) ? results[$0] : nil }
    }

    /// The Result the Preview shows: the selected one, or the one the list
    /// Command-K opened is about. Nil while the Preview has no place, and while
    /// nothing is selected, as with nothing typed: then a Tip shows in its place.
    public var previewedResult: SearchResult? {
        guard hasPreviewPane else { return nil }
        return actionList?.result ?? selectedResult
    }

    /// Whether the Preview has its place beside the Results: while it is on and
    /// a Result is listed as a row (ADR 0012), whether or not one is selected,
    /// so the panel keeps its width.
    public var hasPreviewPane: Bool {
        showsPreview && !SearchView.listedRows(results, query: query).isEmpty
    }

    /// Command-Y, or its entry in the list Command-K opens: shows the Preview,
    /// or hides it, and has the core keep that. Closes the list.
    public func togglePreview() {
        actionList = nil
        core.setShowsPreview(!showsPreview)
        showsPreview = core.showsPreview
    }

    /// Asks the core again for the current Query, as after the apps change or
    /// while the file index fills. The selected Result stays selected wherever
    /// the core now ranks it; if it is gone, the one the core says to select is,
    /// or none with nothing typed.
    public func refresh() {
        let selected = selectedResult
        let found = lookUp()
        let kept = selected.flatMap { selected in
            found.firstIndex { $0.isSame(as: selected) }
        }
        results = found
        selectedIndex = kept ?? firstSelected(in: found)
    }

    /// The search field's text was edited to `text`: the Query becomes the
    /// Scope shown before the field, if any, followed by `text`; or `text` alone,
    /// written Scope and all, when there is none.
    public func edit(fieldText text: String) {
        query = (chip?.prefix ?? "") + text
    }

    /// The position in `results` of the Scope Tab enters: the selected Result if
    /// it is a Scope offered, or else the first Scope offered; nil when none is.
    nonisolated static func scopeForTab(in results: [SearchResult], selectedIndex: Int?) -> Int? {
        if let selectedIndex, results.indices.contains(selectedIndex),
            results[selectedIndex].kind == .scope
        {
            return selectedIndex
        }
        return results.firstIndex { $0.kind == .scope }
    }

    /// Tab: searches only in the Scope offered. Returns false, doing nothing,
    /// when none is, or while the list Command-K opened is shown.
    @discardableResult
    public func enterScope() -> Bool {
        guard actionList == nil,
            let offered = Self.scopeForTab(in: results, selectedIndex: selectedIndex)
        else { return false }
        enter(results[offered])
        return true
    }

    /// Narrows to the Scope `offered`, keeping what was typed for Backspace and
    /// Esc to put back.
    private func enter(_ offered: SearchResult) {
        let typed = query
        query = offered.locator
        typedBeforeScope = typed
    }

    /// Backspace at the start of the search field: leaves the Scope, putting
    /// back what was typed to enter it before the words typed since ("clip
    /// inv"). What began with `/` is put back only when there are no words, as
    /// it only named the Scope. Returns false, doing nothing, outside a Scope.
    @discardableResult
    public func removeScope() -> Bool {
        guard chip != nil else { return false }
        let (typed, words) = (typedBeforeScope, fieldText)
        if words.isEmpty {
            query = typed
        } else if typed.isEmpty || typed.hasPrefix("/") {
            query = words
        } else {
            query = typed + " " + words
        }
        return true
    }

    /// Tab: types the Completion, finishing the Query as the first Result's
    /// name. Returns false, doing nothing, when there is no Completion.
    @discardableResult
    public func acceptCompletion() -> Bool {
        guard !completion.isEmpty else { return false }
        query += completion
        return true
    }

    /// The panel was hidden at `time`.
    public func panelHidden(at time: Date = Date()) {
        hiddenAt = time
        isOnScreen = false
        awaitsWindows = false
        heldKeys = []
        stillOpen = []
        if failure != nil { failure = nil }
        forgetDeleted()
        keepTip()
    }

    /// The panel is about to be shown at `time`. Within `keepsQueryFor` of
    /// being hidden, the Query is kept, its Scope written out so that the whole
    /// Query can be selected and replaced by typing; later, it is cleared, so
    /// the panel opens on what is opened most, with nothing selected, as it
    /// also opens whenever nothing is typed. Whether the Preview is on is read
    /// again: the settings file may have changed.
    public func panelShowing(at time: Date = Date()) {
        if showsPreview != core.showsPreview { showsPreview = core.showsPreview }
        // Each opening goes on to the next Tip.
        isOnScreen = true
        tipThisOpening = nil
        tip = nil
        defer {
            hiddenAt = nil
            keepTip()
            readWindows()
        }
        // Shown to say what failed, it is as it was, however long it was hidden.
        guard let hiddenAt, failure == nil else { return }
        if query.isEmpty || time.timeIntervalSince(hiddenAt) > Self.keepsQueryFor {
            query = ""
        } else if scope != nil {
            scopeIsWritten = true
        }
    }

    /// The down arrow: selects the next Result, staying on the last, or the
    /// first while none is selected; or, while the list Command-K opened is
    /// shown, its next entry.
    public func selectNext() {
        if holds({ [weak self] in self?.selectNext() }) { return }
        if let list = actionList {
            selectEntry(at: list.selectedIndex + 1)
            return
        }
        guard !results.isEmpty else { return }
        selectedIndex = selectedIndex.map { min($0 + 1, results.count - 1) } ?? 0
    }

    /// The up arrow: selects the previous Result, staying on the first, and
    /// selecting none while none is selected; or, while the list Command-K
    /// opened is shown, its previous entry.
    public func selectPrevious() {
        if holds({ [weak self] in self?.selectPrevious() }) { return }
        if let list = actionList {
            selectEntry(at: list.selectedIndex - 1)
            return
        }
        guard let index = selectedIndex else { return }
        selectedIndex = max(index - 1, 0)
    }

    /// The pointer moved onto the Result at `index`: selects it. A position
    /// before the first or past the last selects the first or the last. Does
    /// nothing without Results.
    public func select(at index: Int) {
        guard !results.isEmpty else { return }
        let clamped = min(max(index, 0), results.count - 1)
        if selectedIndex != clamped {
            selectedIndex = clamped
        }
    }

    /// Enter: opens the selected app, file or folder, after telling the core it
    /// was chosen for the Query, or copies the selected answer's text and has
    /// the core record the calculation, so `=` recalls it; then asks to be
    /// dismissed. On a Command, tells the core it was chosen, asks to be
    /// dismissed, then runs it; one that asks first (Restart, Shut Down and
    /// Empty Trash) only asks, and runs on the next Enter while it is still
    /// selected. On the web search, opens its address, learning nothing, and
    /// asks to be dismissed. On an open window, brings it to the front, learning
    /// nothing (ADR 0022). On a Quicklink that waits for its words, puts its
    /// Keyword in the field. On a Scope offered, enters it, as Tab does. On a
    /// clipboard entry, asks to be dismissed
    /// first, so the app the person was in is in front again, then asks for the
    /// entry to be pasted there: as plain text, or with its original formatting
    /// when `keepingFormatting` (Option-Enter). On a Snippet, fills it in, or says
    /// on its row why that cannot be, and then does the same. Does nothing when nothing is
    /// selected, nor for a notice that cannot be chosen, such as the one `=`
    /// shows while no calculation is kept. What fails at once keeps the panel,
    /// says so on its row (`failure`) and is not recorded. While the list
    /// Command-K opened is shown, chooses its selected entry instead.
    public func openSelection(keepingFormatting: Bool = false) {
        if holds({ [weak self] in self?.openSelection(keepingFormatting: keepingFormatting) }) {
            return
        }
        if let list = actionList {
            chooseEntry(at: list.selectedIndex)
            return
        }
        guard let result = selectedResult, result.isChoosable else { return }
        switch result.kind {
        case .answer:
            guard does(result, { copy(result.copied) }) else { return }
            core.recordCalculation(query: result.locator, answer: result.copied)
            onCopied(result.copied)
            onDismiss()
        case .clipboard:
            guard let entry = result.clipboard else { return }
            onDismiss()
            _ = does(result) {
                paste(ClipboardPaste(entryID: entry.entryID, keepsFormatting: keepingFormatting))
            }
        case .snippet:
            _ = does(result) { pasteSnippet(result, query: query) }
        case .quicklink where result.fill != nil:
            // Told first: the Query it was chosen for is replaced. The panel stays.
            core.recordPick(query: query, result: result)
            query = result.fill ?? query
        case .app, .file, .folder, .settingsPage, .quicklink:
            guard does(result, { open(result) }) else { return }
            core.recordPick(query: query, result: result)
            onDismiss()
        case .command:
            guard let command = SystemCommand(result) else { return }
            if command.confirmation != nil, confirming?.isSame(as: result) != true {
                confirming = result
                return
            }
            confirming = nil
            core.recordPick(query: query, result: result)
            // Gone first, so the Command acts on the app the person was in.
            onDismiss()
            _ = does(result) { run(command) }
        case .suggestion:
            // Put in the field as if typed; the panel stays.
            query = result.locator
        case .scope:
            // Entered, as Tab does; nothing is learned from it.
            enter(result)
        case .webSearch:
            // Not an Item: there is nothing to learn from it.
            guard does(result, { open(result) }) else { return }
            onDismiss()
        case .window:
            guard result.windowID != 0 else {
                // Gone first, so what macOS asks is not behind the panel.
                onDismiss()
                windows.askToRead()
                return
            }
            bringForward(result)
        }
    }

    /// Brings the open window `result` to the front and hides the panel, or says
    /// on its row that it was closed.
    private func bringForward(_ result: SearchResult) {
        forgetFailure()
        chosen = result
        windows.bringForward(result.windowID) { [weak self] found in
            guard let self, self.isOnScreen else { return }
            if found {
                self.onDismiss()
            } else if self.chosen?.isSame(as: result) == true {
                self.fail(.windowGone(result.name))
            }
        }
    }

    /// The app of the open window `result` was asked to close it, and it `isClosed`:
    /// its row goes and the one that took its place is selected, so that several can
    /// be closed in a row. If not, its app is asking something, most likely whether to
    /// save, so the window is brought to the front once every other one asked has
    /// answered too. Nothing if the panel is hidden or the window is not listed any
    /// more, as the person has gone on to something else.
    private func windowAnswered(_ result: SearchResult, isClosed: Bool) {
        closing -= 1
        if isOnScreen, let index = position(of: result) {
            if isClosed {
                onWindowDone("Closed \(result.name)")
                let wasSelected = selectedIndex == index
                refresh()
                if wasSelected {
                    selectedIndex = results.isEmpty ? nil : min(index, results.count - 1)
                }
            } else if !stillOpen.contains(where: { $0.isSame(as: result) }) {
                stillOpen.append(result)
            }
        }
        guard closing == 0, !stillOpen.isEmpty else { return }
        // The first closed comes last, so that it ends in front.
        let asking = stillOpen.filter { position(of: $0) != nil }.reversed()
        stillOpen = []
        if !asking.isEmpty { bringAskingForward(Array(asking)) }
    }

    /// Brings each of `asking` to the front in turn, whose apps ask something, and then
    /// hides the panel; or lists the windows anew if none was there, as they have closed
    /// after all.
    private func bringAskingForward(_ asking: [SearchResult], foundAny: Bool = false) {
        guard let next = asking.first else {
            guard isOnScreen else { return }
            if foundAny { onDismiss() } else { windows.read { [weak self] in self?.refresh() } }
            return
        }
        windows.bringForward(next.windowID) { [weak self] found in
            self?.bringAskingForward(Array(asking.dropFirst()), foundAny: foundAny || found)
        }
    }

    private func position(of result: SearchResult) -> Int? {
        results.firstIndex { $0.isSame(as: result) }
    }

    /// The text of the Snippet `result` with its placeholders filled in as they are
    /// now; nil once `failure` says why it cannot be: it asks for the text on the
    /// clipboard and there is none, or it is no longer in the settings.
    private func filled(_ result: SearchResult) -> String? {
        let asked = core.fillSnippet(named: result.locator, with: SnippetFilling())
        if let asked, !asked.asksForClipboard { return asked.text }
        // Read only now, as it can hold anything.
        if asked != nil, let clipboard = clipboardText(), !clipboard.isEmpty {
            return core.fillSnippet(
                named: result.locator, with: SnippetFilling(clipboard: clipboard))?.text
        }
        fail(
            asked == nil
                ? ActionFailure(
                    what: "Couldn't find \(result.name)", why: "It was removed from Settings")
                : .noClipboardText)
        return nil
    }

    /// Hides the panel and pastes the Snippet `result`, recording it as chosen for
    /// `query` unless it could not be.
    private func pasteSnippet(_ result: SearchResult, query: String) {
        guard let text = filled(result) else { return }
        // Gone first, so that it is pasted into the app the person was in.
        onDismiss()
        pasteText(text)
        if failure == nil { core.recordPick(query: query, result: result) }
    }

    /// The hotkey of the Item `result` was pressed in any app, and
    /// the core gave it (`Core.pressed`): does what Return does, counting it as a
    /// use but learning no Pick, as nothing was typed (ADR 0020). An app in front is
    /// hidden instead. A Quicklink that waits for its words is shown in the panel
    /// with its Keyword in the field, and so are a Command that asks first, asking,
    /// which only Return then runs, and a notice that names an Item that is gone.
    /// A Snippet is pasted without the panel, which shows only what stops it.
    public func press(_ result: SearchResult) {
        forgetFailure()
        openedByHotKey = nil
        let command = SystemCommand(result)
        if !result.isChoosable || command?.confirmation != nil {
            showAlone(result)
            if command != nil, result.isChoosable { confirming = result }
            onShow()
            return
        }
        if let fill = result.fill {
            core.recordPick(query: "", result: result)
            hiddenAt = nil
            query = fill
            onShow()
            return
        }
        if result.kind == .app, hideIfInFront(result) {
            onDismiss()
            return
        }
        openedByHotKey = result
        if result.kind == .snippet {
            pasteSnippet(result, query: "")
            return
        }
        if let command {
            core.recordPick(query: "", result: result)
            onDismiss()
            run(command)
            return
        }
        open(result)
        guard failure == nil else { return }
        core.recordPick(query: "", result: result)
        onDismiss()
    }

    /// Shows `result` alone in place of the Results, with nothing in the field.
    private func showAlone(_ result: SearchResult) {
        hiddenAt = nil
        query = ""
        shownByHotKey = result
        results = lookUp()
        selectedIndex = 0
    }

    /// Shift-Command-Delete: forgets what was learned that put the selected
    /// Result where it is, and asks the core again. For a Query, that is its
    /// Pick for the Query, and the Result stays selected wherever it now ranks;
    /// with nothing typed, it is everything learned about it, so it leaves the
    /// list and the one that took its place is selected. Returns false, doing
    /// nothing, when the selected Result is not forgettable.
    @discardableResult
    public func forgetSelection() -> Bool {
        guard let index = selectedIndex, let result = selectedResult, result.isForgettable
        else { return false }
        actionList = nil
        core.forget(query: query, result: result)
        let found = lookUp()
        results = found
        if let kept = found.firstIndex(where: { $0.isSame(as: result) }) {
            selectedIndex = kept
        } else {
            selectedIndex = found.isEmpty ? nil : min(index, found.count - 1)
        }
        return true
    }

    /// Forgets everything learned from what was chosen, and asks the core again.
    public func forgetEverythingLearned() {
        if !core.forgetLearned() {
            NSLog("Ferrolight could not save that it forgot what it learned")
        }
        refresh()
    }

    /// Command-P: pins the selected clipboard entry, or unpins it if it is
    /// pinned, and lists the entries again, the same one still selected
    /// wherever the core now lists it. Returns false, doing nothing, when the
    /// selected Result is not a clipboard entry.
    @discardableResult
    public func togglePinOfSelection() -> Bool {
        guard let entry = selectedResult?.clipboard else { return false }
        actionList = nil
        core.pinClipboardEntry(entry.entryID, pinned: !entry.isPinned)
        refresh()
        return true
    }

    /// Command-Delete: deletes the selected clipboard entry and lists the
    /// entries again, selecting the one that took its place, or the last if it
    /// was the last. `undoDelete` puts it back. Returns false, doing nothing,
    /// when the selected Result is not a clipboard entry.
    @discardableResult
    public func deleteSelection() -> Bool {
        guard let index = selectedIndex, let entry = selectedResult?.clipboard else { return false }
        actionList = nil
        let isDeleted = core.deleteClipboardEntry(entry.entryID)
        results = lookUp()
        selectedIndex = results.isEmpty ? nil : min(index, results.count - 1)
        if isDeleted {
            offerUndo(of: deletedToUndo + 1)
            onDeleted()
        }
        return true
    }

    /// Command-Z: puts back the clipboard entry deleted last, where it was, and
    /// selects it. Returns false, doing nothing, when there is none, so the
    /// search field has the key.
    @discardableResult
    public func undoDelete() -> Bool {
        guard deletedToUndo > 0 else { return false }
        actionList = nil
        let id = core.undoDeleteClipboardEntry()
        results = lookUp()
        selectedIndex =
            id.flatMap { id in results.firstIndex { $0.clipboard?.entryID == id } }
            ?? firstSelected(in: results)
        offerUndo(of: id == nil ? 0 : deletedToUndo - 1)
        return true
    }

    /// Offers to undo `count` deletes, for a few seconds from now.
    private func offerUndo(of count: Int) {
        stopUndoTimer?()
        stopUndoTimer = nil
        deletedToUndo = count
        guard count > 0 else { return }
        stopUndoTimer = startUndoTimer(Tokens.Motion.Message.reads) { [weak self] in
            self?.forgetDeleted()
        }
    }

    /// Ends the offer to undo a delete, and has the core forget what was deleted.
    private func forgetDeleted() {
        guard deletedToUndo > 0 else { return }
        offerUndo(of: 0)
        core.forgetDeletedClipboardEntries()
    }

    /// A click on the Result at `index`: selects it, then opens or copies it as
    /// Enter does and asks to be dismissed. Does nothing for a position outside
    /// the Results.
    public func activate(at index: Int) {
        guard results.indices.contains(index) else { return }
        selectedIndex = index
        openSelection()
    }

    /// Esc: while the list Command-K opened shows the apps Open With offers,
    /// goes back to what can be done, Open With selected; while it shows that,
    /// closes it. While a Command is asking before it runs, stops it asking and
    /// keeps the panel, unless its hotkey showed the panel. While the Query is narrowed to a Scope, goes back to what
    /// was typed to enter it. Otherwise asks to be dismissed without opening
    /// anything.
    public func cancel() {
        if var list = actionList {
            if list.isOpenWith {
                list.isOpenWith = false
                list.selectedIndex = list.actions.firstIndex(of: .openWith) ?? 0
                actionList = list
            } else {
                actionList = nil
            }
            return
        }
        // Shown over another app, which it goes back to.
        if shownByHotKey != nil {
            onDismiss()
            return
        }
        if confirming != nil {
            confirming = nil
            return
        }
        if chip != nil, !typedBeforeScope.isEmpty {
            query = typedBeforeScope
            return
        }
        onDismiss()
    }

    /// Stops a Command asking before it runs, leaving the Query and the
    /// selection as they are; as when the panel is hidden.
    public func cancelConfirmation() {
        confirming = nil
    }

    /// The Query for which the core lists the Calculation History.
    public static let calculationHistoryQuery = "="

    /// Shows the Calculation History, as the menu-bar item does: types `=`, so
    /// the core lists the calculations at once, newest first and the first
    /// selected, or says how they are kept while there are none.
    public func showCalculationHistory() {
        hiddenAt = nil
        query = Self.calculationHistoryQuery
    }

    /// The Query for which the core lists the clipboard history: its Scope by
    /// name, and a space, so what is typed next filters the entries.
    public static let clipboardHistoryQuery = "/clipboard "

    /// Shows the clipboard history, as the menu-bar item does: types
    /// `/clipboard ` so the core lists the entries at once, pinned first, then
    /// newest first, or says why there are none.
    public func showClipboardHistory() {
        hiddenAt = nil
        query = Self.clipboardHistoryQuery
        // Nothing was typed to enter it, so Esc closes the panel.
        typedBeforeScope = ""
    }

    /// The Query for which the core lists the open windows.
    public static let openWindowsQuery = "/window "

    /// Shows the open windows, as their hotkey does, the one before the current
    /// first and selected.
    public func showWindows() {
        hiddenAt = nil
        query = Self.openWindowsQuery
        // Nothing was typed to enter it, so Esc closes the panel.
        typedBeforeScope = ""
    }

    /// Whether the Query is narrowed to the open windows, so that their hotkey
    /// hides the panel rather than showing it.
    public var showsWindows: Bool { scope?.label == "Open windows" }

    /// Whether the open windows are listed once they are read, a moment after the panel
    /// was shown: until then there is nothing under the field, as none may move once it
    /// is listed (rulebook, B3 and O9).
    public var isReadingWindows: Bool { awaitsWindows && showsWindows }

    /// Has the open windows read, as the panel is shown. Their Scope lists them once they
    /// are, the first selected. Any other Query finds them from the next key on, as
    /// nothing listed for it moves. Shown to say what failed, the panel is as it was.
    private func readWindows() {
        windowReadings += 1
        let reading = windowReadings
        heldKeys = []
        awaitsWindows = failure == nil
        if isReadingWindows {
            results = []
            selectedIndex = nil
        }
        windows.read { [weak self] in
            guard let self, self.awaitsWindows, self.windowReadings == reading else { return }
            let lists = self.isReadingWindows
            self.awaitsWindows = false
            guard lists else { return }
            self.results = self.lookUp()
            self.selectedIndex = self.firstSelected(in: self.results)
            let keys = self.heldKeys
            self.heldKeys = []
            for key in keys where self.isOnScreen { key() }
        }
    }

    /// Keeps `key` for when the open windows are listed; false if it can be done now.
    private func holds(_ key: @escaping () -> Void) -> Bool {
        guard isReadingWindows else { return false }
        heldKeys.append(key)
        return true
    }

    /// Whether the Query is narrowed to the clipboard history, so that its
    /// hotkey hides the panel rather than showing it.
    public var showsClipboardHistory: Bool { scope?.label == "Clipboard history" }

    private func search() {
        // Typing stops a Command asking, even if it stays selected, and goes
        // back to the Results.
        confirming = nil
        shownByHotKey = nil
        openedByHotKey = nil
        forgetFailure()
        forgetDeleted()
        actionList = nil
        heldKeys = []
        results = lookUp()
        selectedIndex = firstSelected(in: results)
    }

    /// What is selected in `found` when nothing was: the Result the core says
    /// to, or none with nothing typed.
    private func firstSelected(in found: [SearchResult]) -> Int? {
        found.isEmpty || query.isEmpty ? nil : selectedByCore
    }

    /// Asks the core for the Query's Results, keeping its Completion,
    /// Correction and Scope, and returns the Results.
    private func lookUp() -> [SearchResult] {
        if let shownByHotKey {
            completion = ""
            correction = ""
            scope = nil
            selectedByCore = 0
            return [shownByHotKey]
        }
        let found = core.lookUp(query, limit: Self.resultLimit)
        completion = found.completion
        correction = found.correction
        scope = found.scope
        selectedByCore = found.selected
        return isReadingWindows ? [] : found.results
    }

    /// Command-K: opens the list of what can be done with the selected Result,
    /// in place of the Results, its first entry, what Return does, selected; or
    /// closes the list if it is open. Open With is listed only when macOS
    /// offers an app to open the file or folder with. A Command asking before
    /// it runs stops asking. Returns false, doing nothing, when nothing that can
    /// be chosen is selected.
    @discardableResult
    public func toggleActions() -> Bool {
        if holds({ [weak self] in self?.toggleActions() }) { return true }
        if actionList != nil {
            actionList = nil
            return true
        }
        guard let list = makeActionList() else { return false }
        confirming = nil
        actionList = list
        return true
    }

    /// Closes the list Command-K opened, if it is open, showing the Results as
    /// they were; as when the panel is hidden.
    public func closeActions() {
        actionList = nil
    }

    /// The pointer moved onto the entry at `index` of the list Command-K
    /// opened: selects it. A position before the first or past the last
    /// selects the first or the last.
    public func selectEntry(at index: Int) {
        guard var list = actionList, list.count > 0 else { return }
        let clamped = min(max(index, 0), list.count - 1)
        guard clamped != list.selectedIndex else { return }
        list.selectedIndex = clamped
        actionList = list
    }

    /// A click on the entry at `index` of the list Command-K opened, or Return
    /// on the one selected: does that action with its Result, or opens the
    /// Result with that app. Does nothing for a position outside the list.
    public func chooseEntry(at index: Int) {
        guard let list = actionList, (0..<list.count).contains(index) else { return }
        if list.isOpenWith {
            let app = list.apps[index]
            actionList = nil
            guard does(list.result, { openWith(list.result, app) }) else { return }
            core.recordPick(query: query, result: list.result)
            onDismiss()
        } else {
            carryOut(list.actions[index], from: list)
        }
    }

    /// Does `action` with the selected Result at once, as Command-Return,
    /// Option-Command-C and Shift-Command-C do; with the list Command-K opened
    /// shown, with the Result it is about. Open With shows the apps that can
    /// open it. Returns false, doing nothing, when the Result has no such
    /// action.
    @discardableResult
    public func perform(_ action: ResultAction) -> Bool {
        if holds({ [weak self] in self?.perform(action) }) { return true }
        guard let list = actionList ?? makeActionList(), list.actions.contains(action) else {
            return false
        }
        confirming = nil
        carryOut(action, from: list)
        return true
    }

    /// The list of what can be done with the selected Result, with the apps
    /// that can open it if it can be opened with another app; nil when nothing
    /// that can be chosen is selected.
    private func makeActionList() -> ActionList? {
        guard let result = selectedResult else { return nil }
        var actions = ResultAction.actions(for: result)
        guard !actions.isEmpty else { return nil }
        var apps: [OpenWithApp] = []
        if actions.contains(.openWith) {
            apps = OpenWithApp.ordered(appsToOpen(result))
            if apps.isEmpty { actions.removeAll { $0 == .openWith } }
        }
        return ActionList(result: result, actions: actions, apps: apps)
    }

    /// Does `action` with the Result `list` is about, which is the selected
    /// one. Revealing, copying a path or a name, and opening with another app
    /// each tell the core the Item was chosen for the Query, then ask to be
    /// dismissed; what fails at once keeps the panel and records nothing. Open With shows the apps `list` holds in place of the actions.
    private func carryOut(_ action: ResultAction, from list: ActionList) {
        let result = list.result
        // The Results were asked for again under the list, and it is gone.
        guard selectedResult?.isSame(as: result) == true else {
            actionList = nil
            return
        }
        switch action {
        case .choose:
            actionList = nil
            openSelection()
        case .revealInFinder:
            actionList = nil
            guard does(result, { reveal(result) }) else { return }
            core.recordPick(query: query, result: result)
            onDismiss()
        case .copyPath, .copyName:
            actionList = nil
            let text = action == .copyPath ? result.locator : result.name
            guard does(result, { copy(text) }) else { return }
            core.recordPick(query: query, result: result)
            onCopied(text)
            onDismiss()
        case .copyAs(let notation):
            actionList = nil
            guard case .colour(let colour)? = result.clipboard?.type else { return }
            let text = notation.text(of: colour)
            guard does(result, { copy(text) }) else { return }
            onCopied(text)
            onDismiss()
        case .openWith:
            var apps = list
            apps.isOpenWith = true
            apps.selectedIndex = 0
            actionList = apps
        case .pasteWithFormatting:
            actionList = nil
            openSelection(keepingFormatting: true)
        case .copyText:
            actionList = nil
            var text: String?
            guard does(result, { text = filled(result) }), let text,
                does(result, { copy(text) })
            else { return }
            core.recordPick(query: query, result: result)
            // By name, as its text can be long, and is no one else's to read.
            onCopied(result.name)
            onDismiss()
        case .saveAsSnippet:
            actionList = nil
            var text: String?
            _ = does(result) {
                switch result.clipboard.flatMap({ core.clipboardEntry($0.entryID) })?.content {
                case .text(let plain)?, .richText(let plain, _, _)?: text = plain
                default:
                    fail(
                        ActionFailure(
                            what: "Couldn't save it", why: "It is no longer in the clipboard history"))
                }
            }
            guard let text else { return }
            onDismiss()
            onSaveAsSnippet(text)
        case .togglePin:
            togglePinOfSelection()
        case .delete:
            deleteSelection()
        case .setKeys, .editInSettings:
            actionList = nil
            onDismiss()
            if result.kind == .snippet {
                onEditSnippet(result.locator, action == .setKeys)
            } else if let address = result.savedAddress {
                // Its Keyword and its hotkey are on its own form.
                onEditQuicklink(address)
            } else {
                onSetKeys(result)
            }
        case .closeWindow:
            actionList = nil
            forgetFailure()
            closing += 1
            windows.close(result.windowID) { [weak self] isClosed in
                self?.windowAnswered(result, isClosed: isClosed)
            }
        case .minimizeWindow:
            actionList = nil
            forgetFailure()
            windows.minimize(result.windowID) { [weak self] isMinimized in
                guard let self, self.isOnScreen else { return }
                if isMinimized { self.onWindowDone("Minimized \(result.name)") }
                self.refresh()
            }
        case .togglePreview:
            togglePreview()
        }
    }

    /// Whether the Preview's place holds a Tip: while it is on, a Result is
    /// listed as a row and none is selected (ADR 0013).
    public var hasTipPlace: Bool {
        hasPreviewPane && previewedResult == nil
    }

    /// The timer's tick, every 7 seconds while a Tip shows: the core's next
    /// Tip, fading in.
    public func showNextTip() {
        guard isOnScreen, hasTipPlace, let next = core.nextTip() else { return }
        show(next, inMotion: true)
    }

    /// Shows a Tip while the panel is on the screen with nothing selected, and
    /// none otherwise; runs the timer while one shows and Reduce Motion is
    /// off. The core keeps the order and leaves out Tips about what is off
    /// (ADR 0004): the model only asks it for the next.
    private func keepTip() {
        guard isOnScreen, hasTipPlace else {
            if tip != nil { tip = nil }
            stopTipTimer?()
            stopTipTimer = nil
            if tipMoves { tipMoves = false }
            return
        }
        if tip == nil {
            if let again = tipThisOpening {
                show(again, inMotion: false)
            } else if let next = core.nextTip() {
                show(next, inMotion: false)
            }
        }
        let moves = tip != nil && !reducesMotion()
        if tipMoves != moves { tipMoves = moves }
        if moves, stopTipTimer == nil {
            stopTipTimer = startTipTimer(FlickDrawing.Motion.tipPeriod) { [weak self] in
                self?.showNextTip()
            }
        } else if !moves {
            stopTipTimer?()
            stopTipTimer = nil
        }
    }

    private func show(_ shown: Tip, inMotion: Bool) {
        tipsShown += 1
        tipThisOpening = shown
        tip = ShownTip(tip: shown, changesInMotion: inMotion, number: tipsShown)
    }

    /// A Command asks, and a row says what failed, only while it is the selected
    /// Result: moving to another stops it.
    private func keepConfirmationOnlyWhileSelected() {
        if let chosen, selectedResult?.isSame(as: chosen) != true { forgetFailure() }
        guard let asking = confirming else { return }
        if selectedResult?.isSame(as: asking) != true {
            confirming = nil
        }
    }
}
