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

        public init(shows: Shows, size: UInt64?, modified: Date?) {
            self.shows = shows
            self.size = size
            self.modified = modified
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
                ? Date(timeIntervalSince1970: TimeInterval(read.modified)) : nil)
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
