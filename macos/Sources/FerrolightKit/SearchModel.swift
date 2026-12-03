import Combine
import Foundation

/// What the search window shows and what its keys do: the Query, the Results the
/// core returned for it, and which Result is selected.
///
/// It decides nothing about the Results (ADR 0004): it passes the Query to the
/// core and keeps what comes back, in the order it comes back, with any Instant
/// Answer first because the core put it there.
@MainActor
public final class SearchModel: ObservableObject {
    /// The most Results asked of the core for one Query.
    public static let resultLimit = 50

    /// The Query typed so far. Setting it asks the core and selects the first Result.
    @Published public var query: String = "" {
        didSet { search() }
    }

    @Published public private(set) var results: [SearchResult] = []

    /// The position of the selected Result in `results`; nil when there are none.
    @Published public private(set) var selectedIndex: Int?

    /// Called when the window should go away: after choosing a Result, or on Esc.
    public var onDismiss: () -> Void = {}

    private let core: Core
    private let open: (SearchResult) -> Void
    private let copy: (String) -> Void

    /// A model asking `core` for Results, calling `open` with an app, file or
    /// folder chosen and `copy` with the text of an answer chosen.
    public init(
        core: Core, open: @escaping (SearchResult) -> Void, copy: @escaping (String) -> Void
    ) {
        self.core = core
        self.open = open
        self.copy = copy
    }

    public var selectedResult: SearchResult? {
        selectedIndex.flatMap { results.indices.contains($0) ? results[$0] : nil }
    }

    /// Asks the core again for the current Query, as after the apps change or
    /// while the file index fills. The selected Result stays selected wherever
    /// the core now ranks it; if it is gone, the first Result is selected.
    public func refresh() {
        let selected = selectedResult
        let found = core.search(query, limit: Self.resultLimit)
        let kept = selected.flatMap { selected in
            found.firstIndex { $0.kind == selected.kind && $0.locator == selected.locator }
        }
        results = found
        selectedIndex = kept ?? (found.isEmpty ? nil : 0)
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

    /// Enter: opens the selected app, file or folder, or copies the selected
    /// answer's text and has the core record the calculation, so `=` recalls it;
    /// then asks to be dismissed. Does nothing when nothing is selected, nor for
    /// a notice that cannot be chosen, such as the one `=` shows while no
    /// calculation is kept.
    public func openSelection() {
        guard let result = selectedResult, result.isChoosable else { return }
        if result.kind == .answer {
            copy(result.copied)
            core.recordCalculation(query: result.locator, answer: result.copied)
        } else {
            open(result)
        }
        onDismiss()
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

    private func search() {
        results = core.search(query, limit: Self.resultLimit)
        selectedIndex = results.isEmpty ? nil : 0
    }
}
