import Foundation
import FerrolightCore

extension Core {
    /// What the Preview of one app, file or folder shows beside the Results, as
    /// the core decided (ADR 0012).
    public struct Preview: Equatable, Sendable {
        public enum Shows: Equatable, Sendable {
            /// The first lines of the file, as written.
            case text(String)
            /// The picture macOS makes of it, or its icon if it has none.
            case picture
            /// Its icon. macOS must not be asked for a picture, as that could
            /// download the file or reach another computer.
            case icon
        }

        public let shows: Shows
        /// Its size in bytes; nil for a folder and for a package.
        public let size: UInt64?
        /// When it last changed; nil when not known.
        public let modified: Date?
        /// Whether it is no longer there; false when that is not known.
        public let isGone: Bool

        public init(shows: Shows, size: UInt64?, modified: Date?, isGone: Bool = false) {
            self.shows = shows
            self.size = size
            self.modified = modified
            self.isGone = isGone
        }
    }

    /// What the Preview of the app, file or folder at `path` shows. Reads the
    /// disk, so it belongs off the main thread; safe on any.
    public static func preview(of path: String) -> Preview {
        // Only if the core failed.
        let nothing = Preview(shows: .icon, size: nil, modified: nil)
        var path = path
        let preview = path.withUTF8 { ferrolight_read_preview($0.baseAddress, $0.count) }
        guard let preview else { return nothing }
        defer { ferrolight_preview_free(preview) }
        var read = FerrolightPreviewContents()
        guard ferrolight_preview_contents(preview, &read) else { return nothing }
        let shows: Preview.Shows
        switch read.shows {
        case UInt32(FERROLIGHT_PREVIEW_TEXT): shows = .text(string(read.text, read.text_len))
        case UInt32(FERROLIGHT_PREVIEW_PICTURE): shows = .picture
        default: shows = .icon
        }
        return Preview(
            shows: shows, size: read.has_size ? read.size : nil,
            modified: read.has_modified
                ? Date(timeIntervalSince1970: TimeInterval(read.modified)) : nil,
            isGone: read.is_gone)
    }

    /// Whether the Preview is on, as it was last left; off at first.
    public var showsPreview: Bool {
        ferrolight_core_show_preview(handle)
    }

    /// Turns the Preview on or off and saves it. If the settings file cannot be
    /// written, it holds until the app quits. Writes one small file.
    public func setShowsPreview(_ shows: Bool) {
        _ = ferrolight_core_set_show_preview(handle, shows)
    }
}

/// A way of writing a copied colour, in the order the Preview lists them.
public enum ColourNotation: Sendable, Hashable, CaseIterable {
    case hex, rgb, hsl, oklch

    /// Its name, as designers write it.
    var label: String {
        switch self {
        case .hex: return "HEX"
        case .rgb: return "RGB"
        case .hsl: return "HSL"
        case .oklch: return "OKLCH"
        }
    }

    private var code: UInt32 {
        switch self {
        case .hex: return UInt32(FERROLIGHT_NOTATION_HEX)
        case .rgb: return UInt32(FERROLIGHT_NOTATION_RGB)
        case .hsl: return UInt32(FERROLIGHT_NOTATION_HSL)
        case .oklch: return UInt32(FERROLIGHT_NOTATION_OKLCH)
        }
    }

    /// `colour`, given as `0xRRGGBBAA`, as the core writes it this way.
    public func text(of colour: UInt32) -> String {
        String(unsafeUninitializedCapacity: 40) {
            ferrolight_write_colour(colour, code, $0.baseAddress, $0.count)
        }
    }
}
