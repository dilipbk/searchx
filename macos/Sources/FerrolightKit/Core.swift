import FerrolightCore
import Foundation

/// The category an Item belongs to.
public enum Kind: Sendable, Hashable {
    case app
    /// A file, or a package that macOS shows as one, such as an app found in the
    /// indexed folder. Its locator is its full path.
    case file
    /// A folder. Its locator is its full path.
    case folder

    /// How the Kind is worded on a Result's row.
    public var label: String {
        switch self {
        case .app: return "App"
        case .file: return "File"
        case .folder: return "Folder"
        }
    }

    var code: UInt32 {
        switch self {
        case .app: return UInt32(FERROLIGHT_KIND_APP)
        case .file: return UInt32(FERROLIGHT_KIND_FILE)
        case .folder: return UInt32(FERROLIGHT_KIND_FOLDER)
        }
    }

    init?(code: UInt32) {
        switch code {
        case UInt32(FERROLIGHT_KIND_APP): self = .app
        case UInt32(FERROLIGHT_KIND_FILE): self = .file
        case UInt32(FERROLIGHT_KIND_FOLDER): self = .folder
        default: return nil
        }
    }
}

/// What the file index is doing.
public enum IndexState: Sendable, Hashable {
    /// No folder is being indexed.
    case idle
    /// The folder is being read, to build the index or to catch up with the disk.
    /// A first reading adds each folder's files and folders as soon as that
    /// folder is listed, so they are found and counted while it goes on.
    case scanning
    /// The index is in line with the disk and follows changes as they happen.
    case watching
    /// Changes cannot be followed as they happen, so the folder is read again
    /// every few minutes.
    case notWatching

    init?(code: UInt32) {
        switch code {
        case UInt32(FERROLIGHT_INDEX_STATE_IDLE): self = .idle
        case UInt32(FERROLIGHT_INDEX_STATE_SCANNING): self = .scanning
        case UInt32(FERROLIGHT_INDEX_STATE_WATCHING): self = .watching
        case UInt32(FERROLIGHT_INDEX_STATE_NOT_WATCHING): self = .notWatching
        default: return nil
        }
    }
}

/// What the file index holds and what it is doing.
public struct IndexStatus: Sendable, Hashable {
    /// File Items in the index, packages and links included.
    public let files: Int
    /// Folder Items in the index.
    public let folders: Int
    /// Folders whose contents could not be read, as last counted.
    public let unreadableFolders: Int
    /// Names left out because they are not valid Unicode, as last counted.
    public let nonUnicodeNames: Int
    public let state: IndexState
    /// Whether the index started from a saved index rather than from nothing.
    public let loadedSavedIndex: Bool

    /// The status of a core that indexes nothing.
    static let empty = IndexStatus(
        files: 0, folders: 0, unreadableFolders: 0, nonUnicodeNames: 0, state: .idle,
        loadedSavedIndex: false)
}

/// Whether indexing a folder started.
public enum IndexingStart: Sendable, Hashable {
    case started
    /// The path does not lead to a folder that can be reached.
    case notAFolder
    /// Indexing could not start for another reason.
    case couldNotStart
}

/// How well an Item's name matches a Query, best first.
public enum Tier: Sendable, Hashable {
    case exactName
    case namePrefix
    case wordPrefix
    case initials
    case substring
    case loose

    init?(code: UInt32) {
        switch code {
        case UInt32(FERROLIGHT_TIER_EXACT_NAME): self = .exactName
        case UInt32(FERROLIGHT_TIER_NAME_PREFIX): self = .namePrefix
        case UInt32(FERROLIGHT_TIER_WORD_PREFIX): self = .wordPrefix
        case UInt32(FERROLIGHT_TIER_INITIALS): self = .initials
        case UInt32(FERROLIGHT_TIER_SUBSTRING): self = .substring
        case UInt32(FERROLIGHT_TIER_LOOSE): self = .loose
        default: return nil
        }
    }
}

/// An Item handed to the core: the name a Query is matched against, and the
/// locator the interface opens it by (for an app, its bundle path).
public struct Item: Sendable, Hashable {
    public let name: String
    public let locator: String

    public init(name: String, locator: String) {
        self.name = name
        self.locator = locator
    }
}

/// One Result the core returned for a Query.
public struct SearchResult: Sendable, Hashable {
    public let name: String
    public let locator: String
    public let kind: Kind
    public let tier: Tier

    public init(name: String, locator: String, kind: Kind, tier: Tier) {
        self.name = name
        self.locator = locator
        self.kind = kind
        self.tier = tier
    }
}

/// The Rust core, reached through its C-compatible boundary (ADR 0004).
///
/// The core keeps itself consistent, so any of these calls may run at the same
/// time on any threads. Only freeing it needs it alone, and that happens once no
/// one holds the Core any more. Indexing a folder and saving the index can wait
/// for a long time (see each), so they belong off the main thread.
public final class Core: @unchecked Sendable {
    /// The boundary version this interface was written against.
    public static let expectedABIVersion: UInt32 = 3

    /// The boundary version the linked core reports.
    public static var abiVersion: UInt32 {
        ferrolight_abi_version()
    }

    private let handle: OpaquePointer

    /// A core holding no Items; nil only if the core could not be created.
    public init?() {
        guard let handle = ferrolight_core_new() else { return nil }
        self.handle = handle
    }

    /// Stops any indexing, saving the index if it changed, and frees the core.
    deinit {
        ferrolight_core_free(handle)
    }

    /// Replaces every Item of `kind` with `items`. False if the core refused.
    @discardableResult
    public func replaceItems(kind: Kind, items: [Item]) -> Bool {
        // Every name and locator, one after another, so all of them stay alive
        // through the single call.
        var bytes: [UInt8] = []
        var spans: [(name: Range<Int>, locator: Range<Int>)] = []
        spans.reserveCapacity(items.count)
        for item in items {
            let nameStart = bytes.count
            bytes.append(contentsOf: item.name.utf8)
            let locatorStart = bytes.count
            bytes.append(contentsOf: item.locator.utf8)
            spans.append((nameStart..<locatorStart, locatorStart..<bytes.count))
        }
        return bytes.withUnsafeBufferPointer { buffer in
            let base = buffer.baseAddress
            let cItems = spans.map { span in
                FerrolightItem(
                    name: base.map { $0 + span.name.lowerBound },
                    name_len: span.name.count,
                    locator: base.map { $0 + span.locator.lowerBound },
                    locator_len: span.locator.count)
            }
            return cItems.withUnsafeBufferPointer { list in
                ferrolight_core_replace_items(handle, kind.code, list.baseAddress, list.count)
            }
        }
    }

    /// The best `limit` Results for `query`, in the order the core ranked them.
    public func search(_ query: String, limit: Int) -> [SearchResult] {
        var query = query
        let found = query.withUTF8 { text in
            ferrolight_core_search(handle, text.baseAddress, text.count, max(limit, 0))
        }
        guard let found else { return [] }
        defer { ferrolight_results_free(found) }

        let count = ferrolight_results_count(found)
        var results: [SearchResult] = []
        results.reserveCapacity(count)
        var result = FerrolightResult()
        for index in 0..<count {
            guard ferrolight_results_get(found, index, &result),
                let kind = Kind(code: result.kind), let tier = Tier(code: result.tier)
            else { continue }
            results.append(
                SearchResult(
                    name: Self.string(result.name, result.name_len),
                    locator: Self.string(result.locator, result.locator_len),
                    kind: kind,
                    tier: tier))
        }
        return results
    }

    /// Starts indexing the folder at `root`: from then on its files and folders
    /// are found by name, and the index follows changes on disk until the core is
    /// released or another folder is indexed. The index is saved in
    /// `dataDirectory`, if given, and a saved index found there is loaded before
    /// this returns, so it can wait; call it off the main thread.
    public func indexFolder(_ root: String, dataDirectory: String?) -> IndexingStart {
        var root = root
        var dataDirectory = dataDirectory ?? ""
        let code = root.withUTF8 { rootBytes in
            dataDirectory.withUTF8 { dataBytes in
                ferrolight_core_index_folder(
                    handle, rootBytes.baseAddress, rootBytes.count, dataBytes.baseAddress,
                    dataBytes.count)
            }
        }
        switch code {
        case UInt32(FERROLIGHT_INDEX_FOLDER_STARTED): return .started
        case UInt32(FERROLIGHT_INDEX_FOLDER_NOT_A_FOLDER): return .notAFolder
        default: return .couldNotStart
        }
    }

    /// What the file index holds and what it is doing. Quick enough to call often.
    public func indexStatus() -> IndexStatus {
        var status = FerrolightIndexStatus()
        guard ferrolight_core_index_status(handle, &status),
            let state = IndexState(code: status.state)
        else { return .empty }
        return IndexStatus(
            files: Int(clamping: status.files),
            folders: Int(clamping: status.folders),
            unreadableFolders: Int(clamping: status.unreadable_folders),
            nonUnicodeNames: Int(clamping: status.non_unicode_names),
            state: state,
            loadedSavedIndex: status.loaded_saved_index)
    }

    /// Saves the file index to the data directory now. False if no folder is
    /// indexed, it has no data directory, or the file could not be written.
    /// Waits while the whole folder is being read, which the first time can take
    /// minutes; call it off the main thread.
    @discardableResult
    public func saveIndex() -> Bool {
        ferrolight_core_save_index(handle)
    }

    private static func string(_ pointer: UnsafePointer<UInt8>?, _ length: Int) -> String {
        String(decoding: UnsafeBufferPointer(start: pointer, count: length), as: UTF8.self)
    }
}
