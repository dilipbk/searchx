import Combine
import Foundation

/// What the search window shows and what its keys do: the Query, the Results the
/// core returned for it, and which Result is selected.
///
/// It decides nothing about the Results (ADR 0004): it passes the Query to the
/// core and keeps what comes back, in the order it comes back.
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

    /// Called when the window should go away: after opening a Result, or on Esc.
    public var onDismiss: () -> Void = {}

    private let core: Core
    private let open: (SearchResult) -> Void

    /// A model asking `core` for Results and calling `open` with the one chosen.
    public init(core: Core, open: @escaping (SearchResult) -> Void) {
        self.core = core
        self.open = open
    }

    public var selectedResult: SearchResult? {
        selectedIndex.map { results[$0] }
    }

    /// Asks the core again for the current Query, as after the apps change.
    public func refresh() {
        search()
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

    /// Enter: opens the selected Result, then asks to be dismissed. Does nothing
    /// when nothing is selected.
    public func openSelection() {
        guard let result = selectedResult else { return }
        open(result)
        onDismiss()
    }

    /// Esc: asks to be dismissed without opening anything.
    public func cancel() {
        onDismiss()
    }

    private func search() {
        results = core.search(query, limit: Self.resultLimit)
        selectedIndex = results.isEmpty ? nil : 0
    }
}
