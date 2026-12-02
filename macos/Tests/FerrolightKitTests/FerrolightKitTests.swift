import AppKit
import XCTest

@testable import FerrolightKit

final class CoreTests: XCTestCase {
    func testLinkedCoreReportsTheExpectedABIVersion() {
        XCTAssertEqual(Core.abiVersion, Core.expectedABIVersion)
        XCTAssertEqual(Core.abiVersion, 1)
    }
}

@MainActor
final class SearchPanelTests: XCTestCase {
    func testIsABorderlessFloatingPanelThatCanTakeTheKeyboard() {
        let panel = SearchPanel(
            content: SearchView(query: "vis", rows: [ResultRow(id: 1, name: "Notes", kind: "App")]))
        XCTAssertTrue(panel.styleMask.contains(.borderless))
        XCTAssertTrue(panel.styleMask.contains(.nonactivatingPanel))
        XCTAssertTrue(panel.isFloatingPanel)
        XCTAssertEqual(panel.level, .floating)
        XCTAssertTrue(panel.canBecomeKey)
        XCTAssertFalse(panel.isVisible)
    }

    func testIsSizedToItsContent() {
        let panel = SearchPanel(content: SearchView(query: "", rows: []))
        XCTAssertEqual(panel.frame.width, SearchView.width)
        XCTAssertGreaterThan(panel.frame.height, 0)
    }

    func testGrowsWithItsRows() {
        let empty = SearchPanel(content: SearchView(query: "", rows: []))
        let rows = (1...3).map { ResultRow(id: $0, name: "App \($0)", kind: "App") }
        let full = SearchPanel(content: SearchView(query: "", rows: rows))
        XCTAssertGreaterThan(full.frame.height, empty.frame.height)
    }
}
