import FerrolightCore
import Foundation

/// The category an Item belongs to, or `answer` for a Result that carries an
/// answer instead of pointing at an Item.
public enum Kind: Sendable, Hashable {
    case app
    /// A file, or a package that macOS shows as one, such as an app found in the
    /// indexed folder. Its locator is its full path.
    case file
    /// A folder. Its locator is its full path.
    case folder
    /// An Instant Answer, or a recalled calculation. Its name is the text shown,
    /// its `copied` text is what Return copies, and its locator is the Query it
    /// answers.
    case answer

    /// How the Kind is worded on a Result's row.
    public var label: String {
        switch self {
        case .app: return "App"
        case .file: return "File"
        case .folder: return "Folder"
        case .answer: return "Answer"
        }
    }

    var code: UInt32 {
        switch self {
        case .app: return UInt32(FERROLIGHT_KIND_APP)
        case .file: return UInt32(FERROLIGHT_KIND_FILE)
        case .folder: return UInt32(FERROLIGHT_KIND_FOLDER)
        case .answer: return UInt32(FERROLIGHT_KIND_ANSWER)
        }
    }

    init?(code: UInt32) {
        switch code {
        case UInt32(FERROLIGHT_KIND_APP): self = .app
        case UInt32(FERROLIGHT_KIND_FILE): self = .file
        case UInt32(FERROLIGHT_KIND_FOLDER): self = .folder
        case UInt32(FERROLIGHT_KIND_ANSWER): self = .answer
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
    /// An Item's name, or the text an answer shows.
    public let name: String
    /// Where an Item is found; for an answer, the Query it answers.
    public let locator: String
    public let kind: Kind
    /// How well an Item's name matched; nil for an answer, which matches no name.
    public let tier: Tier?
    /// An answer's text to copy when it is chosen; empty for an Item.
    public let copied: String
    /// A short note shown under an answer, such as the date of the exchange
    /// rates or a time zone; nil for an Item and for an answer without one.
    public let note: String?
    /// Text shown before the name in a quieter style: for a recalled calculation,
    /// its Query and an equals sign ("120 + 15% ="), the name being its answer;
    /// nil for everything else.
    public let lead: String?

    /// Whether Return or a click does anything with this Result. An answer with
    /// nothing to copy is a notice, such as "No calculations yet", which `=`
    /// shows while the Calculation History is empty: it cannot be chosen.
    public var isChoosable: Bool {
        kind != .answer || !copied.isEmpty
    }

    public init(
        name: String, locator: String, kind: Kind, tier: Tier?, copied: String = "",
        note: String? = nil, lead: String? = nil
    ) {
        self.name = name
        self.locator = locator
        self.kind = kind
        self.tier = tier
        self.copied = copied
        self.note = note
        self.lead = lead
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
    public static let expectedABIVersion: UInt32 = 5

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
                let kind = Kind(code: result.kind)
            else { continue }
            // An answer has no Tier; an Item always has one.
            let tier = Tier(code: result.tier)
            guard kind == .answer || tier != nil else { continue }
            let note = Self.string(result.note, result.note_len)
            let lead = Self.string(result.lead, result.lead_len)
            results.append(
                SearchResult(
                    name: Self.string(result.name, result.name_len),
                    locator: Self.string(result.locator, result.locator_len),
                    kind: kind,
                    tier: tier,
                    copied: Self.string(result.copied, result.copied_len),
                    note: note.isEmpty ? nil : note,
                    lead: lead.isEmpty ? nil : lead))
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

    /// Keeps the exchange rates and the calculation history in the folder at
    /// `path`, created when first written, and loads what is saved there. False
    /// if the core refused the path. Reads two small files.
    @discardableResult
    public func setDataDirectory(_ path: String) -> Bool {
        var path = path
        return path.withUTF8 { bytes in
            ferrolight_core_set_data_directory(handle, bytes.baseAddress, bytes.count)
        }
    }

    /// Tells the core the region this Mac is set to, an ISO 3166 code such as
    /// "NP" (`Locale.current.region?.identifier`), so that a currency name
    /// several currencies share, such as "rupees" or "$", means the one used
    /// there. Empty clears it. False if the core refused the code because it
    /// is not two letters, such as "419", a region made of several countries.
    @discardableResult
    public func setRegion(_ code: String) -> Bool {
        var code = code
        return code.withUTF8 { bytes in
            ferrolight_core_set_region(handle, bytes.baseAddress, bytes.count)
        }
    }

    /// The one URL Ferrolight downloads from: the exchange rates. Nil only if
    /// the core's text is not a URL.
    public static var exchangeRatesURL: URL? {
        var length = 0
        let text = string(ferrolight_exchange_rates_url(&length), length)
        return URL(string: text)
    }

    /// Whether the exchange rates should be downloaded now: none are saved, or
    /// they were downloaded more than a day ago. Never without a data directory.
    public func exchangeRatesAreDue() -> Bool {
        ferrolight_core_exchange_rates_due(handle)
    }

    /// Hands the core the body of a response from `exchangeRatesURL`. True once
    /// the rates are saved and used; false, keeping the rates before, if they are
    /// not exchange rates or could not be saved. Writes a file; call it off the
    /// main thread.
    @discardableResult
    public func acceptExchangeRates(_ response: Data) -> Bool {
        response.withUnsafeBytes { buffer in
            ferrolight_core_accept_exchange_rates(
                handle, buffer.bindMemory(to: UInt8.self).baseAddress, buffer.count)
        }
    }

    /// Records that `answer` was copied for the calculation `query`, so the
    /// Query `=` recalls it. False if it was not recorded.
    @discardableResult
    public func recordCalculation(query: String, answer: String) -> Bool {
        var query = query
        var answer = answer
        return query.withUTF8 { queryBytes in
            answer.withUTF8 { answerBytes in
                ferrolight_core_record_calculation(
                    handle, queryBytes.baseAddress, queryBytes.count, answerBytes.baseAddress,
                    answerBytes.count)
            }
        }
    }

    /// Forgets every recorded calculation. False if the history could not be written.
    @discardableResult
    public func clearCalculations() -> Bool {
        ferrolight_core_clear_calculations(handle)
    }

    private static func string(_ pointer: UnsafePointer<UInt8>?, _ length: Int) -> String {
        String(decoding: UnsafeBufferPointer(start: pointer, count: length), as: UTF8.self)
    }
}
