import AppKit
import CoreText
import SwiftUI

/// The contents of the search window: the Query field and the ranked Results
/// under it. It shows the model's Results in the order the core gave them and
/// decides nothing about them (ADR 0004), only how to draw them: an Instant
/// Answer that fits is drawn in the field after the Query, the rest as rows; a
/// Scope the core chose is drawn as a chip before the field, which then holds
/// only the words after it; and the Completion is drawn in grey after the Query.
public struct SearchView: View {
    public static let width: CGFloat = 680
    static let fieldHeight: CGFloat = 56
    static let rowHeight: CGFloat = 44
    static let visibleRows = 8
    static let listPadding: CGFloat = 6
    /// The height of the line naming the Result the list Command-K opened is
    /// about, above its entries.
    static let listHeadingHeight: CGFloat = 30
    static let separatorHeight: CGFloat = 1
    static let cornerRadius: CGFloat = 14
    /// The space at both ends of the field's row, the magnifying glass's width
    /// and the space between the glass and the field.
    static let fieldPadding: CGFloat = 18
    static let glassWidth: CGFloat = 24
    static let glassSpacing: CGFloat = 12
    /// The space between a Scope's chip and the field after it.
    static let chipSpacing: CGFloat = 8
    /// The width of the Query field: the window less the space at both ends,
    /// the magnifying glass and the space after it.
    static let fieldWidth: CGFloat = width - 2 * fieldPadding - glassWidth - glassSpacing

    /// The font of the Query, and of an answer drawn after it.
    static var fieldFont: NSFont { .systemFont(ofSize: 24, weight: .regular) }
    /// The font of an answer's note drawn at the right of the field: caption size.
    static var noteFont: NSFont { .systemFont(ofSize: 10) }
    /// Written between the Query and an answer drawn after it, as in
    /// "120 + 15%  = 138": a gap, then the equals sign.
    static let answerGap = "  "
    static let answerSeparator = answerGap + "= "
    /// How far from its left edge a borderless text field starts its text.
    static let fieldTextInset: CGFloat = 2
    /// Kept clear after an answer drawn in the field, before the field's right edge.
    static let answerEndPadding: CGFloat = 12
    /// Kept clear between an answer drawn in the field and its note.
    static let noteGap: CGFloat = 20
    /// The words a note uses to warn that an exchange rate is old. Such an
    /// answer stays a row, where its note is shown in full.
    static let oldRateWarning = "older than the others"

    /// A Result listed as a row, with its position in the model's Results.
    typealias ListedRow = (offset: Int, element: SearchResult)

    @ObservedObject var model: SearchModel
    let icons: IconProvider
    /// The home folder, written as `~` in the folder shown under a file or folder.
    let home: String
    /// The position of the Result the pointer last selected, so the list does
    /// not scroll under the pointer.
    @State private var pointerSelection: Int? = nil

    /// A view of `model`, with icons from `icons`, writing paths inside `home` from `~`.
    public init(model: SearchModel, icons: IconProvider, home: String = NSHomeDirectory()) {
        self.model = model
        self.icons = icons
        self.home = home
    }

    /// The line under a Result's name: for a file or folder, the folder it is in,
    /// with the home folder written as `~` (as in `~/Documents/Taxes`); for an
    /// answer, its note, such as the date of the exchange rates; for a clipboard
    /// entry, the app it was copied from and how long before `now` ("Mail · 5
    /// min ago"), after "Pinned" if it is pinned; for a notice, its hint; for
    /// the web search, its search engine; nil for an app and a Command.
    static func subtitle(for result: SearchResult, home: String, now: Date = Date()) -> String? {
        switch result.kind {
        case .app, .settingsPage, .command: return nil
        case .answer, .suggestion, .webSearch: return result.note
        case .clipboard:
            guard let entry = result.clipboard else { return result.note }
            return clipboardSubtitle(entry, now: now)
        case .file, .folder: break
        }
        let parent = (result.locator as NSString).deletingLastPathComponent
        let home = home.hasSuffix("/") && home.count > 1 ? String(home.dropLast()) : home
        if parent == home { return "~" }
        if parent.hasPrefix(home + "/") {
            return "~" + String(parent.dropFirst(home.count))
        }
        return parent
    }

    /// Shown at the right of the selected row when what was learned put it
    /// there: the key that forgets it.
    static let forgetHint = "⇧⌘⌫ Forget"

    /// What the row of `result` asks while it is the Command `confirming`, which
    /// asks before it runs: its question in place of its name, and under it what
    /// Return and Esc do now. Nil for every other row.
    static func question(
        for result: SearchResult, confirming: SearchResult?
    ) -> SystemCommand.Confirmation? {
        guard let confirming, result.isSame(as: confirming) else { return nil }
        return SystemCommand(result)?.confirmation
    }

    /// The line under a clipboard entry: "Pinned" if it is, the app it was
    /// copied from if known, and how long before `now` it was copied, joined by
    /// " · ".
    static func clipboardSubtitle(_ entry: ClipboardDetails, now: Date) -> String {
        var parts: [String] = []
        if entry.isPinned { parts.append("Pinned") }
        if let app = entry.sourceApp { parts.append(app) }
        parts.append(timeAgo(entry.copiedAt, now: now))
        return parts.joined(separator: " · ")
    }

    /// How long before `now` `time` was, in words: "just now" within a minute
    /// (or for a time after `now`), then "5 min ago", "1 hour ago", "3 hours
    /// ago", "yesterday" from 24 hours and "4 days ago" from 48.
    static func timeAgo(_ time: Date, now: Date) -> String {
        let minutes = Int(now.timeIntervalSince(time) / 60)
        if minutes < 1 { return "just now" }
        if minutes < 60 { return "\(minutes) min ago" }
        let hours = minutes / 60
        if hours < 24 { return hours == 1 ? "1 hour ago" : "\(hours) hours ago" }
        let days = hours / 24
        return days == 1 ? "yesterday" : "\(days) days ago"
    }

    /// The height of the window for `resultCount` Results, and whether it shows
    /// the "No matches" line instead.
    static func height(resultCount: Int, showsNoMatches: Bool) -> CGFloat {
        if resultCount > 0 {
            return fieldHeight + separatorHeight + listHeight(resultCount: resultCount)
        }
        if showsNoMatches {
            return fieldHeight + separatorHeight + rowHeight
        }
        return fieldHeight
    }

    static func listHeight(resultCount: Int) -> CGFloat {
        CGFloat(min(resultCount, visibleRows)) * rowHeight + 2 * listPadding
    }

    /// What the empty search field says: what can be searched, which a Scope's
    /// chip narrows ("Search files").
    static func placeholder(chip: ChosenScope?) -> String {
        guard let chip else { return "Search apps and files" }
        return "Search " + chip.label.lowercased()
    }

    /// The height of the window showing the list Command-K opened, of
    /// `actionEntries` entries, under its heading.
    static func height(actionEntries: Int) -> CGFloat {
        fieldHeight + separatorHeight + listHeadingHeight + listHeight(resultCount: actionEntries)
    }

    /// The height of the window showing `results` for `query`, or `actionList`
    /// in their place while it is open.
    static func height(results: [SearchResult], query: String, actionList: ActionList?)
        -> CGFloat
    {
        if let actionList { return height(actionEntries: actionList.count) }
        let showsNoMatches =
            results.isEmpty && !query.trimmingCharacters(in: .whitespaces).isEmpty
        // An answer drawn in the field takes no row.
        let rows = listedRows(results, query: query).count
        return height(resultCount: rows, showsNoMatches: showsNoMatches)
    }

    /// The line above the list Command-K opened: the name of the Result it is
    /// about, or, while it lists the apps, what choosing one does.
    static func title(of list: ActionList) -> String {
        list.isOpenWith ? "Open “\(list.result.name)” With" : list.result.name
    }

    /// Whether the window says that a typed Query found nothing.
    static func showsNoMatches(_ model: SearchModel) -> Bool {
        model.results.isEmpty && !model.query.trimmingCharacters(in: .whitespaces).isEmpty
    }

    /// The width `text` takes on one line in `font`.
    static func textWidth(_ text: String, font: NSFont) -> CGFloat {
        NSAttributedString(string: text, attributes: [.font: font]).size().width
    }

    /// Where an answer drawn after `query` ends, from the field's left edge.
    static func answerEnd(query: String, answer: String, font: NSFont) -> CGFloat {
        fieldTextInset + textWidth(query + answerSeparator + answer, font: font)
    }

    /// Whether "Query  = answer" fits on one line in a field `width` wide, in
    /// `font`, with room to spare before the field's right edge. Never for an
    /// empty Query: an answer is only ever drawn after one.
    static func answerFits(query: String, answer: String, font: NSFont, width: CGFloat) -> Bool {
        guard !query.isEmpty else { return false }
        return answerEnd(query: query, answer: answer, font: font) + answerEndPadding <= width
    }

    /// Whether an answer's `note`, in `noteFont`, also fits at the right of a
    /// field `width` wide, clear of "Query  = answer" drawn in `font`.
    static func noteFits(
        query: String, answer: String, note: String, font: NSFont, noteFont: NSFont,
        width: CGFloat
    ) -> Bool {
        guard answerFits(query: query, answer: answer, font: font, width: width) else {
            return false
        }
        let end = answerEnd(query: query, answer: answer, font: font)
        return end + noteGap + textWidth(note, font: noteFont) <= width
    }

    /// The first Result when it is drawn in the field after the Query instead
    /// of as a row: an Instant Answer that fits. Nil when the first Result is
    /// anything else, a recalled calculation (one of the list `=` shows), a
    /// notice that cannot be chosen (what `=` shows while no calculation is
    /// kept), or an answer whose note warns that an exchange rate is old.
    static func inlineAnswer(in results: [SearchResult], query: String) -> SearchResult? {
        guard let first = results.first, first.kind == .answer, first.lead == nil,
            first.isChoosable, first.note?.contains(oldRateWarning) != true,
            answerFits(query: query, answer: first.name, font: fieldFont, width: fieldWidth)
        else { return nil }
        return first
    }

    /// The Results listed as rows, each with its position in `results`: all of
    /// them, or all but the first when it is drawn in the field.
    static func listedRows(_ results: [SearchResult], query: String) -> [ListedRow] {
        let inField = inlineAnswer(in: results, query: query) == nil ? 0 : 1
        return Array(results.enumerated().dropFirst(inField))
    }

    /// The most rows that have a shortcut: Command-1 to Command-9.
    static let rowsWithShortcuts = 9

    /// How a row's shortcut is drawn.
    static var shortcutFont: NSFont { .monospacedDigitSystemFont(ofSize: 12, weight: .medium) }

    /// The width of the column at the right of every row that holds its
    /// shortcut while Command is held, as a menu holds its keys. A row without
    /// one keeps the column empty, so the shortcuts line up, and so do the
    /// Kind tags beside them, whatever their word.
    static let shortcutColumnWidth: CGFloat = 22

    /// The shortcut that opens the row at `position` among the rows listed,
    /// counted from 0: "⌘1" to "⌘9" for the first nine, nil after them.
    static func rowShortcut(position: Int) -> String? {
        guard (0..<rowsWithShortcuts).contains(position) else { return nil }
        return "⌘\(position + 1)"
    }

    /// The position in `results` of the Result on row `number`, counted from
    /// 1 among the rows listed for `query` (an answer drawn in the field has
    /// no row); nil when there is no such row or it has no shortcut.
    static func resultIndex(ofRow number: Int, in results: [SearchResult], query: String) -> Int? {
        let rows = listedRows(results, query: query)
        guard (1...rowsWithShortcuts).contains(number), number <= rows.count else { return nil }
        return rows[number - 1].offset
    }

    /// The row, of `rowCount`, that a point `y` below the top of the first row
    /// is over; nil above the first row or below the last.
    static func row(atY y: CGFloat, rowCount: Int) -> Int? {
        guard y >= 0 else { return nil }
        let row = Int(y / rowHeight)
        return row < rowCount ? row : nil
    }

    public var body: some View {
        let answer = Self.inlineAnswer(in: model.results, query: model.query)
        let rows = Self.listedRows(model.results, query: model.query)
        VStack(spacing: 0) {
            HStack(spacing: Self.glassSpacing) {
                Image(systemName: "magnifyingglass")
                    .font(.system(size: 20, weight: .medium))
                    .foregroundStyle(.secondary)
                    .frame(width: Self.glassWidth)
                HStack(spacing: Self.chipSpacing) {
                    if let chip = model.chip {
                        ScopeChip(label: chip.label)
                    }
                    QueryField(
                        model: model, inlineAnswer: fieldAnswer(answer),
                        completion: answer == nil ? model.completion : "")
                }
            }
            .padding(.horizontal, Self.fieldPadding)
            .frame(height: Self.fieldHeight)

            if let actionList = model.actionList {
                separator
                actionListView(actionList)
            } else if !rows.isEmpty {
                separator
                resultList(rows)
            } else if Self.showsNoMatches(model) {
                separator
                Text("No matches")
                    .font(.system(size: 14))
                    .foregroundStyle(.secondary)
                    .padding(.leading, Self.fieldPadding + Self.glassWidth + Self.glassSpacing)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .frame(height: Self.rowHeight)
            }
        }
        .frame(
            width: Self.width,
            height: Self.height(
                results: model.results, query: model.query, actionList: model.actionList),
            alignment: .top
        )
        .background(Color(nsColor: .windowBackgroundColor))
        .clipShape(RoundedRectangle(cornerRadius: Self.cornerRadius, style: .continuous))
        .overlay(
            RoundedRectangle(cornerRadius: Self.cornerRadius, style: .continuous)
                .strokeBorder(Color(nsColor: .separatorColor), lineWidth: 1)
        )
    }

    private var separator: some View {
        Rectangle()
            .fill(Color(nsColor: .separatorColor))
            .frame(height: Self.separatorHeight)
    }

    /// What the field draws after the Query for `answer`: its text, its note if
    /// that fits too, and whether it is the selected Result.
    private func fieldAnswer(_ answer: SearchResult?) -> QueryTextField.InlineAnswer? {
        guard let answer else { return nil }
        let note = answer.note.flatMap { note in
            Self.noteFits(
                query: model.query, answer: answer.name, note: note, font: Self.fieldFont,
                noteFont: Self.noteFont, width: Self.fieldWidth) ? note : nil
        }
        // An answer in the field is always the first Result.
        return QueryTextField.InlineAnswer(
            text: answer.name, note: note, isSelected: model.selectedIndex == 0)
    }

    private func resultList(_ rows: [ListedRow]) -> some View {
        ScrollViewReader { proxy in
            ScrollView(.vertical) {
                LazyVStack(spacing: 0) {
                    ForEach(rows, id: \.offset) { index, result in
                        let question = Self.question(for: result, confirming: model.confirming)
                        // A notice that cannot be chosen is never drawn as chosen.
                        ResultRowView(
                            result: result,
                            subtitle: question?.hint ?? Self.subtitle(for: result, home: home),
                            question: question?.question,
                            showsShortcuts: model.showsRowShortcuts,
                            // A notice that cannot be chosen has no shortcut either.
                            shortcut: model.showsRowShortcuts && result.isChoosable
                                ? Self.rowShortcut(position: index - (rows.first?.offset ?? 0))
                                : nil,
                            icons: icons,
                            isSelected: index == model.selectedIndex && result.isChoosable
                        )
                        .id(index)
                    }
                }
                // Over the rows, to take the pointer and clicks; the scroll wheel
                // passes through it to the list.
                .overlay {
                    RowPointer(
                        rowCount: rows.count,
                        moved: { row in pointerMoved(to: rows[row].offset) },
                        clicked: { row in model.activate(at: rows[row].offset) })
                }
                .padding(.horizontal, 8)
                .padding(.vertical, Self.listPadding)
            }
            // Hidden even with more rows than fit: a scroller would take a gutter
            // from every row when a mouse is attached; the arrows, the scroll
            // wheel and the trackpad scroll the list.
            .scrollIndicators(.never)
            .frame(height: Self.listHeight(resultCount: rows.count))
            .onChange(of: model.selectedIndex) { _, selected in
                let chosenByPointer = selected == pointerSelection
                pointerSelection = nil
                // A row the pointer chose is under it already; scrolling would
                // move it away.
                guard let selected, !chosenByPointer else { return }
                // An answer drawn in the field has no row: the list goes to its top.
                proxy.scrollTo(max(selected, rows.first?.offset ?? 0))
            }
        }
    }

    /// The list Command-K opened, in place of the Results: a line naming the
    /// Result it is about, then what can be done with it, or the apps that can
    /// open it, each with its own row.
    private func actionListView(_ list: ActionList) -> some View {
        VStack(spacing: 0) {
            Text(Self.title(of: list))
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .truncationMode(.middle)
                .padding(.horizontal, Self.fieldPadding)
                .frame(maxWidth: .infinity, alignment: .leading)
                .frame(height: Self.listHeadingHeight, alignment: .bottom)
            ScrollViewReader { proxy in
                ScrollView(.vertical) {
                    LazyVStack(spacing: 0) {
                        ForEach(0..<list.count, id: \.self) { index in
                            actionRow(list, at: index)
                                .id(index)
                        }
                    }
                    .overlay {
                        RowPointer(
                            rowCount: list.count,
                            moved: { model.selectEntry(at: $0) },
                            clicked: { model.chooseEntry(at: $0) })
                    }
                    .padding(.horizontal, 8)
                    .padding(.vertical, Self.listPadding)
                }
                .scrollIndicators(.never)
                .frame(height: Self.listHeight(resultCount: list.count))
                .onChange(of: list.selectedIndex) { _, selected in
                    proxy.scrollTo(selected)
                }
            }
        }
    }

    /// The row of the entry at `index` of `list`: an action with its keys, or
    /// an app that can open the Result, with its icon.
    private func actionRow(_ list: ActionList, at index: Int) -> ActionRowView {
        let isSelected = index == list.selectedIndex
        if list.isOpenWith {
            let app = list.apps[index]
            let asResult = SearchResult(name: app.name, locator: app.path, kind: .app, tier: nil)
            return ActionRowView(
                title: app.name, icon: .picture(icons.icon(for: asResult)),
                detail: app.isDefault ? .tag("Default") : nil, isSelected: isSelected)
        }
        let action = list.actions[index]
        // Open With, which has no keys, lists more.
        var detail = ActionRowView.Detail.more
        if let keys = action.shortcut { detail = .keys(keys) }
        return ActionRowView(
            title: action.title(for: list.result), icon: .symbol(action.symbol), detail: detail,
            isSelected: isSelected)
    }

    /// The pointer moved onto the row of the Result at `index`.
    private func pointerMoved(to index: Int) {
        guard model.selectedIndex != index else { return }
        pointerSelection = index
        model.select(at: index)
    }
}

/// A Scope the Query is narrowed to, drawn before the search field: what it
/// lists, in the accent colour on a tinted capsule. Backspace at the start of
/// the field removes it.
private struct ScopeChip: View {
    let label: String

    var body: some View {
        Text(label)
            .font(.system(size: 15, weight: .medium))
            .foregroundStyle(Color.accentColor)
            .lineLimit(1)
            .fixedSize()
            .padding(.horizontal, 9)
            .padding(.vertical, 4)
            .background(Capsule().fill(Color.accentColor.opacity(0.16)))
    }
}

private struct ResultRowView: View {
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

    let result: SearchResult
    let subtitle: String?
    /// The question a Command asks before it runs, drawn in place of its name.
    let question: String?
    /// Whether Command is held, so the row keeps a column at its right for
    /// its shortcut.
    let showsShortcuts: Bool
    /// The shortcut that opens the row, shown while Command is held; nil
    /// after the ninth row and for a notice that cannot be chosen.
    let shortcut: String?
    let icons: IconProvider
    let isSelected: Bool

    private var isAnswer: Bool { result.kind == .answer }

    var body: some View {
        HStack(spacing: 12) {
            icon
                .frame(width: 28, height: 28)
            VStack(alignment: .leading, spacing: 1) {
                title
                    .lineLimit(1)
                    // A file's name keeps its end, where its extension is, as in
                    // Finder; a long answer keeps both its ends.
                    .truncationMode(result.kind == .app ? .tail : .middle)
                if let subtitle {
                    Text(subtitle)
                        .font(.system(size: 11.5))
                        .lineLimit(1)
                        .truncationMode(.middle)
                        .foregroundStyle(isSelected ? Color.white.opacity(0.85) : Color.secondary)
                }
            }
            Spacer(minLength: 12)
            // Only on the selected row, the way to undo what was learned, where
            // learning visibly put the Result; not while a Command asks first,
            // nor while Command is held and the shortcuts show.
            if !showsShortcuts && isSelected && result.isForgettable && question == nil {
                Text(SearchView.forgetHint)
                    .font(.system(size: 11))
                    .foregroundStyle(Color.white.opacity(0.8))
                    .layoutPriority(1)
            }
            Text(result.kind.label)
                .font(.system(size: 11, weight: .medium))
                .foregroundStyle(isSelected ? Color.white.opacity(0.9) : Color.secondary)
                .padding(.horizontal, 7)
                .padding(.vertical, 2)
                .background(
                    Capsule().fill(isSelected ? Color.white.opacity(0.2) : Color.primary.opacity(0.09))
                )
                .layoutPriority(1)
            // While Command is held, the shortcut that opens the row, at its
            // right edge as in a menu, in a column every row keeps.
            if showsShortcuts {
                Text(shortcut ?? "")
                    .font(Font(SearchView.shortcutFont as CTFont))
                    .foregroundStyle(isSelected ? Color.white.opacity(0.85) : Color.secondary)
                    .frame(width: SearchView.shortcutColumnWidth, alignment: .trailing)
                    .layoutPriority(1)
            }
        }
        .padding(.horizontal, 10)
        .frame(height: SearchView.rowHeight)
        .background(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .fill(isSelected ? Color.accentColor : Color.clear)
        )
        .contentShape(Rectangle())
    }

    /// The row's first line. A live answer is what the person came for: large
    /// and bold. A recalled calculation is one of a list, at the size of any
    /// other row: its lead (the Query and an equals sign) quiet, its answer bold.
    /// The web search reads the same way: "Search the web for" quiet, the Query
    /// bold. A notice that cannot be chosen is plain text at that size.
    private var title: Text {
        let strong = isSelected ? Color.white : Color.primary
        if let question {
            return Text(question).font(.system(size: 15, weight: .semibold))
                .foregroundStyle(strong)
        }
        if !result.isChoosable {
            return Text(result.name).font(.system(size: 15, weight: .medium))
                .foregroundStyle(strong)
        }
        if let lead = result.lead {
            let quiet = isSelected ? Color.white.opacity(0.85) : Color.secondary
            return Text(lead + " ").font(.system(size: 15)).foregroundStyle(quiet)
                + Text(result.name).font(.system(size: 15, weight: .bold)).foregroundStyle(strong)
        }
        return Text(result.name)
            .font(
                isAnswer
                    ? Font.system(size: 20, weight: .bold).monospacedDigit()
                    : Font.system(size: 15)
            )
            .foregroundStyle(strong)
    }

    @ViewBuilder private var icon: some View {
        if isAnswer {
            Image(systemName: Self.answerSymbol)
                .resizable()
                .scaledToFit()
                .padding(1)
                .foregroundStyle(isSelected ? Color.white : Color.accentColor)
        } else if result.kind == .clipboard {
            clipboardIcon
        } else if result.kind == .suggestion {
            // Drawn here rather than as an image, so it turns white with the
            // text beside it when the row is selected.
            Image(systemName: Self.suggestionSymbol)
                .resizable()
                .scaledToFit()
                .padding(1)
                .foregroundStyle(isSelected ? Color.white : Color.secondary)
        } else if let command = SystemCommand(result) {
            symbol(command.symbol)
        } else if result.kind == .webSearch {
            symbol(IconProvider.webSearchSymbolName)
        } else {
            // Asked for here, as the row is drawn, so only rows on screen fetch icons.
            Image(nsImage: icons.icon(for: result))
                .resizable()
                .interpolation(.high)
        }
    }
}

extension ResultRowView {
    /// The symbol `name` in place of an icon: white on the selected row, grey
    /// on any other.
    fileprivate func symbol(_ name: String) -> some View {
        Image(systemName: name)
            .resizable()
            .scaledToFit()
            .padding(4)
            .foregroundStyle(isSelected ? Color.white : Color.secondary)
    }

    /// A clipboard entry's picture, a thumbnail of an image or its first file's
    /// icon, asked for as the row is drawn; otherwise a symbol for what it holds.
    @ViewBuilder fileprivate var clipboardIcon: some View {
        if let entry = result.clipboard, let picture = icons.clipboardIcon(for: entry) {
            Image(nsImage: picture)
                .resizable()
                .interpolation(.high)
                .scaledToFit()
                .clipShape(RoundedRectangle(cornerRadius: entry.content == .image ? 4 : 0))
        } else {
            symbol(Self.clipboardSymbol(result.clipboard?.content))
        }
    }
}

/// One entry of the list Command-K opens: an action, or an app to open the
/// Result with.
private struct ActionRowView: View {
    enum Icon {
        /// A symbol, drawn white when selected and grey otherwise.
        case symbol(String)
        /// An app's icon.
        case picture(NSImage)
    }

    /// What is shown at the right of the row.
    enum Detail {
        /// The keys that do the action at once, such as "⌘↩".
        case keys(String)
        /// A chevron: choosing the entry lists more, as Open With does.
        case more
        /// A word in a tag, such as "Default" beside the default app.
        case tag(String)
    }

    let title: String
    let icon: Icon
    let detail: Detail?
    let isSelected: Bool

    var body: some View {
        HStack(spacing: 12) {
            iconView
                .frame(width: 22, height: 22)
                .frame(width: 28, height: 28)
            Text(title)
                .font(.system(size: 14))
                .lineLimit(1)
                .truncationMode(.middle)
                .foregroundStyle(isSelected ? Color.white : Color.primary)
            Spacer(minLength: 12)
            detailView
        }
        .padding(.horizontal, 10)
        .frame(height: SearchView.rowHeight)
        .background(
            RoundedRectangle(cornerRadius: 8, style: .continuous)
                .fill(isSelected ? Color.accentColor : Color.clear)
        )
        .contentShape(Rectangle())
    }

    @ViewBuilder private var iconView: some View {
        switch icon {
        case .symbol(let name):
            Image(systemName: name)
                .resizable()
                .scaledToFit()
                .padding(2)
                .foregroundStyle(isSelected ? Color.white : Color.secondary)
        case .picture(let image):
            Image(nsImage: image)
                .resizable()
                .interpolation(.high)
        }
    }

    @ViewBuilder private var detailView: some View {
        let quiet = isSelected ? Color.white.opacity(0.85) : Color.secondary
        switch detail {
        case .keys(let keys)?:
            Text(keys)
                .font(.system(size: 12, weight: .medium))
                .foregroundStyle(quiet)
                .layoutPriority(1)
        case .more?:
            Image(systemName: "chevron.right")
                .font(.system(size: 11, weight: .semibold))
                .foregroundStyle(quiet)
        case .tag(let word)?:
            Text(word)
                .font(.system(size: 11, weight: .medium))
                .foregroundStyle(isSelected ? Color.white.opacity(0.9) : Color.secondary)
                .padding(.horizontal, 7)
                .padding(.vertical, 2)
                .background(
                    Capsule().fill(
                        isSelected ? Color.white.opacity(0.2) : Color.primary.opacity(0.09)))
                .layoutPriority(1)
        case nil:
            EmptyView()
        }
    }
}

/// The editable Query field: an AppKit text field, so it takes the keyboard the
/// way every Mac text field does, with the arrow keys, Return, Esc, Tab and a
/// Backspace at its start passed to the model. It holds the model's field text:
/// the Query, or the words after a Scope shown as a chip.
struct QueryField: NSViewRepresentable {
    @ObservedObject var model: SearchModel
    /// The Instant Answer drawn after the Query, if any.
    let inlineAnswer: QueryTextField.InlineAnswer?
    /// The Completion drawn in grey after the Query; empty draws none.
    let completion: String

    /// The placeholder drawn while the field is empty, saying what is searched.
    static func placeholder(_ text: String) -> NSAttributedString {
        // A plain placeholderString draws almost as dark as typed text offscreen and
        // on some systems; a fainter colour keeps it from reading as a Query.
        NSAttributedString(
            string: text,
            attributes: [
                .foregroundColor: NSColor.tertiaryLabelColor,
                .font: SearchView.fieldFont,
            ])
    }

    func makeCoordinator() -> Coordinator {
        Coordinator(model: model)
    }

    func makeNSView(context: Context) -> QueryTextField {
        let field = QueryTextField()
        field.isBordered = false
        field.isBezeled = false
        field.drawsBackground = false
        field.focusRingType = .none
        field.font = SearchView.fieldFont
        field.textColor = .labelColor
        field.placeholderAttributedString = Self.placeholder(
            SearchView.placeholder(chip: model.chip))
        field.usesSingleLineMode = true
        field.lineBreakMode = .byTruncatingTail
        field.cell?.wraps = false
        field.cell?.isScrollable = true
        // Typing is undone and redone with Command-Z and Shift-Command-Z, which
        // the panel sends to the field.
        field.cell?.allowsUndo = true
        field.setContentHuggingPriority(.defaultLow, for: .horizontal)
        field.setContentCompressionResistancePriority(.defaultLow, for: .horizontal)
        field.stringValue = model.fieldText
        field.delegate = context.coordinator
        field.inlineAnswer = inlineAnswer
        field.completion = completion
        return field
    }

    func updateNSView(_ field: QueryTextField, context: Context) {
        context.coordinator.model = model
        let placeholder = SearchView.placeholder(chip: model.chip)
        if field.placeholderAttributedString?.string != placeholder {
            field.placeholderAttributedString = Self.placeholder(placeholder)
        }
        let text = model.fieldText
        if field.stringValue != text {
            field.replaceText(with: text)
        }
        field.inlineAnswer = inlineAnswer
        field.completion = completion
    }

    @MainActor
    final class Coordinator: NSObject, NSTextFieldDelegate {
        var model: SearchModel

        init(model: SearchModel) {
            self.model = model
        }

        func controlTextDidChange(_ notification: Notification) {
            guard let field = notification.object as? NSTextField else { return }
            model.edit(fieldText: field.stringValue)
        }

        func control(
            _ control: NSControl, textView: NSTextView, doCommandBy selector: Selector
        ) -> Bool {
            switch selector {
            // Backspace with the caret at the start removes a Scope's chip;
            // anywhere else it deletes as usual.
            case #selector(NSResponder.deleteBackward(_:)):
                let atStart = textView.selectedRange() == NSRange(location: 0, length: 0)
                return atStart && model.removeScope()
            // Tab types the Completion; with none, it does nothing, so the
            // field keeps the keyboard.
            case #selector(NSResponder.insertTab(_:)),
                #selector(NSResponder.insertBacktab(_:)):
                model.acceptCompletion()
            case #selector(NSResponder.moveUp(_:)):
                model.selectPrevious()
            case #selector(NSResponder.moveDown(_:)):
                model.selectNext()
            case #selector(NSResponder.insertNewline(_:)):
                model.openSelection()
            // Option-Return: a clipboard entry is pasted with its formatting.
            case #selector(NSResponder.insertNewlineIgnoringFieldEditor(_:)):
                model.openSelection(keepingFormatting: true)
            case #selector(NSResponder.cancelOperation(_:)):
                model.cancel()
            default:
                return false
            }
            return true
        }
    }
}

/// The text field the Query is typed into; the panel finds it by its class to
/// focus it. It draws an Instant Answer that fits after the Query, in grey and
/// outside the Query's text ("120 + 15%  = 138"), with the answer's note small
/// at its right when there is room; or else the Completion, in grey right
/// after the Query ("ter" then "minal").
public final class QueryTextField: NSTextField {
    /// An Instant Answer drawn after the Query, instead of as a row.
    struct InlineAnswer: Equatable {
        /// The answer's text.
        var text: String
        /// Its note, drawn small at the right of the field; nil when it has
        /// none or the note does not fit.
        var note: String?
        /// Whether the answer is the selected Result, which Return copies; it
        /// is then drawn in the accent colour.
        var isSelected: Bool
    }

    /// The answer drawn after the Query; nil draws none.
    var inlineAnswer: InlineAnswer? {
        didSet {
            // Drawn again even when unchanged: the Query before it may have changed.
            if inlineAnswer != nil || oldValue != nil { needsDisplay = true }
        }
    }

    /// The Completion drawn after the Query when no answer is; empty draws none.
    var completion: String = "" {
        didSet {
            if completion != oldValue || !completion.isEmpty { needsDisplay = true }
        }
    }

    /// Puts `text` in the field in place of what it holds, with the caret after
    /// it, as when a Scope becomes a chip or a Completion is typed. What the
    /// field held cannot be brought back with Undo: it is no longer the Query.
    func replaceText(with text: String) {
        stringValue = text
        guard let editor = currentEditor() else { return }
        editor.selectedRange = NSRange(location: (text as NSString).length, length: 0)
        editor.undoManager?.removeAllActions()
    }

    override public func draw(_ dirtyRect: NSRect) {
        super.draw(dirtyRect)
        guard let font, let end = queryEnd(font: font) else { return }
        guard let answer = inlineAnswer else {
            if !completion.isEmpty {
                let shown = NSAttributedString(
                    string: completion,
                    attributes: [.font: font, .foregroundColor: NSColor.tertiaryLabelColor])
                drawLine(shown, from: end.x, baseline: end.baseline, font: font)
            }
            return
        }
        let colour: NSColor = answer.isSelected ? .controlAccentColor : .secondaryLabelColor
        let shown = NSAttributedString(
            string: SearchView.answerSeparator + answer.text,
            attributes: [.font: font, .foregroundColor: colour])
        drawLine(shown, from: end.x, baseline: end.baseline, font: font)

        guard let note = answer.note else { return }
        let noteFont = SearchView.noteFont
        let noted = NSAttributedString(
            string: note,
            attributes: [.font: noteFont, .foregroundColor: NSColor.tertiaryLabelColor])
        let noteStart = bounds.maxX - noted.size().width
        // Its room was measured before the field laid out the Query; it is
        // drawn only if it is still clear of the answer.
        guard noteStart >= end.x + shown.size().width + SearchView.noteGap else { return }
        drawLine(noted, from: noteStart, baseline: end.baseline, font: noteFont)
    }

    /// Whether `point`, in the window's coordinates, is on the inline answer:
    /// from its equals sign to its end, over the field's height. The gap
    /// before it belongs to the Query, so a click there places the caret.
    func inlineAnswerContains(windowPoint point: NSPoint) -> Bool {
        guard let answer = inlineAnswer, let font, let end = queryEnd(font: font) else {
            return false
        }
        let gap = SearchView.textWidth(SearchView.answerGap, font: font)
        let width = SearchView.textWidth(SearchView.answerSeparator + answer.text, font: font)
        let area = NSRect(x: end.x + gap, y: bounds.minY, width: width - gap, height: bounds.height)
        return area.contains(convert(point, from: nil))
    }

    /// Where the typed Query ends and the baseline it sits on, in the field's
    /// own coordinates; nil when nothing is typed.
    private func queryEnd(font: NSFont) -> (x: CGFloat, baseline: CGFloat)? {
        let query = currentEditor()?.string ?? stringValue
        guard !query.isEmpty else { return nil }
        let start = textStart()
        let baseline = isFlipped ? start.y + font.ascender : start.y - font.ascender
        return (start.x + SearchView.textWidth(query, font: font), baseline)
    }

    /// The top-left corner of the Query's line, in the field's own coordinates.
    private func textStart() -> NSPoint {
        // Being edited, as whenever the panel is open: the field editor draws
        // the Query from its text container's origin.
        if let editor = currentEditor() as? NSTextView, let container = editor.textContainer {
            let origin = editor.textContainerOrigin
            return convert(
                NSPoint(x: origin.x + container.lineFragmentPadding, y: origin.y), from: editor)
        }
        // Otherwise the cell draws it from the top of its text area.
        let area = cell?.titleRect(forBounds: bounds) ?? bounds
        return NSPoint(
            x: bounds.minX + SearchView.fieldTextInset, y: isFlipped ? area.minY : area.maxY)
    }

    /// Draws `line` from `x`, on the baseline `baseline`, in the field's own
    /// coordinates.
    private func drawLine(
        _ line: NSAttributedString, from x: CGFloat, baseline: CGFloat, font: NSFont
    ) {
        let size = line.size()
        // A line is laid out from its top, the font's ascender above its baseline.
        let top = isFlipped ? baseline - font.ascender : baseline + font.ascender
        let rect = NSRect(
            x: x, y: isFlipped ? top : top - size.height, width: size.width + 4,
            height: size.height)
        line.draw(with: rect, options: [.usesLineFragmentOrigin])
    }
}

/// Over the rows of the list, taking the pointer: moving it selects the row
/// under it, and a click on a row opens or copies that row's Result, as Return
/// would. The scroll wheel and the trackpad scroll the list through it.
struct RowPointer: NSViewRepresentable {
    let rowCount: Int
    /// Called with the row, counted from the top, the pointer moved onto.
    let moved: (Int) -> Void
    /// Called with the row clicked.
    let clicked: (Int) -> Void

    func makeNSView(context: Context) -> RowPointerView {
        let view = RowPointerView(frame: .zero)
        updateNSView(view, context: context)
        return view
    }

    func updateNSView(_ view: RowPointerView, context: Context) {
        view.rowCount = rowCount
        view.moved = moved
        view.clicked = clicked
    }
}

/// The AppKit view of a `RowPointer`.
final class RowPointerView: NSView {
    var rowCount = 0
    var moved: (Int) -> Void = { _ in }
    var clicked: (Int) -> Void = { _ in }
    /// The row a press began on; releasing over the same row clicks it.
    private var pressedRow: Int?
    /// Where on the screen the pointer was when it last moved over the rows.
    private var lastPointer: NSPoint?

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        // Always active: the panel takes the keyboard without Ferrolight ever
        // becoming the active app. Kept to the visible rows as the list scrolls.
        addTrackingArea(
            NSTrackingArea(
                rect: .zero, options: [.mouseMoved, .activeAlways, .inVisibleRect],
                owner: self, userInfo: nil))
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("RowPointerView is not loaded from a nib")
    }

    // Rows are counted from the top.
    override var isFlipped: Bool { true }

    // No click is spent on making the panel key.
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func mouseMoved(with event: NSEvent) {
        // Only a pointer that really moved selects: rows changing or scrolling
        // under a still pointer, as while typing, select nothing.
        let pointer = NSEvent.mouseLocation
        guard pointer != lastPointer else { return }
        lastPointer = pointer
        if let row = row(under: event) { moved(row) }
    }

    override func mouseDown(with event: NSEvent) {
        pressedRow = row(under: event)
        if let pressedRow { moved(pressedRow) }
    }

    override func mouseUp(with event: NSEvent) {
        defer { pressedRow = nil }
        if let pressedRow, row(under: event) == pressedRow { clicked(pressedRow) }
    }

    private func row(under event: NSEvent) -> Int? {
        let point = convert(event.locationInWindow, from: nil)
        guard bounds.contains(point) else { return nil }
        return SearchView.row(atY: point.y - bounds.minY, rowCount: rowCount)
    }
}
