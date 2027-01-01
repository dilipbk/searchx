import AppKit
import ImageIO
import UniformTypeIdentifiers
import QuartzCore

/// Gives the icon shown beside a Result, by the Result's Kind and locator, and
/// the picture shown beside a clipboard entry.
///
/// The search window asks for an icon only as it draws a row, so only the rows
/// on screen fetch theirs.
public struct IconProvider {
    private let image: (Kind, String) -> NSImage
    private let clipboardImage: (ClipboardDetails) -> NSImage?

    /// Icons from `image`, and clipboard pictures from `clipboard`.
    public init(
        _ image: @escaping (_ kind: Kind, _ locator: String) -> NSImage,
        clipboard: @escaping (ClipboardDetails) -> NSImage? = { _ in nil }
    ) {
        self.image = image
        clipboardImage = clipboard
    }

    public func icon(for result: SearchResult) -> NSImage {
        image(result.kind, result.locator)
    }

    /// The icon of the Result of `kind` at `locator`.
    func icon(kind: Kind, locator: String) -> NSImage {
        image(kind, locator)
    }

    /// The picture beside a clipboard entry the core says has one: a small
    /// thumbnail of an image or an image file, or an app's icon; nil for any
    /// other, whose row draws a symbol instead, and until a file's is made.
    public func clipboardIcon(for entry: ClipboardDetails) -> NSImage? {
        clipboardImage(entry)
    }

    /// The same icons and pictures, each call timed and its seconds handed to
    /// `record`. Used by `--measure` to tell the icons' share of a keystroke.
    public func timed(_ record: @escaping (CFTimeInterval) -> Void) -> IconProvider {
        let image = self.image
        let clipboardImage = self.clipboardImage
        return IconProvider(
            { kind, locator in
                let started = CACurrentMediaTime()
                defer { record(CACurrentMediaTime() - started) }
                return image(kind, locator)
            },
            clipboard: { entry in
                let started = CACurrentMediaTime()
                defer { record(CACurrentMediaTime() - started) }
                return clipboardImage(entry)
            })
    }

    /// The most icons the workspace provider keeps: a few screens of rows.
    static let cachedIcons = 256

    /// The icon macOS shows for the app, file or folder at the locator, as in
    /// Finder. Icons are kept by path, at most `cachedIcons` of them.
    public static var workspace: IconProvider {
        workspace(clipboardEntries: nil)
    }

    /// The icon macOS shows for the app, file or folder at the locator, as in
    /// Finder, and for a clipboard entry, a thumbnail of its image or the
    /// icon of its app, made from the entry `core` gives back.
    public static func workspace(clipboardEntries core: Core?) -> IconProvider {
        workspace(
            clipboardEntries: core,
            byPath: { NSWorkspace.shared.icon(forFile: $0) },
            byExtension: { UTType(filenameExtension: $0).map { NSWorkspace.shared.icon(for: $0) } },
            takesTypeIcon: takesTypeIcon)
    }

    /// The workspace icons, with how each is looked up given: `byPath` for the
    /// icon Finder shows at a path, `byExtension` for a type's icon (nil if
    /// there is none), and `takesTypeIcon` for whether a file shows just its
    /// type's icon.
    ///
    /// A plain file shows the icon of its type, so every file of one type
    /// shares one lookup, which costs as much as looking up each of them would.
    /// Apps, folders, files without an extension, and files with an icon of
    /// their own are looked up by path. Either way, the icon is kept by path.
    static func workspace(
        clipboardEntries core: Core?, byPath: @escaping (String) -> NSImage,
        byExtension: @escaping (String) -> NSImage?, takesTypeIcon: @escaping (String) -> Bool
    ) -> IconProvider {
        let cache = NSCache<NSString, NSImage>()
        cache.countLimit = cachedIcons
        let typeIcons = NSCache<NSString, NSImage>()
        let icon = { (path: String) -> NSImage in
            if let icon = cache.object(forKey: path as NSString) { return icon }
            let icon = byPath(path)
            cache.setObject(icon, forKey: path as NSString)
            return icon
        }
        let fileIcon = { (path: String) -> NSImage in
            if let icon = cache.object(forKey: path as NSString) { return icon }
            let type = (path as NSString).pathExtension.lowercased()
            guard !type.isEmpty, takesTypeIcon(path) else { return icon(path) }
            if let shared = typeIcons.object(forKey: type as NSString) {
                cache.setObject(shared, forKey: path as NSString)
                return shared
            }
            guard let shared = byExtension(type) else { return icon(path) }
            typeIcons.setObject(shared, forKey: type as NSString)
            cache.setObject(shared, forKey: path as NSString)
            return shared
        }
        let pictures = ClipboardPictures(core: core, appIcon: icon)
        let suggestion = suggestionSymbol
        let settingsApp = systemSettingsApp
        return IconProvider(
            { kind, path in
                switch kind {
                // A settings page's locator is a URL; it takes the app's icon.
                case .settingsPage: return icon(settingsApp)
                case .suggestion: return suggestion
                // A Command's locator names it; it takes its symbol.
                case .command: return IconProvider.commandSymbol(path)
                // A web search's or a Quicklink's locator is an address; it takes a globe.
                case .webSearch, .quicklink: return IconProvider.webSearchSymbol
                // The rows draw a Scope's and a Snippet's symbol themselves and ask for none.
                case .scope, .snippet: return NSImage()
                case .file: return fileIcon(path)
                case .app, .folder, .answer, .clipboard, .window: return icon(path)
                }
            }, clipboard: pictures.picture(for:))
    }

    /// The Finder flags that give a file an icon other than its type's: a
    /// custom icon, and being a Finder alias, which shows its original's icon.
    static let ownIconFlags: UInt16 = 0x0400 | 0x8000

    /// Whether the file at `path` shows just its type's icon: a plain file (not
    /// a link, folder or package) whose Finder info gives it no icon of its
    /// own. One `lstat` and one read of 32 bytes of Finder info.
    static func takesTypeIcon(_ path: String) -> Bool {
        var status = stat()
        guard lstat(path, &status) == 0, status.st_mode & S_IFMT == S_IFREG else { return false }
        var info = [UInt8](repeating: 0, count: 32)
        let read = getxattr(path, "com.apple.FinderInfo", &info, info.count, 0, XATTR_NOFOLLOW)
        // No Finder info at all is the usual case: nothing marks the file.
        guard read >= 10 else { return true }
        let flags = UInt16(info[8]) << 8 | UInt16(info[9])
        return flags & ownIconFlags == 0
    }

    /// Where System Settings is, whose icon every settings page takes.
    static let systemSettingsApp = "/System/Applications/System Settings.app"

    /// The symbol for a Suggestion: a past Query or a Scope to type. The search
    /// window draws its own, coloured for the row, and asks for none.
    static var suggestionSymbol: NSImage {
        NSImage(
            systemSymbolName: "arrow.uturn.backward.circle", accessibilityDescription: "Suggestion")
            ?? NSImage()
    }

    /// The name of the symbol beside the offer to search the web, and a Quicklink.
    static let webSearchSymbolName = "globe"

    /// The symbol beside the offer to search the web.
    static var webSearchSymbol: NSImage {
        NSImage(systemSymbolName: webSearchSymbolName, accessibilityDescription: "Web search")
            ?? NSImage()
    }

    /// The symbol beside the Command whose locator is `locator`.
    static func commandSymbol(_ locator: String) -> NSImage {
        let command = SystemCommand(rawValue: locator)
        return NSImage(
            systemSymbolName: command?.symbol ?? "gearshape",
            accessibilityDescription: command?.name ?? "Command")
            ?? NSImage()
    }

    /// One fixed, plain icon for each Kind, so screenshots look the same on every
    /// machine. An answer's row draws its own symbol and asks for no icon.
    public static var placeholder: IconProvider {
        placeholder(clipboardEntries: nil)
    }

    /// One fixed, plain icon for each Kind and for a copied app, so screenshots
    /// look the same on every machine, and a real thumbnail of a copied image,
    /// made from the entry `core` gives back.
    public static func placeholder(clipboardEntries core: Core?) -> IconProvider {
        let app = placeholderAppIcon()
        let file = placeholderFileIcon()
        let folder = placeholderFolderIcon()
        let answer =
            NSImage(systemSymbolName: "equal.circle.fill", accessibilityDescription: "Answer")
            ?? app
        let pictures = ClipboardPictures(
            core: core, appIcon: { _ in app }, filePicture: { _ in nil })
        let suggestion = suggestionSymbol
        return IconProvider(
            { kind, locator in
                switch kind {
                case .app, .settingsPage, .window: return app
                case .file: return file
                case .folder: return folder
                case .answer, .clipboard: return answer
                case .suggestion: return suggestion
                // The same symbols on every machine already.
                case .command: return IconProvider.commandSymbol(locator)
                case .webSearch, .quicklink: return IconProvider.webSearchSymbol
                case .scope, .snippet: return NSImage()
                }
            },
            clipboard: pictures.picture(for:))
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

/// Pictures of clipboard entries, made from what the core gives back of each
/// and kept by the entry's id: a thumbnail of an image, scaled down from its
/// bytes without decoding it at full size; the picture of an image file, read
/// off the main thread; or the icon of an app.
final class ClipboardPictures {
    /// The longest side of a thumbnail, in pixels: a row's icon at 2x.
    static let thumbnailPixels = 64
    /// The most pictures kept: a few screens of rows.
    static let cachedPictures = 128

    private let core: Core?
    /// Posted, on the main thread, when the picture of an image file is ready.
    static let made = Notification.Name("io.github.dilipbk.ferrolight.clipboard-picture-made")

    /// Makes a small picture of the image file at a path; nil if there is none.
    typealias FilePicture = (String) async -> NSImage?

    private let appIcon: (String) -> NSImage
    private let filePicture: FilePicture
    /// The entries whose file's picture was asked for and is not kept: being
    /// made, or not to be had.
    private var asked: Set<Int64> = []
    private let cache = NSCache<NSNumber, NSImage>()

    init(
        core: Core?, appIcon: @escaping (String) -> NSImage,
        filePicture: @escaping FilePicture = ClipboardPictures.picture(ofFile:)
    ) {
        self.core = core
        self.appIcon = appIcon
        self.filePicture = filePicture
        cache.countLimit = Self.cachedPictures
    }

    /// The picture of `entry`; nil when it has none, when the entry is gone,
    /// and for an image file until its picture is made, which `made` tells.
    /// Called on the main thread.
    func picture(for entry: ClipboardDetails) -> NSImage? {
        guard entry.hasPicture, let core else { return nil }
        let key = NSNumber(value: entry.entryID)
        if let kept = cache.object(forKey: key) { return kept }
        guard !asked.contains(entry.entryID) else { return nil }
        guard let whole = core.clipboardEntry(entry.entryID) else { return nil }
        let picture: NSImage?
        switch whole.content {
        case .image(let data, _, _, _):
            picture = Self.thumbnail(of: data, maxPixels: Self.thumbnailPixels)
        case .files(let paths):
            guard let path = paths.first else { return nil }
            if entry.type == .image {
                make(path, for: entry.entryID)
                return nil
            }
            picture = appIcon(path)
        case .text, .richText:
            picture = nil
        }
        if let picture { cache.setObject(picture, forKey: key) }
        return picture
    }

    private func make(_ path: String, for id: Int64) {
        asked.insert(id)
        Task { @MainActor [weak self, filePicture] in
            guard let picture = await filePicture(path), let self else { return }
            self.cache.setObject(picture, forKey: NSNumber(value: id))
            self.asked.remove(id)
            NotificationCenter.default.post(name: Self.made, object: nil)
        }
    }

    /// One file at a time: a disk that never answers holds one thread.
    private static let queue = DispatchQueue(
        label: "io.github.dilipbk.ferrolight.clipboard-pictures", qos: .userInitiated)

    /// Quick Look's picture of the image file at `path`, if the core says one
    /// may be asked for: never of a file that is not downloaded, or that is gone.
    static func picture(ofFile path: String) async -> NSImage? {
        let mayAsk = await withCheckedContinuation { (done: CheckedContinuation<Bool, Never>) in
            queue.async { done.resume(returning: Core.preview(of: path).shows == .picture) }
        }
        guard mayAsk else { return nil }
        let side = CGFloat(thumbnailPixels) / 2
        return await PreviewLoader.quickLookPicture(path, CGSize(width: side, height: side), 2)
    }

    /// `data`, an encoded image, scaled down to at most `maxPixels` on its
    /// longest side, for a screen of `scale`; nil if it is not an image ImageIO
    /// reads.
    static func thumbnail(of data: Data, maxPixels: Int, scale: CGFloat = 2) -> NSImage? {
        guard let source = CGImageSourceCreateWithData(data as CFData, nil) else { return nil }
        let options: [CFString: Any] = [
            kCGImageSourceCreateThumbnailFromImageAlways: true,
            kCGImageSourceCreateThumbnailWithTransform: true,
            kCGImageSourceThumbnailMaxPixelSize: maxPixels,
        ]
        guard let image = CGImageSourceCreateThumbnailAtIndex(source, 0, options as CFDictionary)
        else { return nil }
        return NSImage(
            cgImage: image,
            size: NSSize(width: CGFloat(image.width) / scale, height: CGFloat(image.height) / scale))
    }
}
