import AppKit
import SwiftUI
import XCTest

@testable import FerrolightKit

/// The Panel's text must read over whatever wallpaper is behind its glass.
///
/// The glass is modelled as letting through a range of greys: in dark
/// appearance up to 80% of a white wallpaper's brightness, as measured on a
/// person's screenshot over a bright beach photo, and in light appearance from
/// 150 over black to white, as `FerrolightSnapshots --glass` measured on a Mac
/// (#217). The veil inside the glass is laid over that, and the text over the
/// veil, each blended as the screen blends them.
@MainActor
final class LegibilityTests: XCTestCase {
    /// The greys, 0 to 255, the glass shows a wallpaper as in each appearance,
    /// as `brand/tools/tokens.py` models them.
    private static let through: [NSAppearance.Name: ClosedRange<Int>] = [
        .aqua: 150...255, .darkAqua: 0...204,
    ]

    private static let appearances: [NSAppearance.Name] = [.aqua, .darkAqua]

    private var savedReducesTransparency: (() -> Bool)!
    private var savedIncreasesContrast: (() -> Bool)!

    // The glass lets the wallpaper through, as it does unless Reduce
    // Transparency is on, as it is on the runners.
    override func setUp() {
        super.setUp()
        savedReducesTransparency = Legibility.reducesTransparency
        Legibility.reducesTransparency = { false }
        savedIncreasesContrast = Heat.increasesContrast
        Heat.increasesContrast = { false }
    }

    override func tearDown() {
        Legibility.reducesTransparency = savedReducesTransparency
        Heat.increasesContrast = savedIncreasesContrast
        super.tearDown()
    }

    /// The lowest contrast `text` has with what is behind it, over every grey
    /// the glass can let through in `appearance`, with the veil between.
    private func worstContrast(_ text: NSColor, in name: NSAppearance.Name) throws -> Double {
        let appearance = try XCTUnwrap(NSAppearance(named: name))
        let veil = try XCTUnwrap(Legibility.veilColor(for: appearance))
        let ink = try resolved(text, in: appearance)
        let wash = try resolved(veil, in: appearance)
        var worst = Double.infinity
        for through in Self.through[name] ?? 0...255 {
            let wallpaper = Double(through) / 255
            let behind = (0..<3).map { wash.rgb[$0] * wash.alpha + wallpaper * (1 - wash.alpha) }
            let drawn = (0..<3).map { ink.rgb[$0] * ink.alpha + behind[$0] * (1 - ink.alpha) }
            worst = min(worst, Self.contrast(drawn, behind))
        }
        return worst
    }

    private func resolved(_ colour: NSColor, in appearance: NSAppearance) throws
        -> (rgb: [Double], alpha: Double)
    {
        var result: (rgb: [Double], alpha: Double)?
        appearance.performAsCurrentDrawingAppearance {
            if let srgb = colour.usingColorSpace(.sRGB) {
                result = (
                    [srgb.redComponent, srgb.greenComponent, srgb.blueComponent].map(Double.init),
                    Double(srgb.alphaComponent)
                )
            }
        }
        return try XCTUnwrap(result, "\(colour) has no sRGB form")
    }

    /// WCAG's contrast ratio between two sRGB colours.
    private static func contrast(_ a: [Double], _ b: [Double]) -> Double {
        func luminance(_ rgb: [Double]) -> Double {
            let linear = rgb.map { $0 <= 0.04045 ? $0 / 12.92 : pow(($0 + 0.055) / 1.055, 2.4) }
            return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]
        }
        let (la, lb) = (luminance(a), luminance(b))
        return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)
    }

    func testNamesReadOverAnyWallpaper() throws {
        for name in Self.appearances {
            XCTAssertGreaterThanOrEqual(
                try worstContrast(Legibility.primaryText, in: name), 4.5, name.rawValue)
        }
    }

    // Paths, Key Hints and the shortcut column are small: they need the
    // contrast of body text.
    func testPathsAndKeyHintsReadOverAnyWallpaper() throws {
        for name in Self.appearances {
            XCTAssertGreaterThanOrEqual(
                try worstContrast(Legibility.secondaryText, in: name), 4.5, name.rawValue)
        }
    }

    // The placeholder, the Completion and an answer's note are fainter on
    // purpose, so they do not read as typed, but they must still be read.
    func testFaintTextStillReadsOverAnyWallpaper() throws {
        for name in Self.appearances {
            XCTAssertGreaterThanOrEqual(
                try worstContrast(Legibility.faintText, in: name), 3, name.rawValue)
        }
    }

    // The caret and the drop's edge are Heat at full strength: a state's
    // indicator needs 3:1 (C4, ADR 0015).
    func testHeatShowsOverAnyWallpaper() throws {
        for name in Self.appearances {
            XCTAssertGreaterThanOrEqual(try worstContrast(Heat.color, in: name), 3, name.rawValue)
        }
    }

    func testTheColoursOfCodeReadOverAnyWallpaper() throws {
        for kind in Core.CodePart.Kind.allCases {
            for name in Self.appearances {
                XCTAssertGreaterThanOrEqual(
                    try worstContrast(Legibility.color(ofCode: kind), in: name), 4.5,
                    "\(kind) \(name.rawValue)")
            }
        }
    }

    func testCodeHasNoColoursUnderIncreaseContrast() throws {
        Heat.increasesContrast = { true }
        for name in Self.appearances {
            let appearance = try XCTUnwrap(NSAppearance(named: name))
            let text = try resolved(Legibility.primaryText, in: appearance)
            for kind in Core.CodePart.Kind.allCases {
                let part = try resolved(Legibility.color(ofCode: kind), in: appearance)
                XCTAssertEqual(part.rgb, text.rgb, "\(kind) \(name.rawValue)")
                XCTAssertEqual(part.alpha, text.alpha, "\(kind) \(name.rawValue)")
            }
        }
    }

    // Without it, the system's own secondary grey nearly disappears over a
    // bright wallpaper: what was found on a Mac.
    func testTheSystemsGreyOnBareGlassDoesNot() throws {
        let appearance = try XCTUnwrap(NSAppearance(named: .darkAqua))
        let grey = try resolved(.secondaryLabelColor, in: appearance)
        let wallpaper = 204.0 / 255
        let behind = [wallpaper, wallpaper, wallpaper]
        let drawn = (0..<3).map { grey.rgb[$0] * grey.alpha + wallpaper * (1 - grey.alpha) }
        XCTAssertLessThan(Self.contrast(drawn, behind), 2)
    }

    func testFaintTextIsFainterThanSecondaryTextWhichIsFainterThanNames() throws {
        for name in Self.appearances {
            let appearance = try XCTUnwrap(NSAppearance(named: name))
            let primary = try resolved(Legibility.primaryText, in: appearance).alpha
            let secondary = try resolved(Legibility.secondaryText, in: appearance).alpha
            let faint = try resolved(Legibility.faintText, in: appearance).alpha
            XCTAssertGreaterThan(primary, secondary, name.rawValue)
            XCTAssertGreaterThan(secondary, faint, name.rawValue)
        }
    }

    // Under Reduce Transparency the glass is already solid, so no veil is laid.
    func testNoVeilUnderReduceTransparency() throws {
        Legibility.reducesTransparency = { true }
        for name in Self.appearances {
            XCTAssertNil(Legibility.veilColor(for: try XCTUnwrap(NSAppearance(named: name))))
        }
    }

    // The rows draw their paths, Key Hints and shortcuts in the secondary text
    // colour, except on the solid selection under Increase Contrast.
    func testRowsDrawTheirQuietTextInTheSecondaryTextColour() {
        XCTAssertEqual(ResultCellView.quietColour(onFill: false), Legibility.secondaryText)
        XCTAssertEqual(ResultCellView.strongColour(onFill: false), Legibility.primaryText)
    }

    // The field's placeholder, Completion and an answer's note are faint text.
    func testTheFieldDrawsItsGreyTextInTheFaintTextColour() {
        let placeholder = QueryField.placeholder("Apps, files, answers…")
        XCTAssertEqual(
            placeholder.attribute(.foregroundColor, at: 0, effectiveRange: nil) as? NSColor,
            Legibility.faintText)
    }

    // MARK: Increase Contrast

    // Names and typed text turn solid with the greys: at the system label
    // colour's 85%, they would be drawn lighter than the paths and the
    // Completion beside them.
    func testTextTurnsSolidUnderIncreaseContrast() throws {
        Heat.increasesContrast = { true }
        for (name, level) in [(NSAppearance.Name.aqua, 0.0), (.darkAqua, 1.0)] {
            let appearance = try XCTUnwrap(NSAppearance(named: name))
            for text in [Legibility.primaryText, Legibility.secondaryText] {
                let ink = try resolved(text, in: appearance)
                XCTAssertEqual(ink.alpha, 1, accuracy: 0.001, name.rawValue)
                XCTAssertEqual(ink.rgb, [level, level, level], name.rawValue)
            }
        }
    }

    // Faint text grows stronger, but not as strong as what was typed. Increase
    // Contrast also turns on Reduce Transparency, so its ground is the window's
    // own; 7:1 is WCAG's enhanced contrast.
    func testFaintTextStaysFainterThanTypedTextUnderIncreaseContrast() throws {
        Heat.increasesContrast = { true }
        for name in Self.appearances {
            let appearance = try XCTUnwrap(NSAppearance(named: name))
            let ground = try resolved(.windowBackgroundColor, in: appearance).rgb
            func ratio(_ text: NSColor) throws -> Double {
                let ink = try resolved(text, in: appearance)
                let drawn = (0..<3).map { ink.rgb[$0] * ink.alpha + ground[$0] * (1 - ink.alpha) }
                return Self.contrast(drawn, ground)
            }
            XCTAssertGreaterThanOrEqual(try ratio(Legibility.faintText), 7, name.rawValue)
            XCTAssertGreaterThan(
                try ratio(Legibility.primaryText), try ratio(Legibility.faintText), name.rawValue)
        }
    }

    // Rule C5: strength alone does not tell the Completion from the typed text
    // it touches, so there it is underlined.
    func testTheCompletionIsUnderlinedOnlyUnderIncreaseContrast() throws {
        for name in Self.appearances {
            let appearance = try XCTUnwrap(NSAppearance(named: name))
            for contrast in [false, true] {
                Heat.increasesContrast = { contrast }
                let text = QueryTextField.completionText(
                    "minal", font: SearchView.fieldFont, in: appearance)
                let underline = text.attribute(.underlineStyle, at: 0, effectiveRange: nil) as? Int
                XCTAssertEqual(
                    underline, contrast ? NSUnderlineStyle.single.rawValue : nil, name.rawValue)
                XCTAssertEqual(
                    text.attribute(.foregroundColor, at: 0, effectiveRange: nil) as? NSColor,
                    Legibility.faintText)
            }
        }
    }

    func testTheFieldDrawsWhatIsTypedInTheTypedTextColour() throws {
        let core = try XCTUnwrap(Core())
        let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
        let panel = SearchPanel(model: model, icons: .placeholder)
        panel.contentView?.layoutSubtreeIfNeeded()
        XCTAssertEqual(try XCTUnwrap(panel.queryField).textColor, Legibility.primaryText)
    }
}
