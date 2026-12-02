import FerrolightCore
import Foundation

/// The category an Item belongs to.
public enum Kind: Sendable, Hashable {
    case app

    /// How the Kind is worded on a Result's row.
    public var label: String {
        switch self {
        case .app: return "App"
        }
    }

    var code: UInt32 {
        switch self {
        case .app: return UInt32(FERROLIGHT_KIND_APP)
        }
    }

    init?(code: UInt32) {
        switch code {
        case UInt32(FERROLIGHT_KIND_APP): self = .app
        default: return nil
        }
    }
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
/// Any number of searches may run at once; replacing Items waits for them and
/// holds the core alone, as the boundary requires.
public final class Core: @unchecked Sendable {
    /// The boundary version this interface was written against.
    public static let expectedABIVersion: UInt32 = 2

    /// The boundary version the linked core reports.
    public static var abiVersion: UInt32 {
        ferrolight_abi_version()
    }

    private let handle: OpaquePointer
    private let lock: UnsafeMutablePointer<pthread_rwlock_t>

    /// A core holding no Items; nil only if the core could not be created.
    public init?() {
        guard let handle = ferrolight_core_new() else { return nil }
        self.handle = handle
        lock = .allocate(capacity: 1)
        pthread_rwlock_init(lock, nil)
    }

    deinit {
        ferrolight_core_free(handle)
        pthread_rwlock_destroy(lock)
        lock.deallocate()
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
        pthread_rwlock_wrlock(lock)
        defer { pthread_rwlock_unlock(lock) }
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
        pthread_rwlock_rdlock(lock)
        let found = query.withUTF8 { text in
            ferrolight_core_search(handle, text.baseAddress, text.count, max(limit, 0))
        }
        pthread_rwlock_unlock(lock)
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

    private static func string(_ pointer: UnsafePointer<UInt8>?, _ length: Int) -> String {
        String(decoding: UnsafeBufferPointer(start: pointer, count: length), as: UTF8.self)
    }
}
