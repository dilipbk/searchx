import AppKit
import XCTest

@testable import FerrolightKit

/// What pasting a clipboard entry writes, as pasteboard items made in memory.
/// Writing them to the real pasteboard and pressing Command-V are checked on a
/// real Mac.
@MainActor
final class ClipboardPasterTests: XCTestCase {
    private let ferrolight = NSPasteboard.PasteboardType(PasteboardTypes.ferrolight)

    private func items(_ content: ClipboardContent, keepingFormatting: Bool = false)
        -> [NSPasteboardItem]
    {
        ClipboardPaster.items(for: content, keepingFormatting: keepingFormatting)
    }

    func testTextIsWrittenAsPlainTextMarkedAsFerrolightsOwn() {
        let written = items(.text("Meet at the north entrance"))

        XCTAssertEqual(written.count, 1)
        XCTAssertEqual(written[0].string(forType: .string), "Meet at the north entrance")
        XCTAssertNotNil(written[0].data(forType: ferrolight))
    }

    func testReturnWritesRichTextAsPlainTextAndOptionReturnKeepsItsFormatting() {
        let rtf = Data("{\\rtf1 {\\b Quarterly} summary}".utf8)
        let html = Data("<b>Quarterly</b> summary".utf8)
        let content = ClipboardContent.richText(plain: "Quarterly summary", html: html, rtf: rtf)

        let plain = items(content)
        let formatted = items(content, keepingFormatting: true)

        XCTAssertEqual(plain[0].string(forType: .string), "Quarterly summary")
        XCTAssertNil(plain[0].data(forType: .rtf))
        XCTAssertNil(plain[0].data(forType: .html))
        XCTAssertEqual(formatted[0].string(forType: .string), "Quarterly summary")
        XCTAssertEqual(formatted[0].data(forType: .rtf), rtf)
        XCTAssertEqual(formatted[0].data(forType: .html), html)
        XCTAssertNotNil(formatted[0].data(forType: ferrolight))
    }

    func testAnImageIsWrittenAsItsBytesInItsOwnFormat() throws {
        let png = try pngImage(width: 3, height: 2)

        let written = items(.image(png, format: .png, width: 3, height: 2))

        XCTAssertEqual(written.count, 1)
        XCTAssertEqual(written[0].data(forType: .png), png)
        XCTAssertNotNil(written[0].data(forType: ferrolight))
    }

    func testFilesAreWrittenAsFileURLsWithTheirPathsAsTextOneItemEach() {
        let paths = ["/Users/ana/Documents/report 2024.pdf", "/Users/ana/Pictures"]

        let written = items(.files(paths))

        XCTAssertEqual(written.count, 2)
        XCTAssertEqual(
            written.compactMap { item in
                item.string(forType: .fileURL).flatMap { URL(string: $0) }?.path
            },
            paths)
        XCTAssertEqual(written.compactMap { $0.string(forType: .string) }, paths)
        XCTAssertNotNil(written[0].data(forType: ferrolight))
    }
}
