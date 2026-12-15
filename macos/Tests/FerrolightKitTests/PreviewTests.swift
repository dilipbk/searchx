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
            Core.Preview(shows: .icon, size: nil, modified: nil))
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
