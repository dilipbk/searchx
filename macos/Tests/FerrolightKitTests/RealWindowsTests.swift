import AppKit
import XCTest

@testable import FerrolightKit

/// The windows of real apps, TextEdit and one made here, read, brought to the front,
/// minimized and closed. It opens and closes windows on the screen and needs the Accessibility
/// permission, so it runs only when asked to, as GitHub Actions does.
@MainActor
final class RealWindowsTests: XCTestCase {
    private var folder: TempFolder!

    override func setUp() async throws {
        try XCTSkipUnless(
            ProcessInfo.processInfo.environment["FERROLIGHT_TEST_REAL_WINDOWS"] == "1",
            "set FERROLIGHT_TEST_REAL_WINDOWS=1 to open and close TextEdit's windows")
        XCTAssertTrue(AXIsProcessTrusted(), "allowed in Accessibility")
        NSApplication.shared.finishLaunching()
        folder = try TempFolder("real-windows")
    }

    /// Takes events as the app does until `isSo`, for at most `seconds`: macOS says that
    /// another desktop came into sight by one.
    private func wait(
        _ seconds: TimeInterval = 15, for what: String, line: UInt = #line, _ isSo: () -> Bool
    ) {
        let deadline = Date(timeIntervalSinceNow: seconds)
        while !isSo() {
            guard Date() < deadline else { return XCTFail("waited for \(what)", line: line) }
            let next = Date(timeIntervalSinceNow: 0.05)
            while let event = NSApp.nextEvent(
                matching: .any, until: next, inMode: .default, dequeue: true)
            {
                NSApp.sendEvent(event)
            }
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
        func bringForward(_ id: UInt64) -> Bool? {
            var isFound: Bool?
            actions.bringForward(id) { isFound = $0 }
            wait(for: "an answer") { isFound != nil }
            return isFound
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
        XCTAssertEqual(bringForward(one.windowID), true)
        wait(for: "one in front") { _ = listed(); return front()?.hasPrefix("real-one") == true }

        let two = try window("real-two")
        var isMinimized = false
        actions.minimize(two.windowID) { isMinimized = $0 }
        wait(for: "two minimized") { isMinimized }
        XCTAssertEqual(try window("real-two").note, "TextEdit · Minimized")
        XCTAssertEqual(try window("real-two").windowID, two.windowID)
        XCTAssertEqual(bringForward(two.windowID), true)
        wait(for: "two in front") { _ = listed(); return front()?.hasPrefix("real-two") == true }
        XCTAssertEqual(try window("real-two").note, "TextEdit")

        // On a desktop of its own, as a full-screen window is, the others are out of
        // sight and still listed.
        let app = try XCTUnwrap(
            NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.TextEdit").first)
        var asked = Date()
        let observer = NSWorkspace.shared.notificationCenter.addObserver(
            forName: NSWorkspace.activeSpaceDidChangeNotification, object: nil, queue: .main
        ) { _ in
            MainActor.assumeIsolated {
                print("told of another desktop \(Date().timeIntervalSince(asked)) s after asking")
            }
        }
        defer { NSWorkspace.shared.notificationCenter.removeObserver(observer) }
        func fullScreen(_ isOn: Bool) {
            asked = Date()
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
        XCTAssertEqual(bringForward(one.windowID), true)
        wait(for: "one in front, on its desktop") {
            listed().first { $0.windowID == two.windowID }?.note == "TextEdit · On another desktop"
                && front()?.hasPrefix("real-one") == true
        }
        XCTAssertEqual(bringForward(two.windowID), true)
        wait(for: "two in front, full screen") { _ = listed(); return front()?.hasPrefix("real-two") == true }
        fullScreen(false)
        wait(for: "all on one desktop") { listed().allSatisfy { $0.note == "TextEdit" } }

        var isClosed: Bool?
        actions.close(one.windowID) { isClosed = $0 }
        wait(for: "one closed") { isClosed != nil }
        XCTAssertEqual(isClosed, true)
        XCTAssertEqual(core.search("/window real-", limit: 50).count, 2)
        XCTAssertEqual(bringForward(one.windowID), false)

        app.terminate()
        wait(for: "none left") { listed().isEmpty }
    }
    /// An app that hides the window it is asked to close, as many do, and on SIGUSR1
    /// makes tabs of two windows that have the same title.
    private static let otherApp = """
        import AppKit
        let app = NSApplication.shared
        app.setActivationPolicy(.regular)
        func window(_ title: String, _ x: CGFloat) -> NSWindow {
            let window = NSWindow(
                contentRect: NSRect(x: x, y: 300, width: 300, height: 200),
                styleMask: [.titled, .closable, .miniaturizable], backing: .buffered, defer: false)
            window.title = title
            window.isReleasedWhenClosed = false
            window.makeKeyAndOrderFront(nil)
            return window
        }
        let windows = [window("other-hides", 100), window("other-tab", 420), window("other-tab", 740)]
        signal(SIGUSR1, SIG_IGN)
        let source = DispatchSource.makeSignalSource(signal: SIGUSR1, queue: .main)
        source.setEventHandler {
            windows[1].addTabbedWindow(windows[2], ordered: .above)
            windows[2].makeKeyAndOrderFront(nil)
        }
        source.resume()
        app.activate()
        app.run()
        """

    func testOneItsAppHidesOrThatIsATabBehindIsNotListed() throws {
        let source = folder.at("main.swift")
        try Self.otherApp.write(toFile: source, atomically: true, encoding: .utf8)
        let compiler = try Process.run(
            URL(fileURLWithPath: "/usr/bin/xcrun"),
            arguments: ["swiftc", source, "-o", folder.at("other-app")])
        compiler.waitUntilExit()
        XCTAssertEqual(compiler.terminationStatus, 0)
        let other = try Process.run(URL(fileURLWithPath: folder.at("other-app")), arguments: [])
        defer { other.terminate() }

        let core = try XCTUnwrap(Core())
        let windows = OpenWindows(core: core)
        windows.follow()
        func listed() -> [SearchResult] {
            var isRead = false
            windows.read { isRead = true }
            wait(for: "the windows to be read") { isRead }
            return core.search("/window other-", limit: 50)
        }
        wait(for: "three windows") { listed().count == 3 }

        let hides = try XCTUnwrap(listed().first { $0.name == "other-hides" })
        var isClosed: Bool?
        windows.actions.close(hides.windowID) { isClosed = $0 }
        wait(for: "an answer") { isClosed != nil }
        XCTAssertEqual(isClosed, true)
        XCTAssertEqual(listed().map(\.name), ["other-tab", "other-tab"])

        kill(other.processIdentifier, SIGUSR1)
        wait(for: "one row for both tabs") { listed().count == 1 }
        XCTAssertEqual(listed().first?.note?.contains("another desktop") ?? false, false)
    }
}
