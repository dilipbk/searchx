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
        model.query = "app"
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
        model.query = "app"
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
        model.query = "app"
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
        model.query = "app"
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
        model.query = "app"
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
        model.query = "app"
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
        model.query = "app"
        for _ in 0..<3 { model.selectNext() }
        update(panel)
        let table = try table(in: panel)

        XCTAssertTrue(table.visibleRect.contains(table.rect(ofRow: 0)), "row 0 is not on screen")
    }

    // The pointer and clicks.

    func testThePointerSelectsTheRowItMovesOntoButAStillPointerSelectsNothing() throws {
        let (panel, model) = try makePanel()
        model.query = "app"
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
        model.query = "app"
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
        model.query = "app"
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
        model.query = "app"
        update(panel)
        let table = try table(in: panel)

        table.mouseDown(with: try mouse(.leftMouseDown, onRow: 1, of: table))
        table.mouseUp(with: try mouse(.leftMouseUp, onRow: 3, of: table))

        XCTAssertEqual(opened, [])
    }

    // What assistive apps are told.

    func testEachRowSaysWhatItShowsAndTheSelectedRowIsSelected() throws {
        let (panel, model) = try makePanel()
        model.query = "app"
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
        let glass = try XCTUnwrap(panel.contentView as? NSGlassEffectView)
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

    func testDrawsTheSelectionAndTheTitlesInLightAndDarkAndFollowsTheAppearance() throws {
        let (panel, model) = try makePanel()
        model.query = "app"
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

            // The selected row is filled with the accent colour near its left edge.
            let selected = colour(bitmap, at: point(row: 1, x: 12), in: content)
            XCTAssertGreaterThan(selected.b, selected.r + 50, "\(name.rawValue): \(selected)")

            // The unselected first row: its background, and a title drawn on it.
            let background = colour(bitmap, at: point(row: 0, x: 12), in: content)
            backgrounds.append(background.r)
            var inked = false
            let titleLeft = ResultCellView.listInset + ResultCellView.contentInset
                + ResultCellView.iconSide + ResultCellView.spacing
            for x in stride(from: titleLeft, to: titleLeft + 40, by: 0.5) {
                let pixel = colour(bitmap, at: point(row: 0, x: x), in: content)
                if abs(pixel.r - background.r) > 60 { inked = true }
            }
            XCTAssertTrue(inked, "\(name.rawValue): no title was drawn")
        }
        XCTAssertGreaterThan(abs(backgrounds[0] - backgrounds[1]), 100, "\(backgrounds)")
    }
}
