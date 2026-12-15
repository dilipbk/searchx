import AppKit

/// Heat, Ferrolight's accent (ADR 0010): Ember in light appearance and Molten
/// in dark. It marks only the signature moments, such as the caret and a
/// Scope's chip, and is never used for text.
public enum Heat {
    /// #D9481F.
    static let ember = NSColor(srgbRed: 217 / 255, green: 72 / 255, blue: 31 / 255, alpha: 1)
    /// #F5A524.
    static let molten = NSColor(srgbRed: 245 / 255, green: 165 / 255, blue: 36 / 255, alpha: 1)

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
            return .controlAccentColor
        }
        return match == .darkAqua ? molten : ember
    }
}
