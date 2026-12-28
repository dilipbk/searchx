import AppKit
import XCTest

@testable import FerrolightKit

/// The Panel's geometry follows the rulebook (docs/design/RULEBOOK.md,
/// section 3.4), with its values from the design tokens (ADR 0014).
final class PanelLayoutTests: XCTestCase {
    /// L1: what is typed and the names under it start at one x, so the eye
    /// reads straight down from the Query to its matches.
    func testTypedTextAndNamesShareOneColumn() {
        let typed =
            SearchView.fieldPadding + SearchView.glassWidth + SearchView.glassSpacing
            + SearchView.fieldTextInset
        let names =
            ResultCellView.listInset + ResultCellView.contentInset + ResultCellView.iconSide
            + ResultCellView.spacing
        XCTAssertEqual(typed, 56)
        XCTAssertEqual(names, 56)
        XCTAssertEqual(SearchView.textColumn, 56)
    }

    /// L2: the magnifying glass is drawn in a box the size of a row's icon,
    /// so the glass and the icons share a centre.
    func testTheGlassAndTheIconsShareACentre() {
        XCTAssertEqual(SearchView.glassWidth, ResultCellView.iconSide)
        XCTAssertEqual(SearchView.fieldPadding + SearchView.glassWidth / 2, 30)
        XCTAssertEqual(
            ResultCellView.listInset + ResultCellView.contentInset + ResultCellView.iconSide / 2, 30)
    }

    /// S1 and S2: the Panel with no Results and the drop are capsules, and the
    /// drop's corners are concentric with the Panel's.
    func testThePanelAndTheDropAreConcentricCapsules() {
        XCTAssertEqual(SearchView.cornerRadius, 28)
        XCTAssertEqual(SearchView.cornerRadius, SearchView.fieldHeight / 2)
        XCTAssertEqual(SelectionDrop.radius, 20)
        XCTAssertEqual(SelectionDrop.radius, SearchView.cornerRadius - ResultCellView.listInset)
        XCTAssertEqual(
            SelectionDrop.radius, (SearchView.rowHeight - 2 * SelectionDrop.verticalInset) / 2)
    }

    /// S3: the first drop sits as far below the separator as it sits from the
    /// Panel's sides.
    func testTheDropSitsAsFarFromTheSeparatorAsFromTheSides() {
        XCTAssertEqual(SearchView.listPadding + SelectionDrop.verticalInset, ResultCellView.listInset)
    }

    /// O5: a line too long is shortened, never squeezed: squeezing it is slow, and every key draws every row.
    func testALineTooLongIsShortenedNotSqueezed() throws {
        let line = ResultCellView.text("report.pdf", ResultCellView.titleFont, .black, .middle)
        let style = try XCTUnwrap(
            line.attribute(.paragraphStyle, at: 0, effectiveRange: nil) as? NSParagraphStyle)

        XCTAssertFalse(style.allowsDefaultTighteningForTruncation)
        XCTAssertEqual(style.lineBreakMode, .byTruncatingMiddle)
    }

    /// T2: the Mac's five sizes, and the row's text in them.
    func testTheRowsUseTheFiveSizes() {
        let sizes: Set<CGFloat> = [10, 12, 15, 20, 24]
        for font in [
            ResultCellView.titleFont, ResultCellView.answerFont, ResultCellView.leadNameFont,
            ResultCellView.questionFont, ResultCellView.noticeFont, ResultCellView.subtitleFont,
            ResultCellView.keyHintFont, SearchView.fieldFont, SearchView.noteFont,
            SearchView.shortcutFont,
        ] {
            XCTAssertTrue(sizes.contains(font.pointSize), "\(font.pointSize)")
        }
        XCTAssertEqual(ResultCellView.subtitleFont.pointSize, ResultCellView.keyHintFont.pointSize)
    }
}
