import AppKit
import XCTest

@testable import FerrolightKit

/// The windows of a real app, TextEdit, read, brought to the front, minimized and
/// closed. It opens and closes windows on the screen and needs the Accessibility
/// permission, so it runs only when asked to, as GitHub Actions does.
@MainActor
final class RealWindowsTests: XCTestCase {
    private var folder: TempFolder!

    override func setUp() async throws {
        try XCTSkipUnless(
            ProcessInfo.processInfo.environment["FERROLIGHT_TEST_REAL_WINDOWS"] == "1",
            "set FERROLIGHT_TEST_REAL_WINDOWS=1 to open and close TextEdit's windows")
        XCTAssertTrue(AXIsProcessTrusted(), "allowed in Accessibility")
        folder = try TempFolder("real-windows")
    }

    /// Runs the main loop until `isSo`, for at most `seconds`.
    private func wait(
        _ seconds: TimeInterval = 15, for what: String, line: UInt = #line, _ isSo: () -> Bool
    ) {
        let deadline = Date(timeIntervalSinceNow: seconds)
        while !isSo() {
            guard Date() < deadline else { return XCTFail("waited for \(what)", line: line) }
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 0.05))
        }
    }

    func testWindowsAreReadBroughtToTheFrontMinimizedAndClosed() throws {
        let names = ["real-one.txt", "real-two.txt", "real-three.txt"]
        let files = try names.map { URL(fileURLWithPath: try folder.file($0)) }
        let editor = URL(fileURLWithPath: "/System/Applications/TextEdit.app")
        for file in files {
            NSWorkspace.shared.open(
                [file], withApplicationAt: editor, configuration: NSWorkspace.OpenConfiguration())
            RunLoop.main.run(until: Date(timeIntervalSinceNow: 1))
        }
        let core = try XCTUnwrap(Core())
        let windows = OpenWindows(core: core)
        let actions = windows.actions
        windows.follow()

        func listed() -> [SearchResult] {
            var isRead = false
            windows.read { isRead = true }
            wait(for: "the windows to be read") { isRead }
            return core.search("/window real-", limit: 50)
        }
        func window(_ name: String) throws -> SearchResult {
            try XCTUnwrap(listed().first { $0.name.hasPrefix(name) }, name)
        }
        func front() -> String? {
            core.search("/window ", limit: 50).last?.name
        }

        wait(for: "three windows") { listed().count == 3 }
        let started = Date()
        let all = listed()
        print("windows read in \(Date().timeIntervalSince(started) * 1000) ms")
        XCTAssertTrue(all.allSatisfy { $0.note == "TextEdit" }, "\(all.map(\.note))")
        XCTAssertTrue(all.allSatisfy { $0.locator == editor.path }, "\(all.map(\.locator))")

        let one = try window("real-one")
        XCTAssertTrue(actions.bringForward(one.windowID))
        wait(for: "one in front") { _ = listed(); return front()?.hasPrefix("real-one") == true }

        let two = try window("real-two")
        var isMinimized = false
        actions.minimize(two.windowID) { isMinimized = true }
        wait(for: "two minimized") { isMinimized }
        XCTAssertEqual(try window("real-two").note, "TextEdit · Minimized")
        XCTAssertEqual(try window("real-two").windowID, two.windowID)
        XCTAssertTrue(actions.bringForward(two.windowID))
        wait(for: "two in front") { _ = listed(); return front()?.hasPrefix("real-two") == true }
        XCTAssertEqual(try window("real-two").note, "TextEdit")

        // On a desktop of its own, as a full-screen window is, the others are out of
        // sight and still listed.
        let app = try XCTUnwrap(
            NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.TextEdit").first)
        func fullScreen(_ isOn: Bool) {
            var window: CFTypeRef?
            AXUIElementCopyAttributeValue(
                AXUIElementCreateApplication(app.processIdentifier),
                kAXFocusedWindowAttribute as CFString, &window)
            guard let window else { return XCTFail("no window in front") }
            AXUIElementSetAttributeValue(
                window as! AXUIElement, "AXFullScreen" as CFString,
                isOn ? kCFBooleanTrue : kCFBooleanFalse)
        }
        fullScreen(true)
        wait(for: "the others on another desktop") {
            listed().filter { $0.note == "TextEdit · On another desktop" }.count == 2
        }
        XCTAssertTrue(actions.bringForward(one.windowID))
        wait(for: "one in front, on its desktop") {
            listed().first { $0.windowID == two.windowID }?.note == "TextEdit · On another desktop"
                && front()?.hasPrefix("real-one") == true
        }
        XCTAssertTrue(actions.bringForward(two.windowID))
        wait(for: "two in front, full screen") { _ = listed(); return front()?.hasPrefix("real-two") == true }
        fullScreen(false)
        wait(for: "all on one desktop") { listed().allSatisfy { $0.note == "TextEdit" } }

        var isClosed: Bool?
        actions.close(one.windowID) { isClosed = $0 }
        wait(for: "one closed") { isClosed != nil }
        XCTAssertEqual(isClosed, true)
        XCTAssertEqual(core.search("/window real-", limit: 50).count, 2)
        XCTAssertFalse(actions.bringForward(one.windowID))

        app.terminate()
        wait(for: "none left") { listed().isEmpty }
    }
}
