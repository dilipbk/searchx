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

    /// A part of a text drawn in one of the colours of code (ADR 0018).
    public struct CodePart: Equatable, Sendable {
        public enum Kind: Sendable, CaseIterable {
            case comment, string, number, keyword
        }

        public let kind: Kind
        /// Where it is in the text, in UTF-16 units.
        public let range: NSRange

        public init(kind: Kind, range: NSRange) {
            self.kind = kind
            self.range = range
        }
    }

    /// The parts of `text` drawn in the colours of code, in order. `path` is the
    /// file's it was read from, which has none unless it is code; nil for code
    /// that was copied. Belongs off the main thread, as a long text can take
    /// milliseconds; safe on any.
    public static func codeParts(of text: String, path: String?) -> [CodePart] {
        var text = text
        var name = path ?? ""
        let code = text.withUTF8 { text in
            name.withUTF8 { name in
                ferrolight_read_code(
                    text.baseAddress, text.count, path == nil ? nil : name.baseAddress, name.count)
            }
        }
        defer { ferrolight_code_free(code) }
        var count = 0
        let parts = ferrolight_code_parts(code, &count)
        return UnsafeBufferPointer(start: parts, count: count).map { part in
            let kind: CodePart.Kind
            switch part.kind {
            case UInt32(FERROLIGHT_CODE_COMMENT): kind = .comment
            case UInt32(FERROLIGHT_CODE_STRING): kind = .string
            case UInt32(FERROLIGHT_CODE_NUMBER): kind = .number
            default: kind = .keyword
            }
            return CodePart(
                kind: kind, range: NSRange(location: Int(part.start), length: Int(part.length)))
        }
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
