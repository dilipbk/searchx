import Foundation

/// One row of the Results list as it is drawn: what it says, in which style,
/// beside which icon, and whether it is selected. Made from the model's
/// Results by plain functions, so what a row shows is decided, and tested,
/// without a window; the table only draws it (ADR 0004: nothing here ranks,
/// filters or remembers, the rows are the model's Results in its order).
struct ResultRow: Equatable {
    /// The row's first line.
    enum Title: Equatable {
        /// An Item's name, at the size of any row.
        case plain(String)
        /// A live answer: what the person came for, large and bold.
        case answer(String)
        /// A quiet lead, then the name in bold: a recalled calculation ("120 +
        /// 15% =" then "138") or the web search ("Search the web for" then
        /// the Query).
        case lead(String, String)
        /// The question a Command asks before it runs, in place of its name.
        case question(String)
        /// A notice that cannot be chosen, as plain text.
        case notice(String)

        /// The words of the line, as read aloud.
        var text: String {
            switch self {
            case .plain(let text), .answer(let text), .question(let text), .notice(let text):
                return text
            case .lead(let lead, let name): return lead + " " + name
            }
        }
    }

    /// Which part of a line too long for the row is left out.
    enum Truncation: Equatable {
        /// The end: an app's name.
        case tail
        /// The middle, keeping both ends: a file's name keeps its extension, as
        /// in Finder, and a long answer keeps both its ends.
        case middle
    }

    /// What is drawn at the row's left. Images are fetched only when the row
    /// is drawn, so only rows on screen fetch theirs.
    enum Icon: Equatable {
        /// An answer's symbol, as on a calculator's key: the accent colour,
        /// white when selected.
        case answerSymbol
        /// A Suggestion's symbol: grey, white when selected.
        case suggestionSymbol
        /// A symbol in place of an icon, for a Command or the web search: grey,
        /// white when selected.
        case symbol(String)
        /// A clipboard entry's picture, or `fallback`'s symbol when it has none.
        case clipboard(ClipboardDetails?, fallback: String)
        /// The icon macOS shows for an app, file, folder or settings page.
        case workspace(Kind, String)
    }

    /// The Result's position in the model's Results.
    let offset: Int
    let title: Title
    /// The line under the title, if any.
    let subtitle: String?
    let truncation: Truncation
    /// The Kind's word, read aloud but not drawn: the icon shows it (ADR 0010).
    let kindLabel: String
    let icon: Icon
    /// Whether the row is drawn selected; a notice that cannot be chosen never is.
    let isSelected: Bool
    /// Whether Command is held, so the row keeps a column at its right for
    /// its shortcut.
    let showsShortcutColumn: Bool
    /// The shortcut that opens the row, shown while Command is held; nil
    /// after the ninth row and for a notice that cannot be chosen.
    let shortcut: String?
    /// The Key Hint at the row's right, such as "↵ Open · ⌘K Actions"; only
    /// the Selected Result has one.
    let keyHint: String?

    /// What VoiceOver reads for the row: its title, the line under it and its
    /// Kind.
    var accessibilityLabel: String {
        [title.text, subtitle, kindLabel].compactMap { $0 }.joined(separator: ", ")
    }
}

/// The rows of the Results list, and what changes between two of them.
enum ResultRows {
    /// The symbol beside an answer, as on a calculator's key.
    static let answerSymbol = "equal.circle.fill"

    /// The symbol beside a Suggestion: a past Query, or a Scope, to type again.
    static let suggestionSymbol = "arrow.uturn.backward.circle"

    /// The symbol beside a clipboard entry with no picture of its own, by what
    /// it holds, or beside a notice about the clipboard history.
    static func clipboardSymbol(_ content: ClipboardContentKind?) -> String {
        switch content {
        case .text?: return "text.alignleft"
        case .richText?: return "doc.richtext"
        case .image?: return "photo"
        case .files?: return "doc"
        case nil: return "doc.on.clipboard"
        }
    }

    /// The rows for `results` and `query`: one for each Result listed (an
    /// answer drawn in the field has none), with the one at `selectedIndex`
    /// selected, the Command `confirming` asking its question, the shortcuts
    /// shown when `showsShortcuts`, and paths inside `home` written from `~`.
    static func make(
        results: [SearchResult], query: String, selectedIndex: Int?, confirming: SearchResult?,
        showsShortcuts: Bool, home: String, now: Date = Date()
    ) -> [ResultRow] {
        let listed = SearchView.listedRows(results, query: query)
        let first = listed.first?.offset ?? 0
        return listed.map { offset, result in
            let question = SearchView.question(for: result, confirming: confirming)
            let isSelected = offset == selectedIndex && result.isChoosable
            return ResultRow(
                offset: offset,
                title: title(of: result, question: question?.question),
                subtitle: question?.hint ?? SearchView.subtitle(for: result, home: home, now: now),
                truncation: result.kind == .app ? .tail : .middle,
                kindLabel: result.kind.label,
                icon: icon(of: result),
                isSelected: isSelected,
                showsShortcutColumn: showsShortcuts,
                shortcut: showsShortcuts && result.isChoosable
                    ? SearchView.rowShortcut(position: offset - first) : nil,
                // Only on the Selected Result; not while a Command asks first,
                // which says what Return does under its question, nor while
                // Command is held and the shortcuts show.
                keyHint: isSelected && !showsShortcuts && question == nil
                    ? keyHint(for: result) : nil)
        }
    }

    /// The keys for what can be done with `result`, as Command-K lists its
    /// actions (ADR 0004: the actions follow from the core's Kind): what
    /// Return does; Command-K when it lists more than that; and, where
    /// learning put the Result, the key that forgets it. Nil for a notice
    /// that cannot be chosen.
    static func keyHint(for result: SearchResult) -> String? {
        let actions = ResultAction.actions(for: result)
        guard actions.first == .choose else { return nil }
        var keys = ["↵ " + ResultAction.keyHintWord(for: result)]
        if actions.count > 1 { keys.append("⌘K Actions") }
        if result.isForgettable { keys.append(SearchView.forgetHint) }
        return keys.joined(separator: " · ")
    }

    static func title(of result: SearchResult, question: String?) -> ResultRow.Title {
        if let question { return .question(question) }
        if !result.isChoosable { return .notice(result.name) }
        if let lead = result.lead { return .lead(lead, result.name) }
        return result.kind == .answer ? .answer(result.name) : .plain(result.name)
    }

    static func icon(of result: SearchResult) -> ResultRow.Icon {
        switch result.kind {
        case .answer: return .answerSymbol
        case .clipboard:
            return .clipboard(
                result.clipboard, fallback: clipboardSymbol(result.clipboard?.content))
        case .suggestion: return .suggestionSymbol
        case .webSearch: return .symbol(IconProvider.webSearchSymbolName)
        case .command:
            if let command = SystemCommand(result) { return .symbol(command.symbol) }
            return .workspace(result.kind, result.locator)
        case .app, .file, .folder, .settingsPage:
            return .workspace(result.kind, result.locator)
        }
    }

    /// The rows of `new` that differ from the row in the same place in `old`,
    /// or that `old` did not have.
    static func changedRows(from old: [ResultRow], to new: [ResultRow]) -> IndexSet {
        IndexSet(new.indices.filter { $0 >= old.count || old[$0] != new[$0] })
    }

    /// The row to scroll to after the selection went from `previousSelected`
    /// to `selected`, Result positions both; nil to leave the list where it
    /// is: when the selection did not change, when the pointer chose it (the
    /// row is under the pointer already, and scrolling would move it away), or
    /// when nothing is selected. An answer drawn in the field has no row: the
    /// list goes to its top.
    static func rowToReveal(
        selected: Int?, previousSelected: Int?, pointerSelection: Int?, rows: [ResultRow]
    ) -> Int? {
        guard selected != previousSelected, let selected, selected != pointerSelection else {
            return nil
        }
        let target = max(selected, rows.first?.offset ?? 0)
        return rows.firstIndex { $0.offset == target }
    }
}
