import AppKit

/// Gives the icon shown beside a Result, by the Result's Kind and locator.
///
/// The search window asks for an icon only as it draws a row, so only the rows
/// on screen fetch theirs.
public struct IconProvider {
    private let image: (Kind, String) -> NSImage

    public init(_ image: @escaping (_ kind: Kind, _ locator: String) -> NSImage) {
        self.image = image
    }

    public func icon(for result: SearchResult) -> NSImage {
        image(result.kind, result.locator)
    }

    /// The most icons the workspace provider keeps: a few screens of rows.
    static let cachedIcons = 256

    /// The icon macOS shows for the app, file or folder at the locator, as in
    /// Finder. Icons are kept by path, at most `cachedIcons` of them.
    public static var workspace: IconProvider {
        let cache = NSCache<NSString, NSImage>()
        cache.countLimit = cachedIcons
        return IconProvider { _, path in
            if let icon = cache.object(forKey: path as NSString) { return icon }
            let icon = NSWorkspace.shared.icon(forFile: path)
            cache.setObject(icon, forKey: path as NSString)
            return icon
        }
    }

    /// One fixed, plain icon for each Kind, so screenshots look the same on every
    /// machine. An answer's row draws its own symbol and asks for no icon.
    public static var placeholder: IconProvider {
        let app = placeholderAppIcon()
        let file = placeholderFileIcon()
        let folder = placeholderFolderIcon()
        let answer =
            NSImage(systemSymbolName: "equal.circle.fill", accessibilityDescription: "Answer")
            ?? app
        return IconProvider { kind, _ in
            switch kind {
            case .app: return app
            case .file: return file
            case .folder: return folder
            case .answer: return answer
            }
        }
    }

    private static let side: CGFloat = 64

    /// A blue rounded tile with a white dot.
    private static func placeholderAppIcon() -> NSImage {
        NSImage(size: NSSize(width: side, height: side), flipped: false) { rect in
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

    /// A white page with its top corner folded and a few grey lines of text.
    private static func placeholderFileIcon() -> NSImage {
        NSImage(size: NSSize(width: side, height: side), flipped: false) { _ in
            let left: CGFloat = 13
            let right: CGFloat = 51
            let bottom: CGFloat = 5
            let top: CGFloat = 59
            let fold: CGFloat = 13
            let outline = NSColor(srgbRed: 0.60, green: 0.62, blue: 0.67, alpha: 1)

            let page = NSBezierPath()
            page.move(to: NSPoint(x: left, y: bottom))
            page.line(to: NSPoint(x: right, y: bottom))
            page.line(to: NSPoint(x: right, y: top - fold))
            page.line(to: NSPoint(x: right - fold, y: top))
            page.line(to: NSPoint(x: left, y: top))
            page.close()
            page.lineWidth = 2
            page.lineJoinStyle = .round
            NSColor(srgbRed: 0.98, green: 0.98, blue: 0.99, alpha: 1).setFill()
            page.fill()
            outline.setStroke()
            page.stroke()

            let corner = NSBezierPath()
            corner.move(to: NSPoint(x: right - fold, y: top))
            corner.line(to: NSPoint(x: right - fold, y: top - fold))
            corner.line(to: NSPoint(x: right, y: top - fold))
            corner.lineWidth = 2
            corner.lineJoinStyle = .round
            corner.stroke()

            NSColor(srgbRed: 0.74, green: 0.76, blue: 0.80, alpha: 1).setFill()
            for y: CGFloat in [16, 24, 32] {
                NSBezierPath(
                    roundedRect: NSRect(x: left + 7, y: y, width: right - left - 14, height: 3),
                    xRadius: 1.5, yRadius: 1.5
                ).fill()
            }
            return true
        }
    }

    /// A blue folder with a tab.
    private static func placeholderFolderIcon() -> NSImage {
        NSImage(size: NSSize(width: side, height: side), flipped: false) { _ in
            let tab = NSBezierPath(
                roundedRect: NSRect(x: 6, y: 36, width: 24, height: 14), xRadius: 4, yRadius: 4)
            NSColor(srgbRed: 0.33, green: 0.58, blue: 0.88, alpha: 1).setFill()
            tab.fill()
            let body = NSBezierPath(
                roundedRect: NSRect(x: 6, y: 10, width: 52, height: 34), xRadius: 5, yRadius: 5)
            NSGradient(
                starting: NSColor(srgbRed: 0.53, green: 0.77, blue: 0.99, alpha: 1),
                ending: NSColor(srgbRed: 0.37, green: 0.63, blue: 0.93, alpha: 1)
            )?.draw(in: body, angle: -90)
            return true
        }
    }
}
