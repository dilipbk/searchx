import AppKit
import Carbon.HIToolbox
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
        let photo = PreviewLoader.Read(
            preview: Core.Preview(shows: .picture, size: 3_100_000, modified: nil),
            type: "PNG image", pixels: CGSize(width: 2560, height: 1440))
        XCTAssertEqual(
            PreviewView.details(photo, for: report), ["PNG image · 2560 × 1440 · 3.1 MB"])
    }

    func testAQuicklinkShowsItsFullAddress() {
        let address = "https://www.google.com/search?q=rust%20tauri"
        let link = SearchResult(name: "Google", locator: address, kind: .quicklink, tier: nil)

        XCTAssertEqual(PreviewView.lines(nil, for: link).lines, [address])
    }

    func testAFileThatIsGoneHasNoDetails() {
        XCTAssertEqual(PreviewView.details(read(size: nil, type: nil), for: report), [])
    }

    // Only a copied file is known to have been there.
    func testACopiedFileThatIsGoneSaysSoAndWhereItWasCopiedFrom() {
        let copied = SearchResult(
            name: "report.pdf", locator: "", kind: .clipboard, tier: nil,
            clipboard: entry(from: "Finder", type: .document, content: .files))
        let gone = PreviewLoader.Read(
            preview: Core.Preview(shows: .icon, size: nil, modified: nil, isGone: true), type: nil)

        XCTAssertEqual(PreviewView.details(gone, for: copied), ["File no longer there"])
        XCTAssertEqual(PreviewView.details(gone, for: report), [])
    }

    private func entry(
        from app: String?, type: ClipboardEntryType, content: ClipboardContentKind = .text
    ) -> ClipboardDetails {
        ClipboardDetails(
            entryID: 1, copiedAt: modified, sourceApp: app, content: content, type: type,
            isPinned: false)
    }

    func testAClipboardEntrySaysWhereAndWhenItWasCopied() {
        let now = modified.addingTimeInterval(60)

        XCTAssertEqual(
            PreviewView.origin(of: entry(from: "Notes", type: .text), now: now),
            "Copied from Notes · 1 min ago")
        XCTAssertEqual(
            PreviewView.origin(of: entry(from: nil, type: .text), now: now), "Copied 1 min ago")
    }

    func testAColourIsReadOutEachWayItIsWritten() {
        XCTAssertEqual(
            PreviewView.spoken(.colour(0xF5A5_24FF), heading: "Color", lines: ["Copied just now"]),
            "Color, #F5A524, rgb(245 165 36), hsl(37 91% 55%), oklch(78.2% 0.158 72.3), Copied just now")
        XCTAssertEqual(PreviewView.spoken(.icon, heading: nil, lines: ["Folder"]), "Folder")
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
            result: other, content: .file("other"), details: read(size: 1, type: "Text"))

        XCTAssertEqual(PreviewView.content(loaded, for: other), .file("other"))
        XCTAssertEqual(PreviewView.content(loaded, for: report), .nothingYet)
        XCTAssertEqual(PreviewView.content(nil, for: report), .nothingYet)
        XCTAssertEqual(PreviewView.content(loaded, for: command), .icon)
    }

    func testTheResultLoadedIsDrawnUntilTheLoaderFollowsTheSelection() {
        let other = SearchResult(
            name: "other.txt", locator: "/Users/ana/other.txt", kind: .file, tier: nil)
        let loaded = PreviewLoader.Loaded(
            result: other, content: .icon, details: read(size: 1, type: "Text"))

        XCTAssertEqual(PreviewView.drawn(loaded, whileSelected: report).name, "other.txt")
        XCTAssertEqual(PreviewView.drawn(loaded, whileSelected: other).name, "other.txt")
        XCTAssertEqual(PreviewView.drawn(nil, whileSelected: report).name, "report.pdf")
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

    /// A panel with the Preview of `text`, copied, drawn beside its row.
    private func panel(copied text: String) throws -> (SearchPanel, SearchModel, TempFolder) {
        let folder = try TempFolder("panel-copied")
        let core = try coreWithClipboardHistory(in: folder)
        recordText("older", in: "Notes", secondsAgo: 60, core: core)
        recordText(text, in: "Notes", secondsAgo: 5, core: core)
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        let panel = SearchPanel(model: model, icons: .placeholder)
        model.togglePreview()
        model.query = SearchModel.clipboardHistoryQuery
        panel.show()
        RunLoop.main.run(until: Date().addingTimeInterval(0.4))
        return (panel, model, folder)
    }

    private func press(_ code: Int, _ modifiers: NSEvent.ModifierFlags, in panel: SearchPanel) throws {
        let function = code == kVK_DownArrow ? NSDownArrowFunctionKey : NSUpArrowFunctionKey
        let key = String(try XCTUnwrap(UnicodeScalar(function)))
        panel.sendEvent(
            try XCTUnwrap(
                NSEvent.keyEvent(
                    with: .keyDown, location: .zero,
                    modifierFlags: modifiers.union([.function, .numericPad]), timestamp: 0,
                    windowNumber: panel.windowNumber, context: nil, characters: key,
                    charactersIgnoringModifiers: key, isARepeat: false, keyCode: UInt16(code))))
        RunLoop.main.run(until: Date().addingTimeInterval(0.05))
    }

    func testOptionAndTheArrowsScrollACopiedTextToItsEndAndTheArrowsAloneMoveOn() throws {
        let text = (1...300).map { "line \($0)" }.joined(separator: "\n")
        let (panel, model, folder) = try self.panel(copied: text)
        defer { withExtendedLifetime(folder) { panel.hide() } }
        let scroller = try XCTUnwrap(panel.preview.scroller)
        XCTAssertTrue(panel.preview.hasMoreToRead)
        XCTAssertEqual(scroller.contentView.bounds.minY, 0, Self.geometry(of: scroller))

        try press(kVK_DownArrow, .option, in: panel)
        let once = scroller.contentView.bounds.minY
        XCTAssertGreaterThan(once, 0)
        XCTAssertLessThan(once, scroller.contentView.bounds.height)
        XCTAssertEqual(model.selectedIndex, 0)
        for _ in 0..<100 where scroller.hasMoreBelow {
            try press(kVK_DownArrow, .option, in: panel)
        }
        XCTAssertFalse(scroller.hasMoreBelow)
        XCTAssertFalse(panel.preview.hasMoreToRead)
        XCTAssertGreaterThan(scroller.contentView.bounds.minY, once)
        try press(kVK_UpArrow, .option, in: panel)
        XCTAssertTrue(panel.preview.hasMoreToRead)

        XCTAssertTrue(panel.firstResponder is NSTextView)
        try press(kVK_DownArrow, [], in: panel)
        XCTAssertEqual(model.selectedIndex, 1)
    }

    // Laid out in one piece, its lines wrapping, it once opened at its end.
    func testATextALittleLongerThanThePreviewOpensAtItsStart() throws {
        let paragraph = "After the launch we take a week with no new work, only answers to what people write in."
        let (panel, _, folder) = try self.panel(
            copied: Array(repeating: paragraph, count: 10).joined(separator: "\n\n"))
        defer { withExtendedLifetime(folder) { panel.hide() } }
        let scroller = try XCTUnwrap(panel.preview.scroller)

        XCTAssertEqual(scroller.contentView.bounds.minY, 0, Self.geometry(of: scroller))
        XCTAssertTrue(panel.preview.hasMoreToRead, Self.geometry(of: scroller))
    }

    private static func geometry(of scroller: NSScrollView) -> String {
        "text \(scroller.documentView?.frame ?? .null), seen \(scroller.contentView.bounds), insets \(scroller.contentInsets)"
    }

    func testAShortTextHasNothingToScrollTo() throws {
        let (panel, _, folder) = try self.panel(copied: "short")
        defer { withExtendedLifetime(folder) { panel.hide() } }

        let scroller = try XCTUnwrap(panel.preview.scroller)
        XCTAssertFalse(panel.preview.hasMoreToRead, Self.geometry(of: scroller))
        XCTAssertFalse(panel.preview.scroll(down: true), Self.geometry(of: scroller))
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
