import AppKit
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

/// The key the tests open clipboard histories with, in place of one kept in
/// the keychain.
let testClipboardKey = Data(repeating: 7, count: 32)

/// The time `seconds` before now, to the whole second, so it crosses the
/// boundary as milliseconds and comes back exactly.
func secondsAgo(_ seconds: TimeInterval) -> Date {
    Date(timeIntervalSince1970: (Date().timeIntervalSince1970 - seconds).rounded(.down))
}

/// A core whose clipboard history is open in `folder` with `testClipboardKey`.
func coreWithClipboardHistory(
    in folder: TempFolder, file: StaticString = #filePath, line: UInt = #line
) throws -> Core {
    let core = try XCTUnwrap(Core(), file: file, line: line)
    XCTAssertEqual(
        core.openClipboard(directory: folder.path, key: testClipboardKey), .opened, file: file,
        line: line)
    return core
}

/// Something copied in `app` `seconds` seconds ago.
func copying(
    _ content: ClipboardContent?, in app: String, secondsAgo seconds: TimeInterval = 0
) -> Copied {
    Copied(
        content: content,
        sourceApp: ClipboardSourceApp(identifier: "com.example.\(app)", name: app),
        copiedAt: secondsAgo(seconds))
}

/// Records `text` as copied in `app` `seconds` seconds ago, and returns the
/// id of the entry it added.
@discardableResult
func recordText(
    _ text: String, in app: String, secondsAgo seconds: TimeInterval, core: Core,
    file: StaticString = #filePath, line: UInt = #line
) -> Int64 {
    let recorded = core.recordClipboard(copying(.text(text), in: app, secondsAgo: seconds))
    guard case .added(let id) = recorded else {
        XCTFail("\(text) was not added: \(recorded)", file: file, line: line)
        return 0
    }
    return id
}

/// A small PNG image of `width` by `height` pixels.
func pngImage(width: Int, height: Int) throws -> Data {
    let bitmap = try XCTUnwrap(
        NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8,
            samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
            bytesPerRow: 0, bitsPerPixel: 0))
    return try XCTUnwrap(bitmap.representation(using: .png, properties: [:]))
}

/// A response saved from the exchange-rate source on 3 December 2026, every
/// currency's rate against the euro (1.0885 US dollars, 161.64 Nepalese rupees):
/// the fixture the core's own tests use, read from this checkout.
func sampleExchangeRates() throws -> Data {
    let fixture = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent()  // FerrolightKitTests
        .deletingLastPathComponent()  // Tests
        .deletingLastPathComponent()  // macos
        .deletingLastPathComponent()  // the repository
        .appendingPathComponent("crates/ferrolight-answers/tests/fixtures")
        .appendingPathComponent("frankfurter-eur-2026-12-03.json")
    return try Data(contentsOf: fixture)
}
