import AppKit
import XCTest

@testable import FerrolightKit

/// Heat, the accent of the signature moments (ADR 0010).
final class HeatTests: XCTestCase {
    /// Heat as drawn in `appearance`, as "#RRGGBB".
    private func hex(_ color: NSColor, in appearance: NSAppearance.Name) throws -> String {
        let appearance = try XCTUnwrap(NSAppearance(named: appearance))
        var resolved: NSColor?
        appearance.performAsCurrentDrawingAppearance {
            resolved = color.usingColorSpace(.sRGB)
        }
        let rgb = try XCTUnwrap(resolved)
        let parts = [rgb.redComponent, rgb.greenComponent, rgb.blueComponent]
        return "#" + parts.map { String(format: "%02X", Int(($0 * 255).rounded())) }.joined()
    }

    func testIsEmberInLightAppearanceAndMoltenInDark() throws {
        XCTAssertEqual(try hex(Heat.color, in: .aqua), "#D9481F")
        XCTAssertEqual(try hex(Heat.color, in: .darkAqua), "#F5A524")
    }

    func testGivesWayToTheSystemAccentUnderIncreaseContrast() throws {
        let setting = Heat.increasesContrast
        Heat.increasesContrast = { true }
        defer { Heat.increasesContrast = setting }
        for appearance: NSAppearance.Name in [.aqua, .darkAqua] {
            XCTAssertEqual(
                try hex(Heat.color, in: appearance),
                try hex(.controlAccentColor, in: appearance), appearance.rawValue)
        }
    }
}
