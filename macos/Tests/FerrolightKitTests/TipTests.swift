import XCTest

@testable import FerrolightKit

/// The Tips, seen through the Swift wrapper. Their order and what is left out
/// are specified in Rust; these prove they cross the boundary intact, worded
/// for the Mac.
final class TipTests: XCTestCase {
    func testTheTipsComeInTurnWithTheirTextAndSignInTheMacsWords() throws {
        let core = try XCTUnwrap(Core())

        let tips = (0..<16).compactMap { _ in core.nextTip() }

        XCTAssertEqual(
            tips.first,
            Tip(
                title: "Narrow with /",
                text:
                    "Type / to see what you can search alone, then press Tab. Typing clip, app or file works too.",
                sign: .slash))
        XCTAssertEqual(
            tips.map(\.sign),
            [
                .slash, .keyword, .equals, .percent, .coin, .clock, .initials, .menu,
                .hotkey, .number, .snippet, .window, .none, .star, .tab, .eye,
            ], "clipboard history is off until chosen")
        XCTAssertEqual(
            tips[7].text,
            "⌘K lists what else you can do: reveal in Finder, copy the path, open with another app.")
        XCTAssertEqual(
            tips[8].text,
            "⌘K gives a Result a Keyword, such as ps for Photoshop, or a hotkey that opens it from any app."
        )
        XCTAssertEqual(tips[10].title, "Text you type often")
        XCTAssertEqual(tips[11].title, "Back to a window")
        XCTAssertEqual(tips[12].title, "Your Mac on command")
        XCTAssertEqual(core.nextTip()?.sign, .slash, "they wrap round")
    }

    func testTheClipboardTipComesOnceClipboardHistoryIsOn() throws {
        let data = try TempFolder("tips")
        let core = try XCTUnwrap(Core())
        XCTAssertTrue(core.setDataDirectory(data.path))
        XCTAssertEqual(core.setSetting("clipboard.keep_history", to: true), .saved)
        XCTAssertEqual(core.setSetting("privacy.download_exchange_rates", to: false), .saved)

        let signs = (0..<16).compactMap { _ in core.nextTip()?.sign }

        XCTAssertTrue(signs.contains(.clipboard))
        XCTAssertFalse(signs.contains(.coin))
        let again = (0..<16).compactMap { _ in core.nextTip() }
        let clipboard = try XCTUnwrap(again.first { $0.sign == .clipboard })
        XCTAssertTrue(clipboard.text.hasSuffix("⌥↩ keeps formatting."))
    }
}
