import AppKit
import XCTest

@testable import FerrolightKit

/// The Results table in the panel, in a window that is never shown: what it
/// lists, how little a keystroke redraws, scrolling, the pointer and clicks,
/// what assistive apps are told, and that it draws offscreen, as the
/// screenshots draw it.
@MainActor
final class ResultTableTests: XCTestCase {
    private var opened: [SearchResult] = []

    private func makePanel(apps count: Int = 12) throws -> (SearchPanel, SearchModel) {
        let core = try XCTUnwrap(Core())
        core.replaceItems(
            kind: .app,
            items: (1...count).map { Item(name: "App \($0)", locator: "/Applications/App \($0).app") })
        let model = SearchModel(core: core, open: { [unowned self] in opened.append($0) }, copy: { _ in })
        return (SearchPanel(model: model, icons: .placeholder), model)
    }

    /// Lets SwiftUI hand the model's state to the table, and the table lay out.
    private func update(_ panel: SearchPanel) {
        panel.contentView?.layoutSubtreeIfNeeded()
        RunLoop.main.run(until: Date().addingTimeInterval(0.05))
        panel.contentView?.layoutSubtreeIfNeeded()
    }

    private func table(in panel: SearchPanel) throws -> ResultTableView {
        func find(_ view: NSView) -> ResultTableView? {
            if let table = view as? ResultTableView { return table }
            for subview in view.subviews {
                if let table = find(subview) { return table }
            }
            return nil
        }
        return try XCTUnwrap(panel.contentView.flatMap(find), "the panel has no Results table")
    }

    private func coordinator(of table: ResultTableView) throws -> ResultTable.Coordinator {
        try XCTUnwrap(table.delegate as? ResultTable.Coordinator)
    }

    private func cell(_ table: ResultTableView, row: Int) -> ResultCellView? {
        table.view(atColumn: 0, row: row, makeIfNecessary: false) as? ResultCellView
    }

    private func mouse(_ type: NSEvent.EventType, onRow row: Int, of table: ResultTableView)
        throws -> NSEvent
    {
        let rect = table.rect(ofRow: row)
        let point = table.convert(NSPoint(x: rect.midX, y: rect.midY), to: nil)
        return try XCTUnwrap(
            NSEvent.mouseEvent(
                with: type, location: point, modifierFlags: [], timestamp: 0,
                windowNumber: table.window?.windowNumber ?? 0, context: nil, eventNumber: 0,
                clickCount: type == .mouseMoved ? 0 : 1, pressure: 0))
    }

    // What it lists.

    func testListsEveryRowTheModelListsInItsOrder() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)

        XCTAssertEqual(table.numberOfRows, SearchView.listedRows(model.results, query: "app").count)
        XCTAssertEqual(table.rowHeight, SearchView.rowHeight)
        XCTAssertEqual(table.tableColumns.first?.width, SearchView.width)
        XCTAssertEqual(cell(table, row: 0)?.row?.title.text, model.results[0].name)
        XCTAssertEqual(cell(table, row: 1)?.row?.title.text, model.results[1].name)
    }

    func testTheRowsOnScreenHoldANewQuerysResultsAsSoonAsItIsLaidOut() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)

        model.query = "app 1"
        update(panel)

        XCTAssertEqual(table.numberOfRows, model.results.count)
        for row in 0..<min(model.results.count, SearchView.visibleRows) {
            XCTAssertEqual(cell(table, row: row)?.row?.title.text, model.results[row].name)
        }
    }

    func testHasNoRowsWithNothingFoundOrWhileTheCommandKListIsOpen() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)

        model.toggleActions()
        update(panel)
        XCTAssertEqual(table.numberOfRows, 0)

        model.closeActions()
        update(panel)
        XCTAssertEqual(table.numberOfRows, model.results.count)
        XCTAssertTrue(table === (try self.table(in: panel)), "the table was made again")

        model.query = "zzzz"
        update(panel)
        XCTAssertEqual(table.numberOfRows, model.results.count)
    }

    // How little a keystroke redraws.

    func testMovingTheSelectionUpdatesExactlyTwoRows() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)
        let coordinator = try coordinator(of: table)
        let before = coordinator.rowsUpdated

        model.selectNext()
        update(panel)

        XCTAssertEqual(coordinator.rowsUpdated - before, 2)
        XCTAssertEqual(cell(table, row: 0)?.row?.isSelected, false)
        XCTAssertEqual(cell(table, row: 1)?.row?.isSelected, true)
    }

    func testTheSameRowsAgainUpdateNothing() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        update(panel)
        let coordinator = try coordinator(of: try table(in: panel))
        let before = coordinator.rowsUpdated

        model.refresh()
        update(panel)

        XCTAssertEqual(coordinator.rowsUpdated, before)
    }

    // Scrolling.

    func testScrollsToTheRowSelectedWithTheKeyboardAndShowsNoScroller() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)

        for _ in 0..<10 { model.selectNext() }
        update(panel)

        XCTAssertEqual(model.selectedIndex, 10)
        XCTAssertTrue(table.visibleRect.contains(table.rect(ofRow: 10)), "row 10 is not on screen")
        let scrollView = try XCTUnwrap(table.enclosingScrollView)
        XCTAssertFalse(scrollView.hasVerticalScroller)
        XCTAssertFalse(scrollView.hasHorizontalScroller)

        model.selectPrevious()
        for _ in 0..<9 { model.selectPrevious() }
        update(panel)
        XCTAssertTrue(table.visibleRect.contains(table.rect(ofRow: 0)), "row 0 is not on screen")
    }

    func testTheListStartsAtItsTopWhicheverRowIsSelectedWhenItIsFirstShown() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        for _ in 0..<3 { model.selectNext() }
        update(panel)
        let table = try table(in: panel)

        XCTAssertTrue(table.visibleRect.contains(table.rect(ofRow: 0)), "row 0 is not on screen")
    }

    /// How far the list is scrolled past the space under its last row.
    private func pastTheEnd(_ table: ResultTableView) throws -> CGFloat {
        let scrollView = try XCTUnwrap(table.enclosingScrollView)
        let rows = CGFloat(table.numberOfRows) * SearchView.rowHeight
        let end = max(rows + scrollView.contentInsets.bottom, scrollView.contentView.bounds.height - scrollView.contentInsets.top)
        return scrollView.contentView.bounds.maxY - end
    }

    func testFewerResultsLeaveNoSpaceUnderTheLastOfAListScrolledToItsEnd() throws {
        let (panel, model) = try makePanel(apps: 40)
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)
        let clip = try XCTUnwrap(table.enclosingScrollView?.contentView)
        clip.scroll(to: NSPoint(x: 0, y: table.rect(ofRow: 39).maxY + SearchView.listPadding - clip.bounds.height))
        XCTAssertEqual(try pastTheEnd(table), 0, accuracy: 0.5)

        let moves = ScrollRecorder(table)
        model.query = "app 1"
        update(panel)

        XCTAssertLessThan(table.numberOfRows, 40)
        let past = try pastTheEnd(table)
        if past > 0.5 { RunLoop.main.run(until: Date().addingTimeInterval(1)) }
        let later = try pastTheEnd(table)
        let how = moves.lines.joined(separator: "\n")
        XCTAssertLessThanOrEqual(past, 0.5, "\(later) a second later, \(table.numberOfRows) rows\n\(how)")
    }

    func testResultsThatComeAndGoLeaveTheListAsTallAsItsRows() throws {
        let (panel, model) = try makePanel(apps: 40)
        var wrong: [String] = []
        // Typing on and back again, at once or a few frames later.
        for (few, many) in [("app 1", "ap"), ("ap", "app 1")] {
            for wait in [0, 0.02, 0.06, 0.12] {
                model.query = few
                update(panel)
                RunLoop.main.run(until: Date().addingTimeInterval(0.5))
                model.query = many
                panel.contentView?.layoutSubtreeIfNeeded()
                if wait > 0 { RunLoop.main.run(until: Date().addingTimeInterval(wait)) }
                model.query = few
                update(panel)
                RunLoop.main.run(until: Date().addingTimeInterval(0.5))
                let table = try table(in: panel)
                let rows = CGFloat(table.numberOfRows) * SearchView.rowHeight
                if abs(table.frame.height - rows) > 0.5 {
                    wrong.append("\(few), \(many) for \(wait) s, \(few): \(table.frame.height), not \(rows)")
                }
            }
        }
        XCTAssertEqual(wrong, [])
    }

    func testANewQuerysListShowsItsSelectedResultThoughTheLastWasScrolled() throws {
        let (panel, model) = try makePanel(apps: 40)
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)
        let clip = try XCTUnwrap(table.enclosingScrollView?.contentView)
        clip.scroll(to: NSPoint(x: 0, y: 20 * SearchView.rowHeight))
        XCTAssertFalse(table.visibleRect.contains(table.rect(ofRow: 0)))

        // Another Result, selected in the same place.
        model.query = "app 2"
        update(panel)

        XCTAssertEqual(model.selectedIndex, 0)
        XCTAssertTrue(table.visibleRect.contains(table.rect(ofRow: 0)), "row 0 is not on screen")
    }

    func testTheSameResultsAgainLeaveTheListWhereItWasScrolled() throws {
        let (panel, model) = try makePanel(apps: 40)
        model.query = "ap"
        update(panel)
        let clip = try XCTUnwrap(try table(in: panel).enclosingScrollView?.contentView)
        clip.scroll(to: NSPoint(x: 0, y: 20 * SearchView.rowHeight))
        let scrolled = clip.bounds.origin

        model.refresh()
        update(panel)

        XCTAssertEqual(clip.bounds.origin, scrolled)
    }

    // The drop behind the Selected Result.

    func testTheDropSitsUnderTheSelectedRowBelowEveryRow() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)

        XCTAssertTrue(table.subviews.first === table.drop, "a row is under the drop")
        XCTAssertFalse(table.drop.isHidden)
        XCTAssertEqual(table.drop.frame, SelectionDrop.rect(forRow: table.rect(ofRow: 0)))
        XCTAssertEqual(table.drop.frame.width, SearchView.width - 2 * ResultCellView.listInset)
    }

    func testTheDropSlidesToTheRowTheArrowSelects() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)
        table.drop.reducesMotion = { false }
        table.drop.now = { 500 }

        model.selectNext()
        update(panel)

        XCTAssertTrue(table.drop.isMoving)
        table.drop.step(at: 502)
        XCTAssertFalse(table.drop.isMoving)
        XCTAssertEqual(table.drop.frame, SelectionDrop.rect(forRow: table.rect(ofRow: 1)))
    }

    func testTheDropJumpsUnderReduceMotion() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)
        table.drop.reducesMotion = { true }

        model.selectNext()
        update(panel)

        XCTAssertFalse(table.drop.isMoving)
        XCTAssertEqual(table.drop.frame, SelectionDrop.rect(forRow: table.rect(ofRow: 1)))
    }

    func testTypingPutsTheDropOnTheSelectedResultAtOnce() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)
        table.drop.reducesMotion = { false }
        table.drop.now = { 500 }

        // "app" also offers the Scope Apps, above the Result still selected.
        for (query, row) in [("app", 1), ("app 1", 0), ("app 1", 0)] {
            model.query = query
            update(panel)
            XCTAssertFalse(table.drop.isMoving, query)
            XCTAssertEqual(table.drop.frame, SelectionDrop.rect(forRow: table.rect(ofRow: row)), query)
            table.enumerateAvailableRowViews { rowView, row in
                XCTAssertNil(rowView.layer?.animationKeys(), "row \(row) animates")
            }
        }
    }

    func testTheDropHidesWhileTheCommandKListIsOpen() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)

        model.toggleActions()
        update(panel)
        XCTAssertTrue(table.drop.isHidden)

        model.closeActions()
        update(panel)
        XCTAssertFalse(table.drop.isHidden)
    }

    // The pointer and clicks.

    func testThePointerSelectsTheRowItMovesOntoButAStillPointerSelectsNothing() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)
        table.pointerLocation = { NSPoint(x: 100, y: 100) }

        table.mouseMoved(with: try mouse(.mouseMoved, onRow: 2, of: table))
        XCTAssertEqual(model.selectedIndex, 2)
        update(panel)

        // New rows under the same pointer, as while typing.
        model.query = "app 1"
        update(panel)
        table.mouseMoved(with: try mouse(.mouseMoved, onRow: 1, of: table))
        XCTAssertEqual(model.selectedIndex, 0)

        table.pointerLocation = { NSPoint(x: 100, y: 120) }
        table.mouseMoved(with: try mouse(.mouseMoved, onRow: 1, of: table))
        XCTAssertEqual(model.selectedIndex, 1)
    }

    func testASelectionThePointerMadeDoesNotScrollTheList() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)
        let clip = try XCTUnwrap(table.enclosingScrollView?.contentView)
        clip.scroll(to: NSPoint(x: 0, y: 2 * SearchView.rowHeight))
        let scrolled = clip.bounds.origin
        table.pointerLocation = { NSPoint(x: 10, y: 10) }

        table.mouseMoved(with: try mouse(.mouseMoved, onRow: 9, of: table))
        update(panel)

        XCTAssertEqual(model.selectedIndex, 9)
        XCTAssertEqual(clip.bounds.origin, scrolled)
    }

    func testAClickOnARowOpensItAndTheSearchFieldKeepsTheKeyboard() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)
        let field = try XCTUnwrap(panel.queryField)
        XCTAssertTrue(panel.makeFirstResponder(field))
        let editor = panel.firstResponder

        table.mouseDown(with: try mouse(.leftMouseDown, onRow: 1, of: table))
        table.mouseUp(with: try mouse(.leftMouseUp, onRow: 1, of: table))

        XCTAssertEqual(opened.map(\.name), [model.results[1].name])
        XCTAssertFalse(table.acceptsFirstResponder)
        XCTAssertTrue(panel.firstResponder === editor)
        XCTAssertEqual(table.selectedRowIndexes.count, 0)
    }

    func testAPressReleasedOverAnotherRowOpensNothing() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        update(panel)
        let table = try table(in: panel)

        table.mouseDown(with: try mouse(.leftMouseDown, onRow: 1, of: table))
        table.mouseUp(with: try mouse(.leftMouseUp, onRow: 3, of: table))

        XCTAssertEqual(opened, [])
    }

    // What assistive apps are told.

    func testEachRowSaysWhatItShowsAndTheSelectedRowIsSelected() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        model.selectNext()
        update(panel)
        let table = try table(in: panel)

        let first = try XCTUnwrap(table.rowView(atRow: 0, makeIfNecessary: false))
        let second = try XCTUnwrap(table.rowView(atRow: 1, makeIfNecessary: false))
        XCTAssertEqual(first.accessibilityLabel(), "\(model.results[0].name), App")
        XCTAssertEqual(cell(table, row: 0)?.accessibilityLabel(), "\(model.results[0].name), App")
        XCTAssertFalse(first.isAccessibilitySelected())
        XCTAssertTrue(second.isAccessibilitySelected())
        XCTAssertEqual(table.accessibilitySelectedRows()?.count, 1)
        XCTAssertTrue((table.accessibilitySelectedRows()?.first as AnyObject?) === second)
    }

    // Drawing offscreen, as the screenshots do.

    /// Draws what the panel's glass holds over the window background, which
    /// stands in for the glass: drawn offscreen, glass hides what it holds.
    private func render(_ panel: SearchPanel) throws -> (NSBitmapImageRep, NSView) {
        let glass = try XCTUnwrap(panel.glass)
        let content = try XCTUnwrap(glass.contentView)
        let bitmap = try XCTUnwrap(content.bitmapImageRepForCachingDisplay(in: content.bounds))
        let context = try XCTUnwrap(NSGraphicsContext(bitmapImageRep: bitmap))
        content.effectiveAppearance.performAsCurrentDrawingAppearance {
            NSGraphicsContext.saveGraphicsState()
            NSGraphicsContext.current = context
            NSColor.windowBackgroundColor.setFill()
            content.bounds.fill()
            NSGraphicsContext.restoreGraphicsState()
            content.displayIgnoringOpacity(content.bounds, in: context)
        }
        return (bitmap, content)
    }

    /// The colour at `point`, in `content`'s coordinates, of `bitmap`.
    private func colour(_ bitmap: NSBitmapImageRep, at point: NSPoint, in content: NSView)
        -> (r: Int, g: Int, b: Int)
    {
        let scale = CGFloat(bitmap.pixelsWide) / content.bounds.width
        let top = content.isFlipped ? point.y : content.bounds.height - point.y
        let colour = bitmap.colorAt(x: Int(point.x * scale), y: Int(top * scale))?
            .usingColorSpace(.sRGB)
        return (
            Int((colour?.redComponent ?? 0) * 255), Int((colour?.greenComponent ?? 0) * 255),
            Int((colour?.blueComponent ?? 0) * 255)
        )
    }

    /// Whether any pixel of `row` from `from` to `to` points in differs from
    /// `background` by more than 60 in red.
    private func inked(
        _ bitmap: NSBitmapImageRep, _ content: NSView, _ table: ResultTableView, row: Int,
        from: CGFloat, to: CGFloat, background: (r: Int, g: Int, b: Int)
    ) -> Bool {
        let rect = table.convert(table.rect(ofRow: row), to: content)
        for x in stride(from: rect.minX + from, to: rect.minX + to, by: 0.5) {
            for y in stride(from: rect.minY + 6, to: rect.maxY - 6, by: 1) {
                let pixel = colour(bitmap, at: NSPoint(x: x, y: y), in: content)
                if abs(pixel.r - background.r) > 60 { return true }
            }
        }
        return false
    }

    func testDrawsTheDropAndTheTitlesInLightAndDarkAndFollowsTheAppearance() throws {
        let (panel, model) = try makePanel()
        model.query = "ap"
        model.selectNext()
        var backgrounds: [Int] = []
        for name in [NSAppearance.Name.aqua, .darkAqua] {
            panel.appearance = NSAppearance(named: name)
            update(panel)
            let table = try table(in: panel)
            let (bitmap, content) = try render(panel)
            func point(row: Int, x: CGFloat) -> NSPoint {
                let rect = table.convert(table.rect(ofRow: row), to: content)
                return NSPoint(x: rect.minX + x, y: rect.midY)
            }

            // The selected row has a faint Heat tint near its left edge, Ember
            // or Molten: more red than blue, where the background is grey.
            let selected = colour(bitmap, at: point(row: 1, x: 12), in: content)
            XCTAssertGreaterThan(selected.r, selected.b + 12, "\(name.rawValue): \(selected)")

            // The unselected first row: its background, a title drawn on it,
            // and nothing at its right, where its Kind's tag was.
            let background = colour(bitmap, at: point(row: 0, x: 12), in: content)
            // Faint: no channel is far from the background it tints.
            let apart = [
                abs(selected.r - background.r), abs(selected.g - background.g),
                abs(selected.b - background.b),
            ].max() ?? 0
            XCTAssertLessThan(apart, 80, "\(name.rawValue): the drop is not faint: \(selected)")
            XCTAssertLessThan(abs(background.r - background.b), 6, "\(name.rawValue): \(background)")
            backgrounds.append(background.r)
            let titleLeft = ResultCellView.listInset + ResultCellView.contentInset
                + ResultCellView.iconSide + ResultCellView.spacing
            XCTAssertTrue(
                inked(bitmap, content, table, row: 0, from: titleLeft, to: titleLeft + 40,
                    background: background), "\(name.rawValue): no title was drawn")
            let width = table.rect(ofRow: 0).width
            XCTAssertFalse(
                inked(bitmap, content, table, row: 0, from: width - 200, to: width - 10,
                    background: background), "\(name.rawValue): a tag is drawn at the right")

            // The selected row keeps its title's normal colour, and shows its
            // Key Hint at its right.
            let title = (0..<80).map { step in
                colour(bitmap, at: point(row: 1, x: titleLeft + CGFloat(step) / 2), in: content)
            }
            let darkest = title.map { $0.r + $0.g + $0.b }.min() ?? 0
            let lightest = title.map { $0.r + $0.g + $0.b }.max() ?? 0
            if name == .aqua {
                XCTAssertLessThan(darkest, 300, "light: the selected title is not dark")
            } else {
                XCTAssertGreaterThan(lightest, 600, "dark: the selected title is not light")
            }
            XCTAssertTrue(
                inked(bitmap, content, table, row: 1, from: width - 150, to: width - 18,
                    background: selected), "\(name.rawValue): no Key Hint was drawn")
        }
        XCTAssertGreaterThan(abs(backgrounds[0] - backgrounds[1]), 100, "\(backgrounds)")
    }

    func testUnderIncreaseContrastTheSelectedRowTakesTheSystemSelectionColours() throws {
        let setting = Heat.increasesContrast
        Heat.increasesContrast = { true }
        defer { Heat.increasesContrast = setting }
        let (panel, model) = try makePanel()
        model.query = "ap"
        model.selectNext()
        panel.appearance = NSAppearance(named: .aqua)
        update(panel)
        let table = try table(in: panel)
        let (bitmap, content) = try render(panel)
        let rect = table.convert(table.rect(ofRow: 1), to: content)

        let fill = colour(bitmap, at: NSPoint(x: rect.minX + 12, y: rect.midY), in: content)
        var expected: NSColor?
        NSAppearance(named: .aqua)?.performAsCurrentDrawingAppearance {
            expected = NSColor.selectedContentBackgroundColor.usingColorSpace(.sRGB)
        }
        let wanted = try XCTUnwrap(expected)
        // The bitmap is drawn in the screen's colour space, not sRGB, which
        // moves a saturated colour by up to about 15 in a channel.
        XCTAssertEqual(fill.r, Int(wanted.redComponent * 255), accuracy: 20, "\(fill)")
        XCTAssertEqual(fill.g, Int(wanted.greenComponent * 255), accuracy: 20, "\(fill)")
        XCTAssertEqual(fill.b, Int(wanted.blueComponent * 255), accuracy: 20, "\(fill)")

        // Its title is white on the fill.
        let titleLeft = ResultCellView.listInset + ResultCellView.contentInset
            + ResultCellView.iconSide + ResultCellView.spacing
        let lightest = (0..<80).map { step -> Int in
            let pixel = colour(
                bitmap, at: NSPoint(x: rect.minX + titleLeft + CGFloat(step) / 2, y: rect.midY - 1),
                in: content)
            return pixel.r + pixel.g + pixel.b
        }.max() ?? 0
        XCTAssertGreaterThan(lightest, 700, "the selected title is not white")
    }
}

/// Every place the list is scrolled to and every height it takes, and what
/// caused each, to say in a failure how it came to rest where it did.
@MainActor
private final class ScrollRecorder: NSObject {
    private(set) var lines: [String] = []
    private let table: NSTableView
    private let start = Date()

    init(_ table: NSTableView) {
        self.table = table
        super.init()
        table.postsFrameChangedNotifications = true
        let center = NotificationCenter.default
        center.addObserver(
            self, selector: #selector(changed), name: NSView.frameDidChangeNotification, object: table)
        guard let clip = table.enclosingScrollView?.contentView else { return }
        clip.postsBoundsChangedNotifications = true
        center.addObserver(
            self, selector: #selector(changed), name: NSView.boundsDidChangeNotification, object: clip)
    }

    @objc private func changed(_ notification: Notification) {
        guard let clip = table.enclosingScrollView?.contentView else { return }
        let within = clip.constrainBoundsRect(clip.bounds).origin.y
        let callers = Thread.callStackSymbols.dropFirst(5).prefix(14).map {
            $0.split(separator: " ", omittingEmptySubsequences: true).dropFirst(3).prefix(3).joined(separator: " ")
        }
        lines.append(
            "\(Int(Date().timeIntervalSince(start) * 1000)) ms: at \(clip.bounds.origin.y), may be at \(within), "
                + "clip \(clip.bounds.height), list \(table.frame.height), from \(callers.joined(separator: " < "))")
    }
}
