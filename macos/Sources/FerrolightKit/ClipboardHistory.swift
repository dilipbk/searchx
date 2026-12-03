import Foundation
import Security

/// Where the clipboard history's 32-byte key is kept: the login keychain in the
/// app, memory in the tests and the self-check.
public protocol ClipboardKeyStore: Sendable {
    /// The key kept, or nil if none is kept yet. Throws if the key could not be
    /// read, as when the person denies Ferrolight access to it.
    func key() throws -> Data?
    /// Keeps `key`, replacing any key kept before.
    func save(_ key: Data) throws
}

/// The key kept in the person's login keychain, as a generic password with the
/// service `io.github.dilipbk.ferrolight` and the account `clipboard-history-key`.
public struct KeychainKeyStore: ClipboardKeyStore {
    public static let service = "io.github.dilipbk.ferrolight"
    public static let account = "clipboard-history-key"
    /// The name Keychain Access shows for the item.
    public static let label = "Ferrolight clipboard history"

    /// A keychain call that failed, with the status it returned.
    public struct Failure: Error, CustomStringConvertible {
        public let status: OSStatus

        public var description: String {
            let message = SecCopyErrorMessageString(status, nil) as String?
            return "\(message ?? "keychain error") (\(status))"
        }
    }

    public init() {}

    private var item: [String: Any] {
        [
            kSecClass as String: kSecClassGenericPassword,
            kSecAttrService as String: Self.service,
            kSecAttrAccount as String: Self.account,
        ]
    }

    public func key() throws -> Data? {
        var query = item
        query[kSecReturnData as String] = true
        query[kSecMatchLimit as String] = kSecMatchLimitOne
        var found: CFTypeRef?
        let status = SecItemCopyMatching(query as CFDictionary, &found)
        switch status {
        case errSecSuccess: return found as? Data
        case errSecItemNotFound: return nil
        default: throw Failure(status: status)
        }
    }

    public func save(_ key: Data) throws {
        let updated = SecItemUpdate(
            item as CFDictionary, [kSecValueData as String: key] as CFDictionary)
        if updated == errSecSuccess { return }
        guard updated == errSecItemNotFound else { throw Failure(status: updated) }
        var new = item
        new[kSecValueData as String] = key
        new[kSecAttrLabel as String] = Self.label
        let added = SecItemAdd(new as CFDictionary, nil)
        guard added == errSecSuccess else { throw Failure(status: added) }
    }
}

/// A key kept in memory only, for the tests and the self-check, which never
/// touch the person's keychain.
public final class InMemoryKeyStore: ClipboardKeyStore, @unchecked Sendable {
    private let lock = NSLock()
    private var kept: Data?

    public init(key: Data? = nil) {
        kept = key
    }

    public func key() throws -> Data? {
        lock.withLock { kept }
    }

    public func save(_ key: Data) throws {
        lock.withLock { kept = key }
    }
}

/// The clipboard history on this Mac: the encrypted store in the data
/// directory, opened by the core with the key kept in `keys`, which is made on
/// first use.
///
/// History that cannot be decrypted is of no use, so when the store was made
/// with another key (the keychain item was lost) or is damaged, it is erased
/// and started over, and that is logged. When the key cannot be read at all,
/// as when the person denies access to it, nothing is erased.
public final class ClipboardHistory: @unchecked Sendable {
    /// The length of the key, in bytes.
    public static let keyBytes = 32

    /// What opening the history did.
    public enum Opened: Sendable, Hashable {
        case opened
        /// The store could not be read with the key kept, so it was erased and
        /// a new, empty one opened.
        case startedOver
        /// It could not be opened, for this reason, worded for the menu.
        case unavailable(String)
    }

    private let core: Core
    /// The folder the store is kept in.
    public let directory: URL
    private let keys: ClipboardKeyStore
    private let makeKey: () -> Data?

    /// The history kept in `directory`, opened through `core` with the key in
    /// `keys`, a new one from `makeKey` on first use.
    public init(
        core: Core, directory: URL, keys: ClipboardKeyStore,
        makeKey: @escaping () -> Data? = ClipboardHistory.randomKey
    ) {
        self.core = core
        self.directory = directory
        self.keys = keys
        self.makeKey = makeKey
    }

    /// Opens the history, making and keeping a key first if none is kept. May
    /// wait for the keychain, which can ask the person, and reads the history's
    /// list; call it off the main thread.
    public func open() -> Opened {
        var key: Data
        do {
            if let kept = try keys.key(), kept.count == Self.keyBytes {
                key = kept
            } else {
                guard let made = makeKey(), made.count == Self.keyBytes else {
                    return .unavailable("No key could be made")
                }
                try keys.save(made)
                key = made
            }
        } catch {
            NSLog("Ferrolight could not read the clipboard history's key: %@", "\(error)")
            return .unavailable("Its key in the keychain could not be read")
        }
        defer { key.resetBytes(in: 0..<key.count) }
        let path = directory.path
        switch core.openClipboard(directory: path, key: key) {
        case .opened:
            return .opened
        case .wrongKey, .damaged:
            NSLog(
                "Ferrolight could not read the clipboard history in %@ with its key; erasing it and starting over",
                path)
            guard core.eraseClipboard(directory: path),
                core.openClipboard(directory: path, key: key) == .opened
            else { return .unavailable("It could not be started over") }
            return .startedOver
        case .failed:
            NSLog("Ferrolight could not open the clipboard history in %@", path)
            return .unavailable("It could not be opened")
        }
    }

    /// Closes the history: nothing is recorded or listed, and what it holds
    /// stays on disk for when it is opened again.
    public func close() {
        core.closeClipboard()
    }

    /// A new key of random bytes from the system; nil if it gave none.
    public static func randomKey() -> Data? {
        var bytes = [UInt8](repeating: 0, count: keyBytes)
        guard SecRandomCopyBytes(kSecRandomDefault, keyBytes, &bytes) == errSecSuccess else {
            return nil
        }
        let key = Data(bytes)
        for index in bytes.indices { bytes[index] = 0 }
        return key
    }
}
