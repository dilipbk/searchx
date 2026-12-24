import AppKit
import XCTest

@testable import FerrolightKit

/// The line that says something was copied, where the panel was (rulebook, E11).
@MainActor
final class CopiedLineTests: XCTestCase {
    private let panel = NSRect(x: 100, y: 200, width: 680, height: 400)

    func testItSitsAtThePanelsTopAndMiddleAsWideAsItsWordsAndNoWiderThanTheResults() {
        let line = CopiedLine()
        defer { line.hide() }

        line.show(CopiedLine.words(for: "138"), in: panel)

        XCTAssertTrue(line.window.isVisible)
        XCTAssertFalse(line.window.canBecomeKey)
        XCTAssertTrue(line.window.ignoresMouseEvents)
        let short = line.window.frame
        XCTAssertEqual(short.height, SearchView.fieldHeight)
        XCTAssertEqual(short.maxY, panel.maxY)
        XCTAssertEqual(short.midX, panel.midX, accuracy: 1)
        XCTAssertLessThan(short.width, 250)

        line.show(CopiedLine.words(for: String(repeating: "/a long folder", count: 40)), in: panel)

        XCTAssertLessThanOrEqual(line.window.frame.width, SearchView.width)
        XCTAssertGreaterThan(line.window.frame.width, short.width)
    }

    func testItGoesAwayByItselfAndAtOnceUnderReduceMotion() {
        for reduces in [false, true] {
            let line = CopiedLine()
            line.reducesMotion = { reduces }

            line.show("Copied 138", in: panel, for: 0.05)

            XCTAssertTrue(line.window.isVisible)
            RunLoop.main.run(until: Date().addingTimeInterval(0.5))
            XCTAssertFalse(line.window.isVisible, "Reduce Motion \(reduces)")
        }
    }

    func testTheFieldsRightOffersToUndoADeleteBeforeItNamesTheScope() {
        let clipboard = ChosenScope(label: "Clipboard history", prefix: "/clipboard ")
        XCTAssertNil(SearchView.fieldNote(text: "", chip: clipboard, deletedToUndo: 0))
        XCTAssertEqual(
            SearchView.fieldNote(text: "inv", chip: clipboard, deletedToUndo: 0), "Clipboard history")
        XCTAssertEqual(
            SearchView.fieldNote(text: "", chip: clipboard, deletedToUndo: 1), "Deleted. ⌘Z to undo")
    }
}
