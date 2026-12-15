import AppKit
import XCTest

@testable import FerrolightKit

/// The menu-bar glyph: Ferrolight's F and its parallelogram in one colour, as a
/// template image macOS tints, in place of the stock search symbol (ADR 0010).
@MainActor
final class MenuBarGlyphTests: XCTestCase {
    func testTheGlyphIsATemplateImageSoMacOSTintsItForTheMenuBar() {
        XCTAssertTrue(MenuBarGlyph.image().isTemplate)
    }

    func testTheGlyphIs18PointsSquareAndNamedForVoiceOver() {
        let image = MenuBarGlyph.image()
        XCTAssertEqual(image.size, NSSize(width: 18, height: 18))
        XCTAssertEqual(image.accessibilityDescription, "Ferrolight")
    }

    func testTheMenuBarShowsTheGlyphNotTheStockSearchSymbol() {
        let image = AppController.menuBarImage()
        XCTAssertTrue(image.isTemplate)
        XCTAssertEqual(image.accessibilityDescription, "Ferrolight")
        XCTAssertEqual(
            pixels(of: image, side: 100), pixels(of: MenuBarGlyph.image(), side: 100),
            "the status item draws the Ferrolight glyph")
    }

    /// Points in the glyph's 1 × 1 square, y down, from the F's geometry in
    /// brand/tools/draw.py.
    func testTheGlyphDrawsTheFAndAParallelogramSetApartFromIt() {
        let side = 200
        let alpha = pixels(of: MenuBarGlyph.image(), side: side)
        func at(_ x: Double, _ y: Double) -> UInt8 {
            alpha[Int(y * Double(side)) * side + Int(x * Double(side))]
        }
        XCTAssertGreaterThan(at(0.733, 0.230), 200, "the top bar is drawn")
        XCTAssertGreaterThan(at(0.374, 0.784), 200, "the lower stem is drawn")
        XCTAssertGreaterThan(at(0.172, 0.727), 200, "the parallelogram is drawn")
        XCTAssertLessThan(at(0.285, 0.727), 30, "a gap parts the parallelogram from the lower stem")
        XCTAssertLessThan(at(0.241, 0.571), 30, "a gap parts the parallelogram from the upper stem")
    }

    func testTheGlyphFillsMostOfItsWidthAndStaysInsideItsBox() {
        let side = 200
        let alpha = pixels(of: MenuBarGlyph.image(), side: side)
        let columns = (0..<side).filter { x in (0..<side).contains { alpha[$0 * side + x] > 128 } }
        let rows = (0..<side).filter { y in (0..<side).contains { alpha[y * side + $0] > 128 } }
        XCTAssertGreaterThan(columns.count, side * 88 / 100)
        XCTAssertGreaterThan(rows.count, side * 60 / 100)
        XCTAssertFalse(columns.contains(0) || columns.contains(side - 1))
        XCTAssertFalse(rows.contains(0) || rows.contains(side - 1))
    }

    /// The image's alpha, drawn into a side × side bitmap, row by row from the top.
    private func pixels(of image: NSImage, side: Int) -> [UInt8] {
        let rep = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: side, pixelsHigh: side, bitsPerSample: 8,
            samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
            bytesPerRow: side * 4, bitsPerPixel: 32)!
        NSGraphicsContext.saveGraphicsState()
        NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
        image.draw(in: NSRect(x: 0, y: 0, width: side, height: side))
        NSGraphicsContext.restoreGraphicsState()
        var alpha = [UInt8](repeating: 0, count: side * side)
        for y in 0..<side {
            for x in 0..<side {
                alpha[y * side + x] = UInt8(rep.colorAt(x: x, y: y)!.alphaComponent * 255)
            }
        }
        return alpha
    }
}
