import AppKit
import FerrolightKit

// Screenshots of each state of Setup, Settings and the update window, captured
// from the screen with their title bars, toolbars and Liquid Glass. Drawn
// offscreen, glass buttons hide the page or show no glass at all.
//
// Usage: FerrolightSnapshots --windows <output-directory>
//
// The windows take the Mac's focus while they are captured, so that they show
// the system accent and the focus ring. Captured with screencapture, as
// `--glass` is.

/// Shows each state in each appearance and captures its window; returns how
/// many pictures failed.
@MainActor
func renderWindows(to directory: URL) -> Int {
    let app = NSApplication.shared
    app.setActivationPolicy(.accessory)
    app.finishLaunching()
    let scratch = FileManager.default.temporaryDirectory.appendingPathComponent(
        "ferrolight-windows-\(UUID().uuidString)", isDirectory: true)
    defer { try? FileManager.default.removeItem(at: scratch) }

    var failures = 0
    for appearance in appearances {
        app.appearance = NSAppearance(named: appearance.appearance)
        Heat.increasesContrast = { appearance.increasesContrast }

        /// Captures the window `show` shows; what it returns is kept meanwhile.
        func capture(_ name: String, _ show: () throws -> AnyObject) {
            let file = directory.appendingPathComponent("\(name)-\(appearance.name).png")
            do {
                let shown = try show()
                app.activate(ignoringOtherApps: true)
                runApp(for: 0.6)
                guard let window = app.windows.first(where: { $0.isVisible }) else {
                    throw SnapshotError.render("no window is shown")
                }
                defer { withExtendedLifetime(shown) { window.close() } }
                // The first activation can take longer.
                for _ in 0..<50 where !window.isKeyWindow { runApp(for: 0.1) }
                guard window.isKeyWindow else {
                    throw SnapshotError.render("the window is inactive: no accent, no focus ring")
                }
                let screencapture = Process()
                screencapture.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
                screencapture.arguments = ["-x", "-o", "-l", "\(window.windowNumber)", file.path]
                try screencapture.run()
                screencapture.waitUntilExit()
                guard let png = try? Data(contentsOf: file), let bitmap = NSBitmapImageRep(data: png)
                else {
                    throw SnapshotError.render(
                        "screencapture exited \(screencapture.terminationStatus)")
                }
                try checkNotBlank(bitmap)
                print("wrote \(file.path) (\(bitmap.pixelsWide)x\(bitmap.pixelsHigh))")
            } catch {
                failures += 1
                print("FAILED \(file.lastPathComponent): \(error)")
            }
            runApp(for: 0.1)
        }

        for state in setupStates {
            capture("setup-\(state.name)") {
                let window = SetupWindow(
                    model: try setupModel(for: state, scratch: scratch),
                    icon: try brandIcon(appearance.appearance))
                window.show()
                return window
            }
        }
        for state in settingsStates {
            for page in state.pages {
                capture("settings-\(state.name)-\(page)") {
                    let model = try settingsModel(for: state, scratch: scratch)
                    let window = SettingsWindow(model: model)
                    window.show(page)
                    // After the tab is shown, which stops recording the hotkey.
                    state.act(model)
                    return window
                }
            }
        }
        for state in updateCheckStates {
            capture("update-\(state.name)") {
                let window = UpdateCheckWindow(
                    checker: try updateChecker(for: state), openPage: { _ in })
                window.checkForUpdates(nil)
                return window
            }
        }
    }
    return failures
}

/// Runs the app for `seconds`, handling its events, such as its activation.
@MainActor
private func runApp(for seconds: TimeInterval) {
    let app = NSApplication.shared
    let end = Date().addingTimeInterval(seconds)
    while let event = app.nextEvent(matching: .any, until: end, inMode: .default, dequeue: true) {
        app.sendEvent(event)
    }
}
