import AppKit
import QuartzCore
import SwiftUI

/// The Results list under the search field, drawn by AppKit's `NSTableView`
/// rather than by SwiftUI, so a keystroke updates only the rows whose content
/// changed: each row is a reused view drawn in one `draw(_:)`, at a fixed
/// height, without a pass over every row.
///
/// It draws exactly the rows it is given, in their order (ADR 0004). The model
/// decides which Result is selected; the table's own selection is never used.
/// The pointer selects the row it moves onto, only when it really moves, and a
/// click opens the row, as Return would. The search field keeps the keyboard.
struct ResultTable: NSViewRepresentable {
    let rows: [ResultRow]
    /// The position of the selected Result in the model's Results.
    let selectedIndex: Int?
    let icons: IconProvider
    /// Called with the position of the Result the pointer moved onto.
    let select: (Int) -> Void
    /// Called with the position of the Result clicked.
    let activate: (Int) -> Void

    func makeCoordinator() -> Coordinator {
        Coordinator()
    }

    func makeNSView(context: Context) -> NSScrollView {
        let scrollView = context.coordinator.makeScrollView()
        updateNSView(scrollView, context: context)
        return scrollView
    }

    func updateNSView(_ scrollView: NSScrollView, context: Context) {
        let coordinator = context.coordinator
        coordinator.icons = icons
        coordinator.select = select
        coordinator.activate = activate
        coordinator.show(rows, selected: selectedIndex)
    }

    /// Keeps the rows shown and gives them to the table.
    @MainActor
    final class Coordinator: NSObject, NSTableViewDataSource, NSTableViewDelegate {
        let table = ResultTableView(frame: .zero)
        var icons: IconProvider?
        var select: (Int) -> Void = { _ in }
        var activate: (Int) -> Void = { _ in }
        /// The rows shown, in the table's order.
        private(set) var rows: [ResultRow] = []
        /// How many times a row already on screen was given new content: the
        /// work a keystroke does on the rows.
        private(set) var rowsUpdated = 0
        private var selected: Int?
        /// The position of the Result the pointer last selected, so the list
        /// does not scroll under the pointer.
        private var pointerSelection: Int?

        func makeScrollView() -> NSScrollView {
            let column = NSTableColumn(identifier: NSUserInterfaceItemIdentifier("result"))
            column.resizingMask = .autoresizingMask
            table.addTableColumn(column)
            table.headerView = nil
            table.style = .plain
            table.rowSizeStyle = .custom
            table.rowHeight = SearchView.rowHeight
            table.usesAutomaticRowHeights = false
            table.intercellSpacing = .zero
            table.gridStyleMask = []
            table.selectionHighlightStyle = .none
            table.allowsEmptySelection = true
            table.allowsColumnReordering = false
            table.allowsColumnResizing = false
            table.columnAutoresizingStyle = .lastColumnOnlyAutoresizingStyle
            table.backgroundColor = .clear
            table.focusRingType = .none
            table.refusesFirstResponder = true
            // The app is in English only: rows read from the left, as SwiftUI
            // laid them out, whatever language a name is in.
            table.userInterfaceLayoutDirection = .leftToRight
            table.setAccessibilityLabel("Results")
            table.dataSource = self
            table.delegate = self
            table.moved = { [weak self] row in self?.pointerMoved(toRow: row) }
            table.clicked = { [weak self] row in self?.clicked(row: row) }

            let scrollView = ResultScrollView(frame: .zero)
            scrollView.documentView = table
            scrollView.drawsBackground = false
            scrollView.contentView.drawsBackground = false
            scrollView.borderType = .noBorder
            // Hidden even with more rows than fit: a scroller would take a
            // gutter from every row when a mouse is attached; the arrows, the
            // scroll wheel and the trackpad scroll the list.
            scrollView.hasVerticalScroller = false
            scrollView.hasHorizontalScroller = false
            scrollView.horizontalScrollElasticity = .none
            // Pulled past its end, the list showed most of a Panel of empty space.
            scrollView.verticalScrollElasticity = .none
            // The space above the first row and below the last scrolls with them.
            scrollView.automaticallyAdjustsContentInsets = false
            scrollView.contentInsets = NSEdgeInsets(
                top: SearchView.listPadding, left: 0, bottom: SearchView.listPadding, right: 0)
            NotificationCenter.default.addObserver(
                self, selector: #selector(systemColorsChanged),
                name: NSColor.systemColorsDidChangeNotification, object: nil)
            // Increase Contrast changes how the Selected Result is drawn.
            NSWorkspace.shared.notificationCenter.addObserver(
                self, selector: #selector(systemColorsChanged),
                name: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil)
            return scrollView
        }

        /// Shows `new`, with the Result at `newSelected` selected: only the
        /// rows that changed are given their new content, and only those on
        /// screen, or kept ready beside it, are touched now; the others are
        /// made as they scroll into view. Done at once, so the frame being
        /// drawn holds the new rows.
        func show(_ new: [ResultRow], selected newSelected: Int?) {
            let old = rows
            rows = new
            if old.count != new.count { table.rowsChanged(from: old.count, to: new.count) }
            let changed = ResultRows.changedRows(from: old, to: new)
            if !changed.isEmpty {
                table.enumerateAvailableRowViews { rowView, row in
                    guard changed.contains(row), row < new.count else { return }
                    (rowView as? ResultTableRowView)?.isChosen = new[row].isSelected
                    guard let cell = rowView.view(atColumn: 0) as? ResultCellView else { return }
                    cell.row = new[row]
                    rowsUpdated += 1
                }
            }
            let oldChosen = table.chosenRow
            table.chosenRow = new.firstIndex(where: \.isSelected)
            // The drop slides from the row it was on to the Selected Result of
            // the same list. It is put in place at once when other Results are
            // listed, as when a Scope offered pushes them down a row while
            // typing, and when the Selected Result had no row before.
            let sameList =
                old.count == new.count && zip(old, new).allSatisfy { $0.title == $1.title }
            table.placeDrop(
                animated: sameList && oldChosen != nil && table.chosenRow != oldChosen)

            // Rows shown where there were none start at the top, whichever is
            // selected, as the SwiftUI list did, made afresh each time. Another
            // Result selected in the same place, as by a new Query, is scrolled
            // to as if the selection had moved.
            let sameResult =
                oldChosen.map { old[$0].title } == table.chosenRow.map { new[$0].title }
            let previous =
                old.isEmpty ? newSelected : sameResult || newSelected == nil ? selected : nil
            selected = newSelected
            if let row = ResultRows.rowToReveal(
                selected: newSelected, previousSelected: previous,
                pointerSelection: pointerSelection, rows: new)
            {
                table.scrollRowToVisible(row)
            }
            if newSelected != previous {
                pointerSelection = nil
                NSAccessibility.post(element: table, notification: .selectedRowsChanged)
            }
        }

        private func pointerMoved(toRow row: Int) {
            guard rows.indices.contains(row) else { return }
            let index = rows[row].offset
            guard selected != index else { return }
            pointerSelection = index
            select(index)
        }

        private func clicked(row: Int) {
            guard rows.indices.contains(row) else { return }
            activate(rows[row].offset)
        }

        @objc private func systemColorsChanged() {
            table.enumerateAvailableRowViews { rowView, _ in
                (rowView.view(atColumn: 0) as? NSView)?.needsDisplay = true
            }
            table.drop.needsDisplay = true
        }

        func numberOfRows(in tableView: NSTableView) -> Int {
            rows.count
        }

        func tableView(_ tableView: NSTableView, viewFor tableColumn: NSTableColumn?, row: Int)
            -> NSView?
        {
            let cell =
                tableView.makeView(withIdentifier: ResultCellView.identifier, owner: self)
                as? ResultCellView ?? ResultCellView(frame: .zero)
            cell.icons = icons
            cell.row = rows[row]
            return cell
        }

        func tableView(_ tableView: NSTableView, rowViewForRow row: Int) -> NSTableRowView? {
            let rowView =
                tableView.makeView(withIdentifier: ResultTableRowView.identifier, owner: self)
                as? ResultTableRowView ?? ResultTableRowView(frame: .zero)
            rowView.isChosen = rows[row].isSelected
            return rowView
        }

        func tableView(_ tableView: NSTableView, shouldSelectRow row: Int) -> Bool {
            false
        }
    }
}

/// The table of Results: it takes the pointer and clicks, never the keyboard,
/// and never selects rows itself.
final class ResultTableView: NSTableView {
    /// Called with the row the pointer moved onto.
    var moved: (Int) -> Void = { _ in }
    /// Called with the row clicked.
    var clicked: (Int) -> Void = { _ in }
    /// Where the pointer is on the screen; replaced in tests.
    var pointerLocation: () -> NSPoint = { NSEvent.mouseLocation }
    /// The row drawn selected, which assistive apps are told is selected.
    var chosenRow: Int?
    /// The drop behind the Selected Result, under every row.
    let drop = SelectionDrop(frame: .zero)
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
                rect: .zero, options: [.mouseMoved, .activeAlways, .inVisibleRect], owner: self,
                userInfo: nil))
        // Added first, so every row view, added after it, is drawn over it.
        addSubview(drop, positioned: .below, relativeTo: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("ResultTableView is not loaded from a nib")
    }

    /// Rests the drop on the chosen row, sliding it there when `animated`;
    /// hides it when no row is chosen.
    func placeDrop(animated: Bool) {
        guard let chosenRow, chosenRow < numberOfRows else {
            drop.rest(on: nil, animated: false)
            return
        }
        var row = rect(ofRow: chosenRow)
        // As wide as the one column, which the scroll view keeps as wide as
        // the list, even before the table itself has been resized.
        if let column = tableColumns.first, column.width > row.width { row.size.width = column.width }
        drop.rest(on: SelectionDrop.rect(forRow: row), animated: animated)
    }

    // Keeps the resting drop as wide as its row when the list's width changes.
    override func setFrameSize(_ newSize: NSSize) {
        if newSize.height != frame.height { Self.note("height \(frame.height) to \(newSize.height)") }
        super.setFrameSize(newSize)
        if !drop.isMoving { placeDrop(animated: false) }
    }

    // Temporary: how to resize the list without an animation, tried in CI.
    static var probe = 0
    static var log: [String]?
    static func note(_ what: String) {
        guard log != nil else { return }
        let callers = Thread.callStackSymbols.dropFirst(2).prefix(24).map {
            $0.split(separator: " ", omittingEmptySubsequences: true).dropFirst(3).prefix(2).joined(separator: " ")
        }
        log?.append("\(Int(CACurrentMediaTime() * 1000) % 100_000) \(what) < \(callers.joined(separator: " < "))")
    }
    func rowsChanged(from old: Int, to new: Int) {
        Self.note("rows \(old) to \(new), implicit \(NSAnimationContext.current.allowsImplicitAnimation), lasting \(NSAnimationContext.current.duration)")
        switch Self.probe {
        case 1:
            NSAnimationContext.beginGrouping()
            NSAnimationContext.current.duration = 0
            noteNumberOfRowsChanged()
            NSAnimationContext.endGrouping()
        case 2:
            NSAnimationContext.beginGrouping()
            NSAnimationContext.current.duration = 0
            NSAnimationContext.current.allowsImplicitAnimation = false
            noteNumberOfRowsChanged()
            layoutSubtreeIfNeeded()
            NSAnimationContext.endGrouping()
        case 3:
            noteNumberOfRowsChanged()
            let least = (enclosingScrollView?.contentView.bounds.height ?? 0) - 2 * SearchView.listPadding
            setFrameSize(NSSize(width: frame.width, height: max(CGFloat(new) * rowHeight, least)))
        case 4:
            noteNumberOfRowsChanged()
            tile()
        case 5:
            reloadData()
        case 6:
            if new < old {
                removeRows(at: IndexSet(integersIn: new..<old), withAnimation: [])
            } else {
                insertRows(at: IndexSet(integersIn: old..<new), withAnimation: [])
            }
        default:
            noteNumberOfRowsChanged()
        }
    }

    // AppKit would shrink the list over a quarter of a second when there are
    // fewer rows, leaving it past its last row meanwhile; only the drop, which
    // moves itself, may move (rule M1).
    override func animation(forKey key: NSAnimatablePropertyKey) -> Any? {
        Self.note("asked for the animation of \(key)")
        return nil
    }

    // The search field keeps the keyboard.
    override var acceptsFirstResponder: Bool { false }

    // No click is spent on making the panel key.
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }

    override func mouseMoved(with event: NSEvent) {
        // Only a pointer that really moved selects: rows changing or scrolling
        // under a still pointer, as while typing, select nothing.
        let pointer = pointerLocation()
        guard pointer != lastPointer else { return }
        lastPointer = pointer
        if let row = row(under: event) { moved(row) }
    }

    // Taken here, not by the table, which would select and drag rows.
    override func mouseDown(with event: NSEvent) {
        pressedRow = row(under: event)
        if let pressedRow { moved(pressedRow) }
    }

    override func mouseDragged(with event: NSEvent) {}

    override func mouseUp(with event: NSEvent) {
        defer { pressedRow = nil }
        if let pressedRow, row(under: event) == pressedRow { clicked(pressedRow) }
    }

    override func rightMouseDown(with event: NSEvent) {}

    override func menu(for event: NSEvent) -> NSMenu? { nil }

    override func accessibilitySelectedRows() -> [any NSAccessibilityRow]? {
        guard let chosenRow, let rowView = rowView(atRow: chosenRow, makeIfNecessary: false)
        else { return [] }
        return [rowView]
    }

    private func row(under event: NSEvent) -> Int? {
        let row = row(at: convert(event.locationInWindow, from: nil))
        return row >= 0 ? row : nil
    }
}

/// The scroll view around the table, whose one column is always as wide as
/// the list.
final class ResultScrollView: NSScrollView {
    override func tile() {
        super.tile()
        guard let table = documentView as? NSTableView, let column = table.tableColumns.first
        else { return }
        let width = contentView.bounds.width
        if width > 0, column.width != width {
            column.width = width
            if let table = table as? ResultTableView, !table.drop.isMoving {
                table.placeDrop(animated: false)
            }
        }
    }
}

/// A row of the table: draws nothing of its own, the cell drawing the row and
/// the drop under it its selection, and tells assistive apps what the row says and whether it
/// is selected.
final class ResultTableRowView: NSTableRowView {
    static let identifier = NSUserInterfaceItemIdentifier("ResultRow")

    /// Whether the row is drawn selected.
    var isChosen = false

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        identifier = Self.identifier
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("ResultTableRowView is not loaded from a nib")
    }

    override var isOpaque: Bool { false }
    override func drawBackground(in dirtyRect: NSRect) {}
    override func drawSelection(in dirtyRect: NSRect) {}
    override func drawSeparator(in dirtyRect: NSRect) {}

    override func isAccessibilitySelected() -> Bool { isChosen }

    override func accessibilityLabel() -> String? {
        (view(atColumn: 0) as? ResultCellView)?.row?.accessibilityLabel
    }
}

/// One Result's row, drawn in one `draw(_:)`: its icon, title, the line under
/// it, the Key Hint and the shortcut column, laid out as the SwiftUI rows
/// were. The drop under the row draws its selection, and the row keeps its
/// normal colours on it, except under Increase Contrast, where it is drawn in
/// the system's selected text colour on the system's selection colour. Colours
/// are resolved as it draws, so it follows light and dark mode and the accent
/// colour. The Kind is not drawn, as the icon shows it; VoiceOver reads it.
final class ResultCellView: NSView {
    static let identifier = NSUserInterfaceItemIdentifier("ResultCell")

    // The row's measures, from the design tokens (ADR 0014): the drop sits
    // `listInset` inside the Panel and the icon `contentInset` inside the drop,
    // so the icons share the field glass's centre and the names start where
    // what is typed does (rules L1, L2).
    static let listInset = Tokens.Panel.inset
    static let contentInset = Tokens.Panel.rowPadding
    static let spacing = Tokens.Panel.iconTextGap
    static let iconSide = Tokens.Panel.iconSide
    /// From the title's line to the subtitle's.
    static let subtitleGap = Tokens.Panel.lineGap

    // A name is body size, regular, and semibold where it stands out; an
    // answer is bold; a path and a Key Hint are secondary size (rules T1, T4).
    static let titleFont = NSFont.systemFont(ofSize: Tokens.Font.body, weight: Tokens.Weight.regular)
    static let answerFont = NSFont.monospacedDigitSystemFont(
        ofSize: Tokens.Font.answer, weight: Tokens.Weight.answer)
    static let leadNameFont = NSFont.systemFont(
        ofSize: Tokens.Font.body, weight: Tokens.Weight.emphasis)
    static let questionFont = NSFont.systemFont(
        ofSize: Tokens.Font.body, weight: Tokens.Weight.emphasis)
    static let noticeFont = NSFont.systemFont(ofSize: Tokens.Font.body, weight: Tokens.Weight.regular)
    static let subtitleFont = NSFont.systemFont(ofSize: Tokens.Font.secondary)
    static let keyHintFont = NSFont.systemFont(ofSize: Tokens.Font.secondary)

    var icons: IconProvider?

    /// What the row shows; it is drawn again only when this changes.
    var row: ResultRow? {
        didSet {
            guard row != oldValue else { return }
            needsDisplay = true
            setAccessibilityLabel(row?.accessibilityLabel)
        }
    }

    override init(frame frameRect: NSRect) {
        super.init(frame: frameRect)
        identifier = Self.identifier
        setAccessibilityElement(true)
        setAccessibilityRole(.staticText)
        NotificationCenter.default.addObserver(
            self, selector: #selector(pictureMade), name: ClipboardPictures.made, object: nil)
    }

    /// A copied file's picture is ready, perhaps this row's.
    @objc private func pictureMade() {
        if case .clipboard? = row?.icon { needsDisplay = true }
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("ResultCellView is not loaded from a nib")
    }

    override var isFlipped: Bool { true }
    override var isOpaque: Bool { false }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        needsDisplay = true
    }

    private static var lineHeights: [NSFont: CGFloat] = [:]
    private static let layoutManager = NSLayoutManager()

    /// The height of one line in `font`, as the text system lays it out.
    static func lineHeight(_ font: NSFont) -> CGFloat {
        if let height = lineHeights[font] { return height }
        let height = layoutManager.defaultLineHeight(for: font)
        lineHeights[font] = height
        return height
    }

    /// The height SwiftUI gave a line of text in `font`, which a row centres:
    /// the text system's, a point taller at the small sizes and the answer's,
    /// a point shorter for the shortcut's digits. Measured against the
    /// screenshots of the SwiftUI rows, so the table draws each line where
    /// they drew it.
    static func boxHeight(_ font: NSFont) -> CGFloat {
        let size = font.pointSize
        let adjustment: CGFloat
        if font == SearchView.shortcutFont {
            adjustment = -1
        } else if size < 12 || size >= 20 {
            adjustment = 1
        } else {
            adjustment = 0
        }
        return lineHeight(font) + adjustment
    }

    /// `value` rounded up to the half point, a pixel on a Retina screen, as
    /// SwiftUI rounds a text's width.
    static func halfPointCeil(_ value: CGFloat) -> CGFloat {
        (value * 2).rounded(.up) / 2
    }

    /// Room given to a line drawn from the top of its rect: more than its
    /// height, as a line that does not fit its rect entirely is not drawn.
    static func lineRoom(_ font: NSFont) -> CGFloat {
        lineHeight(font) + 4
    }

    /// Whether the row is drawn in the system's selection colours: the
    /// Selected Result under Increase Contrast, on the drop's solid fill.
    static func drawsOnSelectionFill(_ row: ResultRow) -> Bool {
        row.isSelected && Heat.increasesContrast()
    }

    /// The colour of a row's name: on the solid selection under Increase
    /// Contrast, the system's selected text colour.
    static func strongColour(onFill: Bool) -> NSColor {
        onFill ? .alternateSelectedControlTextColor : Legibility.primaryText
    }

    /// The colour of a row's path, Key Hint and shortcut, and of its grey
    /// symbols: strong enough to read over a bright wallpaper behind the glass;
    /// on the solid selection, solid, as every grey is under Increase Contrast
    /// (rule C7).
    static func quietColour(onFill: Bool) -> NSColor {
        onFill ? .alternateSelectedControlTextColor : Legibility.secondaryText
    }

    override func draw(_ dirtyRect: NSRect) {
        guard let row else { return }
        let onFill = Self.drawsOnSelectionFill(row)
        let strong = Self.strongColour(onFill: onFill)
        let quiet = Self.quietColour(onFill: onFill)
        let height = bounds.height

        let left = bounds.minX + Self.listInset + Self.contentInset
        var right = bounds.maxX - Self.listInset - Self.contentInset
        drawIcon(
            row.icon, onFill: onFill,
            in: NSRect(
                x: left, y: (height - Self.iconSide) / 2, width: Self.iconSide,
                height: Self.iconSide))

        // At the right, each at its own width: the shortcut column and the
        // Key Hint, which never show together.
        if row.showsShortcutColumn {
            let column = SearchView.shortcutColumnWidth
            if let shortcut = row.shortcut {
                let text = Self.text(shortcut, SearchView.shortcutFont, quiet, .tail)
                let width = text.size().width
                drawLine(text, at: NSPoint(x: right - width, y: 0), width: width + 1, font: SearchView.shortcutFont)
            }
            right -= column + Self.spacing
        }
        if let keyHint = row.keyHint {
            let hint = Self.text(keyHint, Self.keyHintFont, quiet, .tail)
            let width = Self.halfPointCeil(hint.size().width)
            drawLine(hint, at: NSPoint(x: right - width, y: 0), width: width + 1, font: Self.keyHintFont)
            right -= width + Self.spacing
        }

        // The title and the line under it, from after the icon to the space
        // kept before the items at the right.
        let textLeft = left + Self.iconSide + Self.spacing
        let textWidth = max(right - textLeft, 0)
        let title = titleText(row.title, truncation: row.truncation, strong: strong, quiet: quiet)
        let titleFont = Self.font(of: row.title)
        let titleHeight = Self.boxHeight(titleFont)
        let subtitle = row.subtitle.map { Self.text($0, Self.subtitleFont, quiet, .middle) }
        let subtitleHeight =
            subtitle == nil ? 0 : Self.subtitleGap + Self.boxHeight(Self.subtitleFont)
        let top = (height - titleHeight - subtitleHeight) / 2
        title.draw(
            with: NSRect(x: textLeft, y: top, width: textWidth, height: Self.lineRoom(titleFont)),
            options: [.usesLineFragmentOrigin, .truncatesLastVisibleLine])
        if let subtitle {
            subtitle.draw(
                with: NSRect(
                    x: textLeft, y: top + titleHeight + Self.subtitleGap, width: textWidth,
                    height: Self.lineRoom(Self.subtitleFont)),
                options: [.usesLineFragmentOrigin, .truncatesLastVisibleLine])
        }
    }

    /// Draws a line of `text` in `font` from `point.x`, centred in the row.
    private func drawLine(_ text: NSAttributedString, at point: NSPoint, width: CGFloat, font: NSFont) {
        text.draw(
            with: NSRect(
                x: point.x, y: (bounds.height - Self.boxHeight(font)) / 2, width: width,
                height: Self.lineRoom(font)),
            options: [.usesLineFragmentOrigin, .truncatesLastVisibleLine])
    }

    static func font(of title: ResultRow.Title) -> NSFont {
        switch title {
        case .plain, .lead: return titleFont
        case .answer: return answerFont
        case .question: return questionFont
        case .notice: return noticeFont
        }
    }

    private func titleText(
        _ title: ResultRow.Title, truncation: ResultRow.Truncation, strong: NSColor, quiet: NSColor
    ) -> NSAttributedString {
        switch title {
        case .lead(let lead, let name):
            let line = NSMutableAttributedString(
                attributedString: Self.text(lead + " ", Self.titleFont, quiet, truncation))
            line.append(Self.text(name, Self.leadNameFont, strong, truncation))
            return line
        case .notice(let text):
            // A Notice cannot be chosen, so it reads as secondary (rulebook, section 5).
            return Self.text(text, Self.noticeFont, quiet, truncation)
        case .plain(let text), .answer(let text), .question(let text):
            return Self.text(text, Self.font(of: title), strong, truncation)
        }
    }

    /// `string` in `font` and `colour` on one line, cut where `truncation`
    /// says when it is too long, read in its own direction but kept at the left.
    static func text(
        _ string: String, _ font: NSFont, _ colour: NSColor, _ truncation: ResultRow.Truncation
    ) -> NSAttributedString {
        let paragraph = NSMutableParagraphStyle()
        paragraph.alignment = .left
        paragraph.baseWritingDirection = .natural
        paragraph.lineBreakMode = truncation == .tail ? .byTruncatingTail : .byTruncatingMiddle
        return NSAttributedString(
            string: string,
            attributes: [.font: font, .foregroundColor: colour, .paragraphStyle: paragraph])
    }

    private func drawIcon(_ icon: ResultRow.Icon, onFill: Bool, in rect: NSRect) {
        let grey: NSColor = onFill ? .alternateSelectedControlTextColor : Legibility.secondaryText
        switch icon {
        case .answerSymbol:
            drawSymbol(
                ResultRows.answerSymbol,
                colour: onFill ? .alternateSelectedControlTextColor : .controlAccentColor,
                in: rect.insetBy(dx: 1, dy: 1))
        case .suggestionSymbol:
            drawSymbol(ResultRows.suggestionSymbol, colour: grey, in: rect.insetBy(dx: 1, dy: 1))
        case .symbol(let name):
            drawSymbol(
                name, colour: grey,
                in: rect.insetBy(dx: Tokens.Panel.symbolInset, dy: Tokens.Panel.symbolInset))
        case .clipboard(let entry, let fallback):
            // Asked for here, as the row is drawn, so only rows on screen fetch pictures.
            guard let entry, let picture = icons?.clipboardIcon(for: entry) else {
                drawSymbol(
                    fallback, colour: grey,
                    in: rect.insetBy(dx: Tokens.Panel.symbolInset, dy: Tokens.Panel.symbolInset))
                return
            }
            let fitted = Self.aspectFit(picture.size, in: rect)
            NSGraphicsContext.saveGraphicsState()
            if entry.type == .image {
                let radius = Tokens.Radius.thumbnail
                NSBezierPath(roundedRect: fitted, xRadius: radius, yRadius: radius).addClip()
            }
            drawImage(picture, in: fitted)
            NSGraphicsContext.restoreGraphicsState()
        case .swatch(let colour):
            drawSwatch(
                NSColor(rgba: colour), edge: grey,
                in: rect.insetBy(dx: Tokens.Panel.symbolInset, dy: Tokens.Panel.symbolInset))
        case .workspace(let kind, let locator):
            // Asked for here, as the row is drawn, so only rows on screen fetch icons.
            guard let image = icons?.icon(kind: kind, locator: locator) else { return }
            drawImage(image, in: rect)
        }
    }

    /// A square of `colour`, with a hairline round it so that one like the
    /// Panel's own is still seen.
    private func drawSwatch(_ colour: NSColor, edge: NSColor, in rect: NSRect) {
        let width = Tokens.Panel.edge
        let square = NSBezierPath(
            roundedRect: rect.insetBy(dx: width / 2, dy: width / 2),
            xRadius: Tokens.Radius.thumbnail, yRadius: Tokens.Radius.thumbnail)
        colour.setFill()
        square.fill()
        square.lineWidth = width
        edge.setStroke()
        square.stroke()
    }

    private func drawImage(_ image: NSImage, in rect: NSRect) {
        NSGraphicsContext.current?.imageInterpolation = .high
        image.draw(
            in: rect, from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: true,
            hints: nil)
    }

    /// The symbol `name` in `colour`, as large as fits in `rect`.
    private func drawSymbol(_ name: String, colour: NSColor, in rect: NSRect) {
        guard let symbol = NSImage(systemSymbolName: name, accessibilityDescription: nil) else {
            return
        }
        // In one colour, resolved now in the appearance being drawn, with what
        // the symbol leaves clear left clear, as SwiftUI tints it.
        let resolved = NSColor(cgColor: colour.cgColor) ?? colour
        let tinted = NSImage(size: symbol.size, flipped: false) { bounds in
            symbol.draw(in: bounds)
            resolved.set()
            bounds.fill(using: .sourceIn)
            return true
        }
        drawImage(tinted, in: Self.glyphFit(symbol, in: rect))
    }

    /// Where to draw `symbol` so that its glyph, not the room around it, is
    /// as large as fits in `rect` and centred in it, as a resizable SwiftUI
    /// symbol is drawn.
    static func glyphFit(_ symbol: NSImage, in rect: NSRect) -> NSRect {
        let size = symbol.size
        var glyph = symbol.alignmentRect
        if glyph.width <= 0 || glyph.height <= 0 { glyph = NSRect(origin: .zero, size: size) }
        let fitted = aspectFit(glyph.size, in: rect)
        let scale = fitted.width / glyph.width
        // The image's own coordinates rise from its bottom; the row's fall
        // from its top.
        return NSRect(
            x: fitted.minX - glyph.minX * scale,
            y: fitted.minY - (size.height - glyph.maxY) * scale,
            width: size.width * scale, height: size.height * scale)
    }

    /// The largest rect of `size`'s shape centred in `rect`.
    static func aspectFit(_ size: NSSize, in rect: NSRect) -> NSRect {
        guard size.width > 0, size.height > 0 else { return rect }
        let scale = min(rect.width / size.width, rect.height / size.height)
        let fitted = NSSize(width: size.width * scale, height: size.height * scale)
        return NSRect(
            x: rect.midX - fitted.width / 2, y: rect.midY - fitted.height / 2,
            width: fitted.width, height: fitted.height)
    }
}

extension NSColor {
    /// The colour written `0xRRGGBBAA`.
    convenience init(rgba: UInt32) {
        func part(_ shift: UInt32) -> CGFloat { CGFloat((rgba >> shift) & 0xFF) / 255 }
        self.init(srgbRed: part(24), green: part(16), blue: part(8), alpha: part(0))
    }
}
