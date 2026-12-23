import XCTest

@testable import FerrolightKit

/// The clipboard history's key and opening: a key made on first use and kept,
/// the history started over when its key is lost, and left alone when the key
/// cannot be read. The tests keep keys in memory; the keychain is checked on a
/// real Mac.
final class ClipboardHistoryTests: XCTestCase {
    /// A key store that cannot be read, as when the person denies access.
    private final class LockedKeyStore: ClipboardKeyStore, @unchecked Sendable {
        struct Locked: Error {}
        func key() throws -> Data? { throw Locked() }
        func save(_ key: Data) throws { throw Locked() }
    }

    private func makeHistory(in folder: TempFolder, keys: ClipboardKeyStore) throws -> (
        ClipboardHistory, Core
    ) {
        let core = try XCTUnwrap(Core())
        let history = ClipboardHistory(
            core: core, directory: URL(fileURLWithPath: folder.path), keys: keys)
        return (history, core)
    }

    func testTheFirstOpeningMakesAKeyKeepsItAndOpensAnEmptyHistory() throws {
        let folder = try TempFolder("history-first")
        let keys = InMemoryKeyStore()
        let (history, core) = try makeHistory(in: folder, keys: keys)

        XCTAssertEqual(history.open(), .opened)

        XCTAssertEqual(try keys.key()?.count, 32)
        XCTAssertEqual(core.search("/clipboard ", limit: 50).map(\.name), ["Nothing copied yet"])
    }

    func testTwoKeysMadeAreNotTheSame() throws {
        let first = try XCTUnwrap(ClipboardHistory.randomKey())
        let second = try XCTUnwrap(ClipboardHistory.randomKey())

        XCTAssertEqual(first.count, 32)
        XCTAssertNotEqual(first, second)
    }

    func testOpeningAgainWithTheKeptKeyFindsWhatWasCopied() throws {
        let folder = try TempFolder("history-again")
        let keys = InMemoryKeyStore()
        do {
            let (history, core) = try makeHistory(in: folder, keys: keys)
            XCTAssertEqual(history.open(), .opened)
            recordText("kept across launches", in: "Notes", secondsAgo: 5, core: core)
            history.close()
            XCTAssertEqual(
                core.search("/clipboard ", limit: 50).map(\.name), ["Clipboard history is off"])
        }
        let (history, core) = try makeHistory(in: folder, keys: keys)

        XCTAssertEqual(history.open(), .opened)

        XCTAssertEqual(core.search("/clipboard ", limit: 50).map(\.name), ["kept across launches"])
    }

    func testAHistoryWhoseKeyIsLostIsErasedAndStartedOverWithANewKey() throws {
        let folder = try TempFolder("history-lost-key")
        do {
            let (history, core) = try makeHistory(in: folder, keys: InMemoryKeyStore())
            XCTAssertEqual(history.open(), .opened)
            recordText("unreadable without its key", in: "Notes", secondsAgo: 5, core: core)
        }
        let keys = InMemoryKeyStore()
        let (history, core) = try makeHistory(in: folder, keys: keys)

        XCTAssertEqual(history.open(), .startedOver)

        XCTAssertEqual(try keys.key()?.count, 32)
        XCTAssertEqual(core.search("/clipboard ", limit: 50).map(\.name), ["Nothing copied yet"])
        recordText("after starting over", in: "Notes", secondsAgo: 1, core: core)
        history.close()
        XCTAssertEqual(history.open(), .opened, "the new key is the one kept")
    }

    func testAKeyThatCannotBeReadLeavesTheHistoryAsItIs() throws {
        let folder = try TempFolder("history-locked")
        let keys = InMemoryKeyStore()
        do {
            let (history, core) = try makeHistory(in: folder, keys: keys)
            XCTAssertEqual(history.open(), .opened)
            recordText("still there", in: "Notes", secondsAgo: 5, core: core)
        }
        do {
            let (history, core) = try makeHistory(in: folder, keys: LockedKeyStore())

            guard case .unavailable = history.open() else {
                return XCTFail("a key that cannot be read should leave the history unavailable")
            }
            XCTAssertEqual(
                core.search("/clipboard ", limit: 50).map(\.name), ["Clipboard history is off"])
        }
        let (history, core) = try makeHistory(in: folder, keys: keys)

        XCTAssertEqual(history.open(), .opened)
        XCTAssertEqual(core.search("/clipboard ", limit: 50).map(\.name), ["still there"])
    }
}
