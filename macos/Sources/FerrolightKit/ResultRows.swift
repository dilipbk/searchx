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
        /// A Quicklink's name, then the words typed for it, quiet ("Google" then
        /// "rust tauri").
        case words(String, String)
        /// The question a Command asks before it runs, or what could not be done
        /// with the Result, in place of its name.
        case question(String)
        /// A notice that cannot be chosen, as plain text.
        case notice(String)

        /// The words of the line, as read aloud.
        var text: String {
            switch self {
            case .plain(let text), .answer(let text), .question(let text), .notice(let text):
                return text
            case .lead(let lead, let name): return lead + " " + name
            case .words(let name, let words): return name + "  " + words
            }
        }
    }

    /// Which part of a line too long for the row is left out.
    enum Truncation: Equatable {
        /// The end: an app's name, and the start of a Snippet's text.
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
        /// A symbol in place of an icon, for a Command, a Scope offered or the
        /// web search: grey, white when selected.
        case symbol(String)
        /// A clipboard entry's picture, or `fallback`'s symbol when it has none.
        case clipboard(ClipboardDetails?, fallback: String)
        /// The colour a clipboard entry names, as `0xRRGGBBAA`.
        case swatch(UInt32)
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
    /// the Selected Result has one, and the Scope Tab would enter.
    let keyHint: String?
    /// What is left out of a line under the title that is too long.
    var subtitleTruncation = Truncation.middle

    /// What VoiceOver reads for the row: its title, the line under it and its
    /// Kind, said once where the line under the title ends with the Kind.
    var accessibilityLabel: String {
        let saysKind = subtitle.map { $0 == kindLabel || $0.hasSuffix(" · " + kindLabel) } ?? false
        return [title.text, subtitle, saysKind ? nil : kindLabel].compactMap { $0 }.joined(separator: ", ")
    }
}

/// The rows of the Results list, and what changes between two of them.
enum ResultRows {
    /// The symbol beside an answer, as on a calculator's key.
    static let answerSymbol = "equal.circle.fill"

    /// The symbol beside a Suggestion: a past Query to type again.
    static let suggestionSymbol = "arrow.uturn.backward.circle"

    /// The symbol beside what could not be done.
    static let failureSymbol = "exclamationmark.triangle"

    /// The symbol of a Scope, by the name the core gives it: Apple's own for what
    /// it searches, two pages for the clipboard history, as in Spotlight. The
    /// same is drawn for the Scope offered as a row and, once entered, before the
    /// field. A Scope this interface does not know yet takes the magnifying glass.
    static func scopeSymbol(_ label: String) -> String {
        switch label {
        case "Apps": return "square.grid.2x2"
        case "Files": return "doc"
        case "Folders": return "folder"
        case "Documents": return "doc.text"
        case "Images": return "photo"
        case "Videos": return "film"
        case "Audio": return "music.note"
        case "Settings pages": return "gearshape"
        case "Quicklinks": return IconProvider.webSearchSymbolName
        case "Snippets": return "text.insert"
        case "Open windows": return "macwindow.on.rectangle"
        case "Clipboard history": return "doc.on.doc"
        default: return unknownScopeSymbol
        }
    }

    /// The magnifying glass, before the field while no Scope is entered.
    static let unknownScopeSymbol = "magnifyingglass"

    /// The symbol beside a clipboard entry with no picture of its own, by what
    /// it is, or beside a notice about the clipboard history. What a Scope
    /// lists too has that Scope's symbol.
    static func clipboardSymbol(_ type: ClipboardEntryType?) -> String {
        switch type {
        // A colour's row draws the colour itself.
        case .text?, .colour?: return "text.alignleft"
        case .link?: return "link"
        case .email?: return "envelope"
        case .code?: return "chevron.left.forwardslash.chevron.right"
        case .image?: return scopeSymbol("Images")
        case .video?: return scopeSymbol("Videos")
        case .audio?: return scopeSymbol("Audio")
        case .document?: return scopeSymbol("Documents")
        case .folder?: return scopeSymbol("Folders")
        case .archive?: return "doc.zipper"
        case .app?: return scopeSymbol("Apps")
        case .file?: return scopeSymbol("Files")
        case nil: return "doc.on.clipboard"
        }
    }

    /// The rows for `results` and `query`: one for each Result listed (an
    /// answer drawn in the field has none), with the one at `selectedIndex`
    /// selected and saying what `failure` it had, if any, the Command
    /// `confirming` asking its question, the shortcuts
    /// shown when `showsShortcuts`, and paths inside `home` written from `~`.
    static func make(
        results: [SearchResult], query: String, selectedIndex: Int?, confirming: SearchResult?,
        failure: ActionFailure? = nil, showsShortcuts: Bool, home: String, now: Date = Date()
    ) -> [ResultRow] {
        let listed = SearchView.listedRows(results, query: query)
        let first = listed.first?.offset ?? 0
        let tabEnters = SearchModel.scopeForTab(in: results, selectedIndex: selectedIndex)
        return listed.map { offset, result in
            let question = SearchView.question(for: result, confirming: confirming)
            let isSelected = offset == selectedIndex && result.isChoosable
            let failed = offset == selectedIndex ? failure : nil
            return ResultRow(
                offset: offset,
                title: title(of: result, question: failed?.what ?? question?.question),
                subtitle: failed?.why ?? question?.hint
                    ?? SearchView.subtitle(for: result, home: home, now: now),
                truncation: result.kind == .app && failed == nil ? .tail : .middle,
                kindLabel: result.kind.label,
                icon: failed == nil ? icon(of: result) : .symbol(failureSymbol),
                isSelected: isSelected,
                showsShortcutColumn: showsShortcuts,
                shortcut: showsShortcuts && result.isChoosable
                    ? SearchView.rowShortcut(position: offset - first) : nil,
                // Only on the Selected Result, and on the Scope Tab would enter;
                // not while a Command asks first,
                // which says what Return does under its question, nor on a row
                // that failed, nor while Command is held and the shortcuts show.
                keyHint: (isSelected || offset == tabEnters) && !showsShortcuts && question == nil
                    && failed == nil ? keyHint(for: result) : nil,
                subtitleTruncation: result.kind == .snippet && failed == nil ? .tail : .middle)
        }
    }

    /// The keys for what can be done with `result`, as Command-K lists its
    /// actions (ADR 0004: the actions follow from the core's Kind): what
    /// Return does; Command-K when it lists more than that; and, where
    /// learning put the Result, the key that forgets it. A Scope offered names
    /// Tab, which enters it whether or not it is selected. Nil for a notice
    /// that cannot be chosen.
    static func keyHint(for result: SearchResult) -> String? {
        let actions = ResultAction.actions(for: result)
        guard actions.first == .choose else { return nil }
        if result.kind == .scope { return "⇥ " + ResultAction.keyHintWord(for: result) }
        var keys = ["↵ " + ResultAction.keyHintWord(for: result)]
        if actions.count > 1 { keys.append("⌘K Actions") }
        if result.isForgettable { keys.append(SearchView.forgetHint) }
        return keys.joined(separator: " · ")
    }

    static func title(of result: SearchResult, question: String?) -> ResultRow.Title {
        if let question { return .question(question) }
        if !result.isChoosable { return .notice(result.name) }
        if let lead = result.lead { return .lead(lead, result.name) }
        if let words = result.words { return .words(result.name, words) }
        return result.kind == .answer ? .answer(result.name) : .plain(result.name)
    }

    static func icon(of result: SearchResult) -> ResultRow.Icon {
        switch result.kind {
        // Also of the notice that there are none yet.
        case .quicklink: return .symbol(IconProvider.webSearchSymbolName)
        case .snippet: return .symbol(scopeSymbol("Snippets"))
        // Without a window, it says that none is open or asks to read them.
        case .window:
            return result.windowID == 0
                ? .symbol(scopeSymbol("Open windows")) : .workspace(.window, result.locator)
        // A notice that names an Item that is gone, which has no icon any more.
        case let kind where kind.isItem && !result.isChoosable: return .symbol(failureSymbol)
        case .answer: return .answerSymbol
        case .clipboard:
            if case .colour(let colour)? = result.clipboard?.type { return .swatch(colour) }
            return .clipboard(
                result.clipboard, fallback: clipboardSymbol(result.clipboard?.type))
        case .suggestion: return .suggestionSymbol
        case .webSearch: return .symbol(IconProvider.webSearchSymbolName)
        case .scope: return .symbol(scopeSymbol(result.name))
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
