import AppKit

/// Gives the icon shown beside a Result, by the Result's locator.
public struct IconProvider {
    private let image: (String) -> NSImage

    public init(_ image: @escaping (String) -> NSImage) {
        self.image = image
    }

    public func icon(for locator: String) -> NSImage {
        image(locator)
    }

    /// The icon macOS shows for the file at the locator, as in Finder.
    public static var workspace: IconProvider {
        let cache = NSCache<NSString, NSImage>()
        return IconProvider { path in
            if let icon = cache.object(forKey: path as NSString) { return icon }
            let icon = NSWorkspace.shared.icon(forFile: path)
            cache.setObject(icon, forKey: path as NSString)
            return icon
        }
    }

    /// One fixed, plain icon for every Result, so screenshots look the same on
    /// every machine.
    public static var placeholder: IconProvider {
        let icon = placeholderIcon()
        return IconProvider { _ in icon }
    }

    private static func placeholderIcon() -> NSImage {
        NSImage(size: NSSize(width: 64, height: 64), flipped: false) { rect in
            let tile = NSBezierPath(
                roundedRect: rect.insetBy(dx: 6, dy: 6), xRadius: 12, yRadius: 12)
            NSGradient(
                starting: NSColor(srgbRed: 0.45, green: 0.62, blue: 0.95, alpha: 1),
                ending: NSColor(srgbRed: 0.27, green: 0.40, blue: 0.82, alpha: 1)
            )?.draw(in: tile, angle: -90)
            NSColor.white.withAlphaComponent(0.9).setFill()
            NSBezierPath(ovalIn: rect.insetBy(dx: 22, dy: 22)).fill()
            return true
        }
    }
}
