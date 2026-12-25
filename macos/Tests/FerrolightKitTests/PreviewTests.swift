import Foundation
import XCTest

@testable import FerrolightKit

/// The Preview, seen through the Swift wrapper. What each file shows is
/// specified in Rust; these prove it crosses the boundary intact.
final class PreviewTests: XCTestCase {
    func testTextAPictureAndAnIconCrossWithTheirDetails() throws {
        let folder = try TempFolder("preview")
        for name in ["a.md", "a.png"] {
            try "# Café 東京".write(toFile: folder.at(name), atomically: true, encoding: .utf8)
        }

        let text = Core.preview(of: folder.at("a.md"))
        XCTAssertEqual(text.shows, .text("# Café 東京"))
        XCTAssertEqual(text.size, 14)
        XCTAssertEqual(try XCTUnwrap(text.modified).timeIntervalSinceNow, 0, accuracy: 60)
        XCTAssertEqual(Core.preview(of: folder.at("a.png")).shows, .picture)
        let here = Core.preview(of: folder.path)
        XCTAssertEqual(here.shows, .icon)
        XCTAssertNil(here.size)
        XCTAssertEqual(
            Core.preview(of: folder.at("gone")),
            Core.Preview(shows: .icon, size: nil, modified: nil, isGone: true))
    }

    func testAColourCrossesInEachNotation() {
        XCTAssertEqual(
            ColourNotation.allCases.map { $0.text(of: 0xF5A5_2480) },
            [
                "#F5A52480", "rgb(245 165 36 / 50%)", "hsl(37 91% 55% / 50%)",
                "oklch(78.2% 0.158 72.3 / 50%)",
            ])
    }

    func testWhetherItIsOnIsKeptForTheNextStart() throws {
        let data = try TempFolder("preview-kept")
        var core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(data.path))
        XCTAssertFalse(core.showsPreview)

        core.setShowsPreview(true)

        XCTAssertTrue(core.showsPreview)
        core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(data.path))
        XCTAssertTrue(core.showsPreview)
    }
}
