import AppKit
import SwiftUI

/// The contents of the search window: the Query field and the ranked Results
/// under it. It shows the model's Results in the order the core gave them and
/// decides nothing about them (ADR 0004), only how to draw them: an Instant
/// Answer that fits is drawn in the field after the Query, the rest as rows; a
/// Scope entered is drawn as its icon in the magnifying glass's place, and the
/// field then holds only the words after it; and the Completion is drawn in grey after the Query,
/// only while the caret ends it.
public struct SearchView: View {
    // Every measure is a design token (ADR 0014), and follows the rulebook's
    // geometry (docs/design/RULEBOOK.md, section 3.4).

    /// The width of the Results, and of the window while the Preview is off.
    public static let width = Tokens.Panel.width
    /// The width the Preview adds at their right, and the least it shrinks to
    /// on a narrow screen.
    static let previewWidth = Tokens.Panel.previewWidth
    static let narrowestPreview = Tokens.Panel.previewMin
    static let fieldHeight = Tokens.Panel.fieldHeight
    static let rowHeight = Tokens.Panel.rowPitch
    static let visibleRows = Tokens.Panel.visibleRows
    /// Above the first row and below the last: with the space the drop keeps
    /// in its row, the drop sits as far from the separator as from the sides
    /// (rule S3).
    static let listPadding =
        Tokens.Panel.inset - (Tokens.Panel.rowPitch - Tokens.Panel.dropHeight) / 2
    /// The height of the line above the list: a Correction, or the Result the
    /// list Command-K opened is about.
    static let listHeadingHeight = Tokens.Panel.headingHeight
    static let separatorHeight = Tokens.Panel.separator
    /// Half the field's height, so a Panel with no Results is a capsule (rule S2).
    public static let cornerRadius = Tokens.Radius.panel
    /// The space at both ends of the field's row, and the magnifying glass's
    /// box, the size of a row's icon so the two share a centre (rule L2).
    static let fieldPadding = Tokens.Field.leading
    static let glassWidth = Tokens.Panel.iconSide
    /// The space between the glass and the field: the gap after a row's icon
    /// less the field's own inset, so what is typed starts where the names
    /// under it do (rule L1).
    static let glassSpacing = Tokens.Panel.iconTextGap - Tokens.Field.textInset
    /// Where what is typed, and the names under it, start.
    static let textColumn = fieldPadding + glassWidth + glassSpacing + fieldTextInset
    /// The width of the Query field: the window less the space at both ends,
    /// the magnifying glass and the space after it. The field is wider while
    /// the Preview is on, but an answer is still drawn in it only if it fits
    /// here, so turning the Preview on never moves one out of the list.
    static let fieldWidth: CGFloat = width - 2 * fieldPadding - glassWidth - glassSpacing

    /// The font of the Query, and of an answer drawn after it.
    static var fieldFont: NSFont {
        .systemFont(ofSize: Tokens.Font.query, weight: Tokens.Weight.regular)
    }
    /// The font of an answer's note drawn at the right of the field: caption size.
    static var noteFont: NSFont { .systemFont(ofSize: Tokens.Font.caption) }
    /// Written between the Query and an answer drawn after it, as in
    /// "120 + 15%  = 138": a gap, then the equals sign.
    static let answerGap = "  "
    static let answerSeparator = answerGap + "= "
    /// How far from its left edge a borderless text field starts its text.
    static let fieldTextInset = Tokens.Field.textInset
    /// Kept clear after an answer drawn in the field, before the field's right edge.
    static let answerEndPadding = Tokens.Panel.answerEnd
    /// Kept clear between an answer drawn in the field and its note.
    static let noteGap = Tokens.Panel.noteGap

    /// A Result listed as a row, with its position in the model's Results.
    typealias ListedRow = (offset: Int, element: SearchResult)

    @ObservedObject var model: SearchModel
    let icons: IconProvider
    /// The home folder, written as `~` in the folder shown under a file or folder.
    let home: String
    /// What the Preview shows. Not observed here: only the Preview draws it.
    let preview: PreviewLoader
    /// The pointer over the Panel, which Flick's eyes follow in a Tip.
    let pointer: PanelPointer?

    /// A view of `model`, with icons from `icons`, writing paths inside `home`
    /// from `~`, and beside the Results what `preview` loads, or a Tip, with
    /// Flick's eyes on `pointer`.
    public init(
        model: SearchModel, icons: IconProvider, home: String = NSHomeDirectory(),
        preview: PreviewLoader, pointer: PanelPointer? = nil
    ) {
        self.model = model
        self.icons = icons
        self.home = home
        self.preview = preview
        self.pointer = pointer
    }

    /// The line under a Result's name: for a file or folder, the folder it is in,
    /// with the home folder written as `~` (as in `~/Documents/Taxes`); for an
    /// answer, its note, such as the date of the exchange rates; for a clipboard
    /// entry, the app it was copied from and how long before `now` ("Mail · 5
    /// min ago"), after "Pinned" if it is pinned; for a notice, its hint; for
    /// the web search, its search engine; for a Quicklink, its site; for a Snippet,
    /// the start of its text; for a window, its app and where it is; "Command" for a Scope offered; nil for
    /// an app and a Command. An Item's Keyword comes before it ("ps ·
    /// Applications", ADR 0020), and then an app says its folder's name, and a
    /// settings page and a Command what they are.
    static func subtitle(for result: SearchResult, home: String, now: Date = Date()) -> String? {
        guard let keyword = result.keyword else { return place(of: result, home: home, now: now) }
        let after: String?
        switch result.kind {
        case .app:
            let folder = (result.locator as NSString).deletingLastPathComponent
            after = (folder as NSString).lastPathComponent
        case .settingsPage, .command: after = result.kind.label
        default: after = place(of: result, home: home, now: now)
        }
        return [keyword, after ?? ""].filter { !$0.isEmpty }.joined(separator: " · ")
    }

    private static func place(of result: SearchResult, home: String, now: Date) -> String? {
        // A notice that names an Item says why it is not there.
        if result.kind.isItem, !result.isChoosable { return result.note }
        switch result.kind {
        case .app, .settingsPage, .command: return nil
        case .answer, .suggestion, .webSearch, .quicklink, .snippet, .window: return result.note
        case .scope: return result.kind.label
        case .clipboard:
            guard let entry = result.clipboard else { return result.note }
            return clipboardSubtitle(entry, now: now)
        case .file, .folder: break
        }
        var parent = (result.locator as NSString).deletingLastPathComponent
        // Foundation's own path string is slow to compare, and every key compares every row's.
        parent.makeContiguousUTF8()
        let home = home.hasSuffix("/") && home.count > 1 ? String(home.dropLast()) : home
        if parent == home { return "~" }
        if parent.hasPrefix(home + "/") {
            return "~" + String(parent.dropFirst(home.count))
        }
        return parent
    }

    /// Ends the Key Hint of the Selected Result when what was learned put it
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

    /// The height of a list of `resultCount` rows, under a line of its own if
    /// `underHeading`. While the Preview is on the line takes its room from the
    /// list, as the window is never taller than eight rows.
    static func listHeight(resultCount: Int, underHeading: Bool, showsPreview: Bool) -> CGFloat {
        let height = listHeight(resultCount: resultCount)
        guard showsPreview, underHeading else { return height }
        return min(height, listHeight(resultCount: visibleRows) - listHeadingHeight)
    }

    /// The widths of the Results and of the Preview beside them, in a window at
    /// most `widest` wide: too narrow for both, the Preview shrinks first, then
    /// the Results.
    static func widths(showsPreview: Bool, widest: CGFloat) -> (results: CGFloat, preview: CGFloat)
    {
        guard showsPreview else { return (width, 0) }
        let preview = min(max(widest - width, narrowestPreview), previewWidth)
        return (min(width, max(widest - preview, 0)), preview)
    }

    /// At the field's right after a clipboard entry was deleted, while it can be
    /// put back.
    static let undoOffer = "Deleted. ⌘Z to undo"

    /// What is drawn at the field's right: the offer to undo while `deletedToUndo`
    /// entries deleted can be put back; or else the name of the Scope entered, once
    /// `text` typed hides the placeholder that says it. Nil for nothing.
    static func fieldNote(text: String, chip: ChosenScope?, deletedToUndo: Int) -> String? {
        if deletedToUndo > 0 { return undoOffer }
        return text.isEmpty ? nil : chip?.label
    }

    /// What the empty search field says: what can be searched, which the Scope
    /// entered narrows ("Search files").
    static func placeholder(chip: ChosenScope?) -> String {
        guard let chip else { return "Apps, files, answers…" }
        return "Search " + chip.label.lowercased()
    }

    /// The height of the window showing the list Command-K opened, of
    /// `actionEntries` entries, under its heading.
    static func height(actionEntries: Int) -> CGFloat {
        fieldHeight + separatorHeight + listHeadingHeight + listHeight(resultCount: actionEntries)
    }

    /// The height of the window showing `results` for `query`, under the line
    /// naming the `correction` searched for in its place if there is one, or
    /// `actionList` in their place while it is open. While the Preview is on,
    /// it is as tall as eight rows with any Result listed as a row. While the open
    /// windows `isReading`, it does not say that nothing was found.
    static func height(
        results: [SearchResult], query: String, correction: String, actionList: ActionList?,
        showsPreview: Bool, isReading: Bool = false
    ) -> CGFloat {
        if showsPreview, !listedRows(results, query: query).isEmpty {
            return height(resultCount: visibleRows, showsNoMatches: false)
        }
        if let actionList { return height(actionEntries: actionList.count) }
        let showsNoMatches =
            results.isEmpty && !isReading && !query.trimmingCharacters(in: .whitespaces).isEmpty
        // An answer drawn in the field takes no row.
        let rows = listedRows(results, query: query).count
        let heading = rows > 0 && !correction.isEmpty ? listHeadingHeight : 0
        return height(resultCount: rows, showsNoMatches: showsNoMatches) + heading
    }

    /// The line above the list Command-K opened: the name of the Result it is
    /// about, or, while it lists the apps, what choosing one does.
    static func title(of list: ActionList) -> String {
        list.isOpenWith ? "Open “\(list.result.name)” With" : list.result.name
    }

    /// Whether the window says that a typed Query found nothing.
    static func showsNoMatches(_ model: SearchModel) -> Bool {
        model.results.isEmpty && !model.isReadingWindows
            && !model.query.trimmingCharacters(in: .whitespaces).isEmpty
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
    /// of as a row: one the core marks as an answer that may be drawn there
    /// (`mayShowInField`, ADR 0004), and that fits. Nil when the core keeps the
    /// first Result as a row, or when it does not fit.
    static func inlineAnswer(in results: [SearchResult], query: String) -> SearchResult? {
        guard let first = results.first, first.mayShowInField,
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
    static var shortcutFont: NSFont {
        .monospacedDigitSystemFont(ofSize: Tokens.Font.secondary, weight: Tokens.Weight.regular)
    }

    /// The width of the column at the right of every row that holds its
    /// shortcut while Command is held, as a menu holds its keys. A row without
    /// one keeps the column empty, so the shortcuts line up, and so do the
    /// Kind tags beside them, whatever their word.
    static let shortcutColumnWidth = Tokens.Panel.shortcutWidth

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
        let widths = Self.widths(
            showsPreview: model.showsPreview, widest: model.widestPanel)
        VStack(spacing: 0) {
            HStack(spacing: Self.glassSpacing) {
                if let chip = model.chip {
                    ScopeTile(label: chip.label)
                } else {
                    Image(systemName: "magnifyingglass")
                        .font(
                            .system(
                                size: Self.glassWidth - 2 * Tokens.Panel.symbolInset,
                                weight: .medium)
                        )
                        .foregroundStyle(Legibility.secondary)
                        .frame(width: Self.glassWidth)
                }
                QueryField(
                    model: model, inlineAnswer: fieldAnswer(answer),
                    completion: answer == nil ? model.completion : "")
                if let note = Self.fieldNote(
                    text: model.fieldText, chip: model.chip, deletedToUndo: model.deletedToUndo)
                {
                    Text(note)
                        .font(.system(size: Tokens.Font.secondary))
                        .foregroundStyle(Legibility.secondary)
                        .lineLimit(1)
                        .fixedSize()
                }
            }
            .padding(.horizontal, Self.fieldPadding)
            .frame(height: Self.fieldHeight)

            if model.actionList != nil || !rows.isEmpty || Self.showsNoMatches(model) {
                separator
            }
            HStack(alignment: .top, spacing: 0) {
                list(rows)
                    .frame(width: model.hasPreviewPane ? widths.results : nil)
                if model.hasPreviewPane {
                    // A Tip while nothing is selected, as with nothing typed (ADR 0013).
                    if let previewed = model.previewedResult {
                        PreviewView(selected: previewed, loader: preview, icons: icons)
                            .equatable()
                            .frame(width: widths.preview)
                    } else {
                        TipPane(tip: model.tip, moves: model.tipMoves, pointer: pointer)
                            .frame(width: widths.preview)
                            .frame(maxHeight: .infinity)
                            .overlay(alignment: .leading) {
                                Rectangle()
                                    .fill(Color(nsColor: .separatorColor))
                                    .frame(width: Self.separatorHeight)
                                    .accessibilityHidden(true)
                            }
                    }
                }
            }
        }
        .frame(
            width: widths.results + widths.preview,
            height: Self.height(
                results: model.results, query: model.query, correction: model.correction,
                actionList: model.actionList, showsPreview: model.showsPreview,
                isReading: model.isReadingWindows),
            alignment: .top
        )
        // The panel's glass draws the background and the edge (ADR 0010).
        .clipShape(RoundedRectangle(cornerRadius: Self.cornerRadius, style: .continuous))
    }

    /// What is under the field: the Results listed as `rows`, the list
    /// Command-K opened in their place, or that there are none.
    private func list(_ rows: [ListedRow]) -> some View {
        VStack(spacing: 0) {
            if let actionList = model.actionList {
                actionListView(actionList)
            } else if !rows.isEmpty {
                if !model.correction.isEmpty {
                    correctionLine(model.correction)
                }
            } else if Self.showsNoMatches(model) {
                Text("No matches")
                    .font(.system(size: Tokens.Font.body))
                    .foregroundStyle(Legibility.secondary)
                    .padding(.leading, Self.textColumn)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .frame(height: Self.rowHeight)
            }
            // Always here, with no height while it has no rows, so the table is
            // made once and kept, not made again each time rows come back.
            resultTable(shown: model.actionList == nil)
        }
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
        let isSelected = model.selectedIndex == 0
        // When it could not be copied, that is said where its note is: it has no row.
        let note = ((isSelected ? model.failure?.what : nil) ?? answer.note).flatMap { note in
            Self.noteFits(
                query: model.query, answer: answer.name, note: note, font: Self.fieldFont,
                noteFont: Self.noteFont, width: Self.fieldWidth) ? note : nil
        }
        // An answer in the field is always the first Result.
        return QueryTextField.InlineAnswer(
            text: answer.name, note: note, isSelected: isSelected)
    }

    /// The Results listed as rows, drawn by AppKit's table, or no rows when
    /// not `shown`, as while the list Command-K opened is in their place.
    private func resultTable(shown isShown: Bool) -> some View {
        let shown =
            isShown
            ? ResultRows.make(
                results: model.results, query: model.query, selectedIndex: model.selectedIndex,
                confirming: model.confirming, failure: model.failure,
                showsShortcuts: model.showsRowShortcuts, home: home)
            : []
        return ResultTable(
            rows: shown, selectedIndex: model.selectedIndex, icons: icons,
            select: { [model] in model.select(at: $0) },
            activate: { [model] in model.activate(at: $0) }
        )
        .frame(
            height: shown.isEmpty
                ? 0
                : Self.listHeight(
                    resultCount: shown.count, underHeading: !model.correction.isEmpty,
                    showsPreview: model.hasPreviewPane))
    }

    /// The line above the Results of a Correction, naming it in bold. It is
    /// outside the list, so no key or click can select it, and a screen reader
    /// reaches it before the list.
    private func correctionLine(_ correction: String) -> some View {
        let corrected = Text(correction)
            .fontWeight(Font.Weight(Tokens.Weight.emphasis))
            .foregroundStyle(Legibility.primary)
        return Text("Showing results for \(corrected)")
            .font(.system(size: Tokens.Font.secondary))
            .foregroundStyle(Legibility.secondary)
            .lineLimit(1)
            .truncationMode(.tail)
            .padding(.horizontal, Self.fieldPadding)
            .frame(maxWidth: .infinity, alignment: .leading)
            .frame(height: Self.listHeadingHeight, alignment: .bottom)
    }

    /// The list Command-K opened, in place of the Results: a line naming the
    /// Result it is about, then what can be done with it, or the apps that can
    /// open it, each with its own row.
    private func actionListView(_ list: ActionList) -> some View {
        VStack(spacing: 0) {
            Text(Self.title(of: list))
                .font(.system(size: Tokens.Font.secondary))
                .foregroundStyle(Legibility.secondary)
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
                    .padding(.horizontal, Tokens.Panel.inset)
                    .padding(.vertical, Self.listPadding)
                }
                .scrollIndicators(.never)
                .frame(
                    height: Self.listHeight(
                        resultCount: list.count, underHeading: true,
                        showsPreview: model.hasPreviewPane))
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
        let detail: ActionRowView.Detail? =
            action == .openWith ? .more : action.shortcut.map { .keys($0) }
        return ActionRowView(
            title: action.title(for: list.result, showsPreview: model.showsPreview),
            icon: .symbol(action.symbol), detail: detail,
            isSelected: isSelected)
    }
}

/// The Scope the Query is narrowed to, drawn in the magnifying glass's place:
/// its symbol on a neutral tile the size of the glass's box, so what is typed
/// does not move. Backspace at the start of the field leaves it. Hidden from
/// VoiceOver: the field, or the name at its right, says what is searched.
private struct ScopeTile: View {
    let label: String
    @Environment(\.colorScheme) private var colorScheme

    var body: some View {
        Image(systemName: ResultRows.scopeSymbol(label))
            .resizable()
            .scaledToFit()
            .padding(Tokens.Panel.symbolInset)
            .foregroundStyle(Legibility.secondary)
            .frame(width: SearchView.glassWidth, height: SearchView.glassWidth)
            .background(
                RoundedRectangle(cornerRadius: Tokens.Radius.control, style: .continuous)
                    .fill(
                        colorScheme == .dark
                            ? Color.white.opacity(Tokens.Opacity.Tile.dark)
                            : Color.black.opacity(Tokens.Opacity.Tile.light))
            )
            .accessibilityHidden(true)
    }
}

/// One entry of the list Command-K opens: an action, or an app to open the
/// Result with. Selected, it sits on the drop, as a Result does: one
/// selection look everywhere (docs/design/RULEBOOK.md, section 5).
private struct ActionRowView: View {
    enum Icon {
        /// A symbol, drawn grey, or in the system's selected text colour on
        /// the selection fill under Increase Contrast.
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

    /// Whether it is drawn on the system's selection fill: selected, under
    /// Increase Contrast, as the Selected Result is.
    private var onFill: Bool { isSelected && Heat.increasesContrast() }
    private var strong: Color {
        onFill ? Color(nsColor: .alternateSelectedControlTextColor) : Legibility.primary
    }
    private var quiet: Color {
        onFill ? Color(nsColor: .alternateSelectedControlTextColor) : Legibility.secondary
    }

    var body: some View {
        HStack(spacing: ResultCellView.spacing) {
            iconView
                .frame(width: ResultCellView.iconSide, height: ResultCellView.iconSide)
            Text(title)
                .font(.system(size: Tokens.Font.body))
                .lineLimit(1)
                .truncationMode(.middle)
                .foregroundStyle(strong)
            Spacer(minLength: ResultCellView.spacing)
            detailView
        }
        .padding(.horizontal, ResultCellView.contentInset)
        .frame(height: SearchView.rowHeight)
        .background {
            if isSelected {
                DropShape()
                    .padding(.vertical, SelectionDrop.verticalInset)
            }
        }
        .contentShape(Rectangle())
    }

    @ViewBuilder private var iconView: some View {
        switch icon {
        case .symbol(let name):
            Image(systemName: name)
                .resizable()
                .scaledToFit()
                .padding(Tokens.Panel.symbolInset)
                .foregroundStyle(quiet)
        case .picture(let image):
            Image(nsImage: image)
                .resizable()
                .interpolation(.high)
        }
    }

    @ViewBuilder private var detailView: some View {
        switch detail {
        case .keys(let keys)?:
            Text(keys)
                .font(.system(size: Tokens.Font.secondary))
                .foregroundStyle(quiet)
                .layoutPriority(1)
        case .more?:
            Image(systemName: "chevron.right")
                .font(
                    .system(size: Tokens.Font.secondary, weight: Font.Weight(Tokens.Weight.emphasis)))
                .foregroundStyle(quiet)
        case .tag(let word)?:
            // A word, not a control: a capsule of the separator's grey around it.
            Text(word)
                .font(.system(size: Tokens.Font.secondary))
                .foregroundStyle(quiet)
                .padding(.horizontal, Tokens.Panel.tagPaddingX)
                .padding(.vertical, Tokens.Panel.tagPaddingY)
                .background(Capsule().fill(Color(nsColor: .separatorColor)))
                .layoutPriority(1)
        case nil:
            EmptyView()
        }
    }
}

/// The drop under a selected row SwiftUI draws: SelectionDrop itself, at
/// rest, so it is drawn exactly as the Results' drop is. It stands still:
/// only the Results' drop slides.
struct DropShape: NSViewRepresentable {
    func makeNSView(context: Context) -> SelectionDrop {
        let drop = SelectionDrop(frame: .zero)
        drop.isHidden = false
        return drop
    }

    func updateNSView(_ drop: SelectionDrop, context: Context) {}
}

/// The editable Query field: an AppKit text field, so it takes the keyboard the
/// way every Mac text field does, with the arrow keys, Return, Esc, Tab and a
/// Backspace at its start passed to the model. It holds the model's field text:
/// the Query, or the words typed in the Scope entered.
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
                .foregroundColor: Legibility.faintText,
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
        field.textColor = Legibility.primaryText
        field.placeholderAttributedString = Self.placeholder(
            SearchView.placeholder(chip: model.chip))
        field.usesSingleLineMode = true
        field.lineBreakMode = .byTruncatingTail
        field.cell?.wraps = false
        field.cell?.isScrollable = true
        // Typing is undone and redone with Command-Z and Shift-Command-Z, which
        // the panel sends to the field.
        field.cell?.allowsUndo = true
        // Nothing is suggested as the Query is typed: the core's Completion is.
        field.isAutomaticTextCompletionEnabled = false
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
        let text = model.fieldText
        if field.stringValue != text {
            field.replaceText(with: text)
        }
        // Only while the field is empty: while it is edited, AppKit goes on
        // drawing the old placeholder if it is changed with text in the field.
        let placeholder = SearchView.placeholder(chip: model.chip)
        if text.isEmpty, field.placeholderAttributedString?.string != placeholder {
            field.placeholderAttributedString = Self.placeholder(placeholder)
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
            // Backspace with the caret at the start leaves the Scope; anywhere
            // else it deletes as usual.
            case #selector(NSResponder.deleteBackward(_:)):
                let atStart = textView.selectedRange() == NSRange(location: 0, length: 0)
                return atStart && model.removeScope()
            // Tab, or Shift-Tab, enters the Scope offered, or else types the
            // Completion drawn after the caret, and only one that is drawn;
            // either way the field keeps the keyboard.
            case #selector(NSResponder.insertTab(_:)),
                #selector(NSResponder.insertBacktab(_:)):
                if !model.enterScope(), (control as? QueryTextField)?.drawsCompletion == true {
                    model.acceptCompletion()
                }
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
/// after the Query ("ter" then "minal"), only while the caret ends the Query.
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
    /// It is drawn only after the caret: see `drawsCompletion`.
    var completion: String = "" {
        didSet {
            if completion != oldValue || !completion.isEmpty { needsDisplay = true }
        }
    }

    /// Whether `completion` is drawn after a field's text of `textLength`
    /// UTF-16 units with `selection` in it: there is one, the caret ends the
    /// text with nothing selected, and no input method is composing. It finishes
    /// what was typed, so it is "greyed text shown after the caret", as on Windows.
    static func drawsCompletion(
        _ completion: String, selection: NSRange, textLength: Int, composing: Bool
    ) -> Bool {
        !completion.isEmpty && !composing && selection.length == 0
            && selection.location == textLength
    }

    /// Whether the field draws its Completion now, which Tab then types. A field
    /// not being edited has no caret; it is taken to be after the Query.
    var drawsCompletion: Bool {
        guard inlineAnswer == nil else { return false }
        guard let editor = currentEditor() as? NSTextView else {
            let length = (stringValue as NSString).length
            return Self.drawsCompletion(
                completion, selection: NSRange(location: length, length: 0),
                textLength: length, composing: false)
        }
        return Self.drawsCompletion(
            completion, selection: editor.selectedRange(),
            textLength: (editor.string as NSString).length, composing: editor.hasMarkedText())
    }

    override public init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        watchTheCaret()
    }

    public required init?(coder: NSCoder) {
        super.init(coder: coder)
        watchTheCaret()
    }

    /// Draws the field again whenever the caret moves or the selection or
    /// marked text changes in its editor, so the Completion comes and goes with
    /// the caret.
    private func watchTheCaret() {
        NotificationCenter.default.addObserver(
            self, selector: #selector(editorSelectionDidChange(_:)),
            name: NSTextView.didChangeSelectionNotification, object: nil)
    }

    @objc private func editorSelectionDidChange(_ notification: Notification) {
        guard let editor = currentEditor(), notification.object as AnyObject? === editor
        else { return }
        needsDisplay = true
    }

    /// Puts `text` in the field in place of what it holds, with the caret after
    /// it, as when a Scope is entered or a Completion is typed. What the
    /// field held cannot be brought back with Undo: it is no longer the Query.
    func replaceText(with text: String) {
        stringValue = text
        guard let editor = currentEditor() else { return }
        editor.selectedRange = NSRange(location: (text as NSString).length, length: 0)
        editor.undoManager?.removeAllActions()
    }

    /// The Completion as it is drawn in `appearance`: underlined under Increase
    /// Contrast, where its grey is too near what was typed to tell them apart
    /// (rule C9).
    static func completionText(
        _ completion: String, font: NSFont, in appearance: NSAppearance
    ) -> NSAttributedString {
        var attributes: [NSAttributedString.Key: Any] = [
            .font: font, .foregroundColor: Legibility.faintText,
        ]
        if Legibility.increasesContrast(appearance) {
            attributes[.underlineStyle] = NSUnderlineStyle.single.rawValue
        }
        return NSAttributedString(string: completion, attributes: attributes)
    }

    override public func draw(_ dirtyRect: NSRect) {
        super.draw(dirtyRect)
        guard let font, let end = queryEnd(font: font) else { return }
        guard let answer = inlineAnswer else {
            if drawsCompletion {
                let shown = Self.completionText(completion, font: font, in: effectiveAppearance)
                // Not over the Scope's name at the field's right.
                NSGraphicsContext.saveGraphicsState()
                bounds.clip()
                drawLine(shown, from: end.x, baseline: end.baseline, font: font)
                NSGraphicsContext.restoreGraphicsState()
            }
            return
        }
        let colour: NSColor = answer.isSelected ? .controlAccentColor : Legibility.secondaryText
        let shown = NSAttributedString(
            string: SearchView.answerSeparator + answer.text,
            attributes: [.font: font, .foregroundColor: colour])
        drawLine(shown, from: end.x, baseline: end.baseline, font: font)

        guard let note = answer.note else { return }
        let noteFont = SearchView.noteFont
        let noted = NSAttributedString(
            string: note,
            attributes: [.font: noteFont, .foregroundColor: Legibility.faintText])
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

extension Font.Weight {
    /// The SwiftUI weight of a design token's weight (`Tokens.Weight`), which
    /// is AppKit's.
    init(_ weight: NSFont.Weight) {
        switch weight {
        case .bold: self = .bold
        case .semibold: self = .semibold
        case .medium: self = .medium
        default: self = .regular
        }
    }
}
