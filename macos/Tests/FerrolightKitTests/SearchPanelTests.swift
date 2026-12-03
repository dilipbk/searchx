import AppKit
import XCTest

@testable import FerrolightKit

/// The window is checked by screenshots and on a real Mac; these only guard how
/// the panel is built, as they did before it showed real Results.
@MainActor
final class SearchPanelTests: XCTestCase {
    private func makePanel(apps: [String] = []) throws -> (SearchPanel, SearchModel) {
        let core = try XCTUnwrap(Core())
        core.replaceItems(kind: .app, items: apps.map { Item(name: $0, locator: "/Applications/\($0).app") })
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        return (SearchPanel(model: model, icons: .placeholder), model)
    }

    func testIsABorderlessFloatingPanelThatCanTakeTheKeyboard() throws {
        let (panel, _) = try makePanel()
        XCTAssertTrue(panel.styleMask.contains(.borderless))
        XCTAssertTrue(panel.styleMask.contains(.nonactivatingPanel))
        XCTAssertTrue(panel.isFloatingPanel)
        XCTAssertEqual(panel.level, .floating)
        XCTAssertTrue(panel.canBecomeKey)
        XCTAssertTrue(panel.collectionBehavior.contains(.canJoinAllSpaces))
        XCTAssertTrue(panel.collectionBehavior.contains(.fullScreenAuxiliary))
        XCTAssertFalse(panel.isVisible)
    }

    func testIsSizedToItsContent() throws {
        let (panel, _) = try makePanel()
        XCTAssertEqual(panel.frame.width, SearchView.width)
        XCTAssertGreaterThan(panel.frame.height, 0)
    }

    func testGrowsWithItsRows() throws {
        let (panel, model) = try makePanel(apps: ["App 1", "App 2", "App 3"])
        let empty = panel.frame.height

        model.query = "app"

        XCTAssertGreaterThan(panel.frame.height, empty)
    }

    func testTakesNoRowForAnInstantAnswerDrawnInTheField() throws {
        let (panel, model) = try makePanel(apps: ["App 1"])

        model.query = "120 + 15%"

        XCTAssertEqual(model.results.map(\.kind), [.answer])
        XCTAssertEqual(panel.frame.height, SearchView.fieldHeight)
    }
}
