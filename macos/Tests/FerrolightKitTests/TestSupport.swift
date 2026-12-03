import Foundation
import XCTest

@testable import FerrolightKit

/// A folder of its own under the temporary folder, removed when released.
final class TempFolder {
    /// The folder's path, as the core is given it and as locators start.
    let path: String

    init(_ label: String) throws {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent(
            "ferrolight-\(label)-\(UUID().uuidString)", isDirectory: true)
        try FileManager.default.createDirectory(at: url, withIntermediateDirectories: true)
        path = url.path
    }

    deinit {
        try? FileManager.default.removeItem(atPath: path)
    }

    /// The full path of `relative`, written with `/` between its parts.
    func at(_ relative: String) -> String {
        path + "/" + relative
    }

    /// Creates an empty file at `relative`, and the folders it is in; returns its path.
    @discardableResult
    func file(_ relative: String) throws -> String {
        let full = at(relative)
        try FileManager.default.createDirectory(
            atPath: (full as NSString).deletingLastPathComponent,
            withIntermediateDirectories: true)
        guard FileManager.default.createFile(atPath: full, contents: Data()) else {
            throw CocoaError(.fileWriteUnknown)
        }
        return full
    }

    /// Creates the folder at `relative`, and the folders it is in; returns its path.
    @discardableResult
    func folder(_ relative: String) throws -> String {
        let full = at(relative)
        try FileManager.default.createDirectory(atPath: full, withIntermediateDirectories: true)
        return full
    }

    /// Whether the folder holds anything.
    var isEmpty: Bool {
        ((try? FileManager.default.contentsOfDirectory(atPath: path)) ?? []).isEmpty
    }
}

/// Waits up to thirty seconds for `core` to say its index is watching: the
/// folder has been read and its files can be searched.
func waitUntilWatching(_ core: Core, file: StaticString = #filePath, line: UInt = #line) {
    let deadline = Date().addingTimeInterval(30)
    while core.indexStatus().state != .watching {
        guard Date() < deadline else {
            XCTFail("after 30 s the index is \(core.indexStatus())", file: file, line: line)
            return
        }
        Thread.sleep(forTimeInterval: 0.05)
    }
}

/// A response saved from the exchange-rate source, the European Central Bank's
/// reference rates of 2 December 2026 (1.0856 US dollars to the euro): the
/// fixture the core's own tests use, read from this checkout.
func sampleExchangeRates() throws -> Data {
    let fixture = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent()  // FerrolightKitTests
        .deletingLastPathComponent()  // Tests
        .deletingLastPathComponent()  // macos
        .deletingLastPathComponent()  // the repository
        .appendingPathComponent("crates/ferrolight-answers/tests/fixtures")
        .appendingPathComponent("frankfurter-ecb-2026-12-02.json")
    return try Data(contentsOf: fixture)
}
