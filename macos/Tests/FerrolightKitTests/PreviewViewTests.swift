import AppKit
import SwiftUI
import XCTest

@testable import FerrolightKit

/// What the Preview says about a Result, and that it belongs to the one shown.
/// How it looks is checked by screenshots.
@MainActor
final class PreviewViewTests: XCTestCase {
    private let report = SearchResult(
        name: "report.pdf", locator: "/Users/ana/report.pdf", kind: .file, tier: nil)
    private let modified = Date(timeIntervalSince1970: 1_765_000_000)

    private func read(size: UInt64?, type: String?) -> PreviewLoader.Read {
        PreviewLoader.Read(
            preview: Core.Preview(
                shows: .icon, size: size, modified: type == nil ? nil : modified), type: type)
    }

    func testAFilesDetailsAreItsTypeAndSizeThenWhenItLastChanged() {
        let changed = "Changed " + modified.formatted(date: .abbreviated, time: .shortened)

        XCTAssertEqual(
            PreviewView.details(read(size: 1_200_000, type: "PDF document"), for: report),
            ["PDF document · 1.2 MB", changed])
        XCTAssertEqual(
            PreviewView.details(read(size: nil, type: "Folder"), for: report), ["Folder", changed])
    }

    func testAFileThatIsGoneHasNoDetails() {
        XCTAssertEqual(PreviewView.details(read(size: nil, type: nil), for: report), [])
    }

    // Safari in the Applications folder is a link to where macOS keeps it.
    func testAnAppIsAnApplicationEvenWhereItIsALink() {
        let safari = SearchResult(
            name: "Safari", locator: "/Applications/Safari.app", kind: .app, tier: nil)

        XCTAssertEqual(
            PreviewView.details(read(size: nil, type: "Alias"), for: safari).first, "Application")
        XCTAssertEqual(PreviewView.details(read(size: nil, type: nil), for: safari), [])
    }

    func testItIsNamedAsItsRowIs() {
        let search = SearchResult(
            name: "rust", locator: "https://www.google.com/search?q=rust", kind: .webSearch,
            tier: nil, lead: "Search the web for")

        XCTAssertEqual(PreviewView.name(of: report), "report.pdf")
        XCTAssertEqual(PreviewView.name(of: search), "Search the web for rust")
    }

    // The name moves with the selection; what was loaded for the Result before
    // must not be drawn under it.
    func testWhatWasLoadedForAnotherResultIsNotDrawn() {
        let other = SearchResult(
            name: "other.txt", locator: "/Users/ana/other.txt", kind: .file, tier: nil)
        let command = SearchResult(name: "Restart", locator: "restart", kind: .command, tier: nil)
        let loaded = PreviewLoader.Loaded(
            result: other, content: .text("other"), details: read(size: 1, type: "Text"))

        XCTAssertEqual(PreviewView.content(loaded, for: other), .text("other"))
        XCTAssertEqual(PreviewView.content(loaded, for: report), .nothingYet)
        XCTAssertEqual(PreviewView.content(nil, for: report), .nothingYet)
        XCTAssertEqual(PreviewView.content(loaded, for: command), .icon)
    }
}

extension SearchPanelTests {
    // The panel starts the Preview when it shows, and has it forget everything
    // it read when it hides.
    func testThePreviewIsLoadedOnlyWhileThePanelShows() async throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(kind: .app, items: [Item(name: "Safari", locator: "/no/Safari.app")])
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        let panel = SearchPanel(model: model, icons: .placeholder)
        model.togglePreview()
        model.query = "saf"
        XCTAssertNil(panel.preview.loaded)

        panel.show()
        XCTAssertEqual(panel.preview.loaded?.result.name, "Safari")
        panel.hide()

        XCTAssertNil(panel.preview.loaded)
    }

    func testAClickOnThePreviewLeavesTheKeyboardInTheField() throws {
        let core = try XCTUnwrap(Core())
        core.replaceItems(kind: .app, items: [Item(name: "Safari", locator: "/no/Safari.app")])
        let model = SearchModel(core: core, open: { _ in XCTFail("opened") }, copy: { _ in })
        let panel = SearchPanel(model: model, icons: .placeholder)
        model.togglePreview()
        model.query = "saf"
        panel.show()
        defer { panel.hide() }
        RunLoop.main.run(until: Date().addingTimeInterval(0.1))

        for type in [NSEvent.EventType.leftMouseDown, .leftMouseUp] {
            panel.sendEvent(
                try XCTUnwrap(
                    NSEvent.mouseEvent(
                        with: type, location: NSPoint(x: 850, y: 150), modifierFlags: [],
                        timestamp: 0, windowNumber: panel.windowNumber, context: nil,
                        eventNumber: 0, clickCount: 1, pressure: 1)))
        }

        XCTAssertTrue(panel.firstResponder is NSTextView)
        XCTAssertTrue(panel.isVisible)
    }
}
