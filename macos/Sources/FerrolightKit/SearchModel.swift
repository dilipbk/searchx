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

/// What the search window shows and what its keys do: the Query, the Results the
/// core returned for it, and which Result is selected.
///
/// It decides nothing about the Results (ADR 0004): it passes the Query to the
/// core and keeps what comes back, in the order it comes back, with any Instant
/// Answer first because the core put it there, and clipboard entries filtered
/// and ordered by the core too. With nothing typed, the core lists the apps,
/// files and folders opened most. Opening one tells the core it was chosen for
/// the Query, and the core learns from that how to rank them next time.
@MainActor
public final class SearchModel: ObservableObject {
    /// The most Results asked of the core for one Query.
    public static let resultLimit = 50

    /// The Query typed so far, any Scope chip's text included. Setting it asks
    /// the core and selects the first Result.
    @Published public var query: String = "" {
        didSet { search() }
    }

    @Published public private(set) var results: [SearchResult] = []

    /// The text that would finish the Query, drawn in grey after it while the
    /// caret is at its end; Tab accepts it. Empty when the core offers none.
    @Published public private(set) var completion = ""

    /// The Scope the Query is narrowed to, shown as a chip before the field;
    /// nil until a space follows the Scope's name.
    @Published public private(set) var scope: ScopeChip?

    /// What the search field shows: the Query after the Scope chip, if there
    /// is one.
    public var fieldText: String {
        guard let scope else { return query }
        return String(decoding: query.utf8.dropFirst(scope.prefix.utf8.count), as: UTF8.self)
    }

    /// How long the Query is kept after the panel hides: shown again within a
    /// minute, it is still there; later, the panel opens empty.
    public static let keepsQueryFor: TimeInterval = 60

    /// When the panel last hid, and the Query it hid with.
    private var hidden: (at: Date, query: String)?

    /// The position of the selected Result in `results`; nil when there are none.
    @Published public private(set) var selectedIndex: Int?

    /// Called when the window should go away: after choosing a Result, or on Esc.
    public var onDismiss: () -> Void = {}

    private let core: Core
    private let open: (SearchResult) -> Void
    private let copy: (String) -> Void
    private let paste: (ClipboardPaste) -> Void

    /// A model asking `core` for Results, calling `open` with an app, file or
    /// folder chosen, `copy` with the text of an answer chosen, and `paste`
    /// with a clipboard entry chosen.
    public init(
        core: Core, open: @escaping (SearchResult) -> Void, copy: @escaping (String) -> Void,
        paste: @escaping (ClipboardPaste) -> Void = { _ in }
    ) {
        self.core = core
        self.open = open
        self.copy = copy
        self.paste = paste
    }

    public var selectedResult: SearchResult? {
        selectedIndex.flatMap { results.indices.contains($0) ? results[$0] : nil }
    }

    /// Asks the core again for the current Query, as after the apps change or
    /// while the file index fills. The selected Result stays selected wherever
    /// the core now ranks it; if it is gone, the first Result is selected.
    public func refresh() {
        let selected = selectedResult
        let lookup = core.lookUp(query, limit: Self.resultLimit)
        let found = lookup.results
        let kept = selected.flatMap { selected in
            found.firstIndex { $0.isSame(as: selected) }
        }
        show(lookup)
        selectedIndex = kept ?? (found.isEmpty ? nil : 0)
    }

    /// Text typed in the search field: the Query becomes the Scope chip's text,
    /// if there is a chip, followed by `text`.
    public func typeInField(_ text: String) {
        query = (scope?.prefix ?? "") + text
    }

    /// Backspace with the caret at the start of the field: removes the Scope
    /// chip and keeps what was typed after it. Returns false, doing nothing,
    /// when there is no chip.
    @discardableResult
    public func removeScope() -> Bool {
        guard scope != nil else { return false }
        query = fieldText
        return true
    }

    /// Tab: adds the Completion to the Query, as if typed. Returns false,
    /// doing nothing, when there is none.
    @discardableResult
    public func acceptCompletion() -> Bool {
        guard !completion.isEmpty else { return false }
        query += completion
        return true
    }

    /// The panel hid at `time`: the Query is kept for `keepsQueryFor`.
    public func panelHid(at time: Date = Date()) {
        hidden = (time, query)
    }

    /// The panel is shown again at `time`: if it hid more than
    /// `keepsQueryFor` before, with the Query it still holds, the Query is
    /// cleared, so the panel opens with nothing typed. A Query set since it hid,
    /// as "Show calculation history" sets one, is kept.
    public func panelShown(at time: Date = Date()) {
        defer { hidden = nil }
        guard let hidden, time.timeIntervalSince(hidden.at) > Self.keepsQueryFor,
            query == hidden.query
        else { return }
        query = ""
    }

    /// The down arrow: selects the next Result, staying on the last.
    public func selectNext() {
        guard let index = selectedIndex else { return }
        selectedIndex = min(index + 1, results.count - 1)
    }

    /// The up arrow: selects the previous Result, staying on the first.
    public func selectPrevious() {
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
    /// dismissed. On a clipboard entry, asks to be dismissed
    /// first, so the app the person was in is in front again, then asks for the
    /// entry to be pasted there: as plain text, or with its original formatting
    /// when `keepingFormatting` (Option-Enter). Does nothing when nothing is
    /// selected, nor for a notice that cannot be chosen, such as the one `=`
    /// shows while no calculation is kept.
    public func openSelection(keepingFormatting: Bool = false) {
        guard let result = selectedResult, result.isChoosable else { return }
        switch result.kind {
        case .answer:
            copy(result.copied)
            core.recordCalculation(query: result.locator, answer: result.copied)
            onDismiss()
        case .clipboard:
            guard let entry = result.clipboard else { return }
            onDismiss()
            paste(ClipboardPaste(entryID: entry.entryID, keepsFormatting: keepingFormatting))
        case .app, .file, .folder, .settingsPage:
            core.recordPick(query: query, result: result)
            open(result)
            onDismiss()
        case .suggestion:
            // Put in the field as if typed; the panel stays.
            query = result.locator
        }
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
        core.forget(query: query, result: result)
        show(core.lookUp(query, limit: Self.resultLimit))
        let found = results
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
        core.pinClipboardEntry(entry.entryID, pinned: !entry.isPinned)
        refresh()
        return true
    }

    /// Command-Delete: deletes the selected clipboard entry and lists the
    /// entries again, selecting the one that took its place, or the last if it
    /// was the last. Returns false, doing nothing, when the selected Result is
    /// not a clipboard entry.
    @discardableResult
    public func deleteSelection() -> Bool {
        guard let index = selectedIndex, let entry = selectedResult?.clipboard else { return false }
        core.deleteClipboardEntry(entry.entryID)
        show(core.lookUp(query, limit: Self.resultLimit))
        selectedIndex = results.isEmpty ? nil : min(index, results.count - 1)
        return true
    }

    /// A click on the Result at `index`: selects it, then opens or copies it as
    /// Enter does and asks to be dismissed. Does nothing for a position outside
    /// the Results.
    public func activate(at index: Int) {
        guard results.indices.contains(index) else { return }
        selectedIndex = index
        openSelection()
    }

    /// Esc: asks to be dismissed without opening anything.
    public func cancel() {
        onDismiss()
    }

    /// The Query for which the core lists the Calculation History.
    public static let calculationHistoryQuery = "="

    /// Shows the Calculation History, as the menu-bar item does: types `=`, so
    /// the core lists the calculations at once, newest first and the first
    /// selected, or says how they are kept while there are none.
    public func showCalculationHistory() {
        query = Self.calculationHistoryQuery
    }

    /// The Query for which the core lists the clipboard history: its Scope by
    /// name, and a space, so what is typed next filters the entries.
    public static let clipboardHistoryQuery = "/clipboard "

    /// Shows the clipboard history, as the menu-bar item does: types
    /// `/clipboard ` so the core lists the entries at once, pinned first, then
    /// newest first, or says why there are none.
    public func showClipboardHistory() {
        query = Self.clipboardHistoryQuery
    }

    private func search() {
        show(core.lookUp(query, limit: Self.resultLimit))
        selectedIndex = results.isEmpty ? nil : 0
    }

    /// Shows what the core found: the chip, the Completion and the Results,
    /// in that order, so whoever watches the Results sees the field as it is.
    private func show(_ lookup: Lookup) {
        scope = lookup.scope
        completion = lookup.completion
        results = lookup.results
    }
}
