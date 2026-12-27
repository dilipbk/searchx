import AppKit

/// Heat, Ferrolight's accent (ADR 0010): Ember in light appearance and Molten
/// in dark. It marks only the signature moments, such as the caret and
/// the drop behind the Selected Result, and is never used for text.
public enum Heat {
    /// Ember, #D9481F, and Molten, #F5A524, from the design tokens (ADR 0014).
    static let ember = srgb(Tokens.Color.Heat.light)
    static let molten = srgb(Tokens.Color.Heat.dark)

    /// The colour a token gives as `0xRRGGBB`.
    static func srgb(_ hex: UInt32) -> NSColor {
        NSColor(
            srgbRed: CGFloat((hex >> 16) & 0xFF) / 255, green: CGFloat((hex >> 8) & 0xFF) / 255,
            blue: CGFloat(hex & 0xFF) / 255, alpha: 1)
    }

    /// Whether Increase Contrast is on. The screenshots and the tests set it, as
    /// an appearance made by name never has high contrast.
    public static var increasesContrast: () -> Bool = {
        NSWorkspace.shared.accessibilityDisplayShouldIncreaseContrast
    }

    /// Ember or Molten for the appearance it is drawn in; under Increase
    /// Contrast, the system accent instead.
    static let color = NSColor(name: "Heat") { appearance in
        let match = appearance.bestMatch(from: [
            .aqua, .darkAqua, .accessibilityHighContrastAqua, .accessibilityHighContrastDarkAqua,
        ])
        if increasesContrast() || (match != .aqua && match != .darkAqua) {
            return Tokens.Color.Heat.contrast
        }
        return match == .darkAqua ? molten : ember
    }
}
