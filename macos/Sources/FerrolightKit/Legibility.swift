import AppKit
import SwiftUI

/// What keeps the Panel's text readable over whatever wallpaper is behind its
/// glass.
///
/// Liquid Glass lets a bright wallpaper through at most of its brightness, and
/// the system's secondary and tertiary greys, drawn straight onto it, nearly
/// disappear over a bright sky. So a veil is laid inside the glass, under the
/// contents: a dark grey in dark appearance and white in light appearance, enough
/// that the Panel's greys keep their contrast over any wallpaper, while the
/// glass still shows what is behind it. The grey is not black, which would
/// make the glass far darker than the system's over a dark wallpaper too,
/// where the text reads without it (ADR 0017). The text is drawn in greys a little
/// stronger than the system's, measured against the veil (LegibilityTests).
public enum Legibility {
    /// Whether Reduce Transparency is on, which makes the glass solid. The
    /// tests set it.
    public static var reducesTransparency: () -> Bool = {
        NSWorkspace.shared.accessibilityDisplayShouldReduceTransparency
    }

    /// The veil laid inside the glass for `appearance`; nil under Reduce
    /// Transparency, where the glass is already solid.
    public static func veilColor(for appearance: NSAppearance) -> NSColor? {
        if reducesTransparency() { return nil }
        let (level, alpha) =
            isDark(appearance)
            ? (Tokens.Opacity.Veil.darkLevel, Tokens.Opacity.Veil.dark)
            : (1, Tokens.Opacity.Veil.light)
        return NSColor(srgbRed: level, green: level, blue: level, alpha: alpha)
    }

    /// Names, titles and what was typed: the system's own label colour; under
    /// Increase Contrast, solid, so it is never drawn lighter than the greys.
    static let primaryText = NSColor(name: "LegiblePrimaryText") { appearance in
        increasesContrast(appearance) ? ink(appearance, strength: 1) : .labelColor
    }

    /// `primaryText` for SwiftUI views.
    static let primary = Color(nsColor: primaryText)

    /// Paths, Key Hints, the shortcut column, the grey symbols and headings.
    static let secondaryText = grey(
        named: "LegibleSecondaryText", alpha: Tokens.Opacity.Text.secondary, contrastAlpha: 1)

    /// `secondaryText` for SwiftUI views.
    static let secondary = Color(nsColor: secondaryText)

    /// What is fainter on purpose, so it does not read as typed: the
    /// placeholder, the Completion, an answer's note. Under Increase Contrast it
    /// takes the secondary strength, over 7:1 there and still under solid (rule C9).
    static let faintText = grey(
        named: "LegibleFaintText", alpha: Tokens.Opacity.Text.faint,
        contrastAlpha: Tokens.Opacity.Text.secondary)

    /// What a part of code is drawn in (rule C10); under Increase Contrast, as
    /// the text around it.
    static func color(ofCode kind: Core.CodePart.Kind) -> NSColor {
        switch kind {
        case .comment: return comment
        case .string: return string
        case .number: return number
        case .keyword: return keyword
        }
    }

    private typealias Code = Tokens.Color.Code
    private static let comment = code("Comment", Code.Comment.light, Code.Comment.dark)
    private static let string = code("String", Code.String.light, Code.String.dark)
    private static let number = code("Number", Code.Number.light, Code.Number.dark)
    private static let keyword = code("Keyword", Code.Keyword.light, Code.Keyword.dark)

    private static func code(_ name: String, _ light: UInt32, _ dark: UInt32) -> NSColor {
        NSColor(name: "LegibleCode\(name)") { appearance in
            increasesContrast(appearance)
                ? ink(appearance, strength: 1) : Heat.srgb(isDark(appearance) ? dark : light)
        }
    }

    /// White in dark appearance and black in light, at `alpha`, or at
    /// `contrastAlpha` under Increase Contrast, as the system's own greys grow
    /// stronger there.
    private static func grey(named name: String, alpha: CGFloat, contrastAlpha: CGFloat) -> NSColor {
        NSColor(name: NSColor.Name(name)) { appearance in
            ink(appearance, strength: increasesContrast(appearance) ? contrastAlpha : alpha)
        }
    }

    private static func ink(_ appearance: NSAppearance, strength: CGFloat) -> NSColor {
        let level: CGFloat = isDark(appearance) ? 1 : 0
        return NSColor(srgbRed: level, green: level, blue: level, alpha: strength)
    }

    private static func isDark(_ appearance: NSAppearance) -> Bool {
        appearance.bestMatch(from: [
            .aqua, .darkAqua, .accessibilityHighContrastAqua, .accessibilityHighContrastDarkAqua,
        ]).map { $0 == .darkAqua || $0 == .accessibilityHighContrastDarkAqua } ?? false
    }

    /// Whether Increase Contrast is on for what is drawn in `appearance`.
    static func increasesContrast(_ appearance: NSAppearance) -> Bool {
        if Heat.increasesContrast() { return true }
        let match = appearance.bestMatch(from: [
            .aqua, .darkAqua, .accessibilityHighContrastAqua, .accessibilityHighContrastDarkAqua,
        ])
        return match == .accessibilityHighContrastAqua || match == .accessibilityHighContrastDarkAqua
    }
}

/// The veil inside the Panel's glass, under its contents: it fills itself with
/// the veil for the appearance it is drawn in, and none under Reduce
/// Transparency, following either as it changes.
final class LegibilityVeil: NSView {
    /// The view the veil lies under.
    let content: NSView

    init(holding content: NSView) {
        self.content = content
        super.init(frame: content.frame)
        wantsLayer = true
        content.frame = bounds
        content.autoresizingMask = [.width, .height]
        addSubview(content)
        NSWorkspace.shared.notificationCenter.addObserver(
            self, selector: #selector(displayOptionsChanged),
            name: NSWorkspace.accessibilityDisplayOptionsDidChangeNotification, object: nil)
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) {
        fatalError("LegibilityVeil is not loaded from a nib")
    }

    override var wantsUpdateLayer: Bool { true }

    override func updateLayer() {
        layer?.backgroundColor = Legibility.veilColor(for: effectiveAppearance)?.cgColor
    }

    override func viewDidChangeEffectiveAppearance() {
        super.viewDidChangeEffectiveAppearance()
        needsDisplay = true
    }

    @objc private func displayOptionsChanged() {
        needsDisplay = true
    }
}
