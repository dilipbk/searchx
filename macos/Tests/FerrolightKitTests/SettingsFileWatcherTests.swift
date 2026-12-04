import Foundation
import XCTest

@testable import FerrolightKit

/// Following the settings file, so an edit made in a text editor takes effect
/// without restarting the app.
final class SettingsFileWatcherTests: XCTestCase {
    private func watcher(
        _ folder: TempFolder, calls: XCTestExpectation
    ) -> SettingsFileWatcher {
        SettingsFileWatcher(
            file: URL(fileURLWithPath: folder.at("settings.toml")), delay: 0.05
        ) { calls.fulfill() }
    }

    /// An expectation that a later, unrelated callback does not fail.
    private func calledBack(_ description: String) -> XCTestExpectation {
        let called = expectation(description: description)
        called.assertForOverFulfill = false
        return called
    }

    private func write(_ text: String, to path: String, atomically: Bool) throws {
        try text.write(toFile: path, atomically: atomically, encoding: .utf8)
    }

    func testCreatingTheFileCallsBack() throws {
        let folder = try TempFolder("settings-watch-create")
        let called = calledBack("called back")
        let watching = watcher(folder, calls: called)

        try write("[general]\n", to: folder.at("settings.toml"), atomically: true)

        wait(for: [called], timeout: 5)
        withExtendedLifetime(watching) {}
    }

    func testReplacingTheFileAsAnEditorSavesCallsBackEachTime() throws {
        let folder = try TempFolder("settings-watch-replace")
        try write("[general]\n", to: folder.at("settings.toml"), atomically: true)
        let first = calledBack("called back after the first save")
        var calls = [first]
        let watching = SettingsFileWatcher(
            file: URL(fileURLWithPath: folder.at("settings.toml")), delay: 0.05
        ) { calls.first?.fulfill() }

        try write("[general]\ntheme = \"dark\"\n", to: folder.at("settings.toml"), atomically: true)
        wait(for: [first], timeout: 5)
        calls.removeAll()
        let second = calledBack("called back after the second save")
        calls.append(second)
        try write(
            "[general]\ntheme = \"light\"\n", to: folder.at("settings.toml"), atomically: true)

        wait(for: [second], timeout: 5)
        withExtendedLifetime(watching) {}
    }

    func testWritingTheFileInPlaceCallsBack() throws {
        let folder = try TempFolder("settings-watch-in-place")
        try write("[general]\n", to: folder.at("settings.toml"), atomically: true)
        let called = calledBack("called back")
        let watching = watcher(folder, calls: called)

        let handle = try XCTUnwrap(FileHandle(forWritingAtPath: folder.at("settings.toml")))
        handle.seekToEndOfFile()
        handle.write(Data("theme = \"dark\"\n".utf8))
        try handle.close()

        wait(for: [called], timeout: 5)
        withExtendedLifetime(watching) {}
    }

    func testAnotherFileInTheFolderChangingDoesNotCallBack() throws {
        let folder = try TempFolder("settings-watch-other")
        try write("[general]\n", to: folder.at("settings.toml"), atomically: true)
        let called = expectation(description: "called back")
        called.isInverted = true
        let watching = watcher(folder, calls: called)

        try write("saved index", to: folder.at("files.index"), atomically: true)

        wait(for: [called], timeout: 0.5)
        withExtendedLifetime(watching) {}
    }
}
