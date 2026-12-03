import AppKit
import FerrolightKit

/// Builds the objects the app runs with, lists this Mac's real apps and checks a
/// few Queries, without entering the run loop. Returns the exit status.
@MainActor
func selfCheck() -> Int32 {
    func fail(_ message: String) -> Int32 {
        print("self-check failed: \(message)")
        return 1
    }

    let version = Core.abiVersion
    print("core ABI version: \(version)")
    guard version == Core.expectedABIVersion else {
        return fail("expected core ABI version \(Core.expectedABIVersion)")
    }
    let app = NSApplication.shared
    // Inside the bundle, LSUIElement already makes this an accessory app and the
    // call reports false, so check the policy that results instead.
    app.setActivationPolicy(.accessory)
    guard app.activationPolicy() == .accessory else {
        return fail("could not become an accessory app")
    }

    guard let controller = AppController() else { return fail("could not create the core") }
    let panel = controller.panel
    guard panel.isFloatingPanel, panel.styleMask.contains(.borderless),
        panel.styleMask.contains(.nonactivatingPanel), panel.canBecomeKey, !panel.isVisible,
        panel.contentView != nil, panel.frame.width > 0, panel.frame.height > 0
    else {
        return fail("search panel was not built as expected")
    }

    let count = controller.loadApps()
    print("apps found: \(count)")
    guard count > 0 else { return fail("no apps found") }

    for (query, expected) in [("saf", "Safari"), ("term", "Terminal")] {
        controller.model.query = query
        guard let first = controller.model.results.first else {
            return fail("Query \"\(query)\" found nothing")
        }
        print("Query \"\(query)\": first Result \(first.name) (\(first.locator))")
        guard first.name == expected else {
            return fail("Query \"\(query)\" should have \(expected) first")
        }
    }
    controller.model.query = ""

    // A runner may refuse a global hotkey, so this is reported, not checked.
    let status = controller.registerHotKey()
    print("hotkey \(HotKey.optionSpace): \(status)")

    print("self-check ok")
    return 0
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    private var controller: AppController?

    func applicationDidFinishLaunching(_ notification: Notification) {
        MainActor.assumeIsolated {
            guard let controller = AppController() else {
                FileHandle.standardError.write(Data("Ferrolight: could not create the core\n".utf8))
                NSApp.terminate(nil)
                return
            }
            controller.start()
            self.controller = controller
        }
    }

    func applicationWillTerminate(_ notification: Notification) {
        MainActor.assumeIsolated {
            controller?.saveIndexBeforeQuitting()
        }
    }
}

MainActor.assumeIsolated {
    if CommandLine.arguments.contains("--self-check") {
        exit(selfCheck())
    }
    guard Core.abiVersion == Core.expectedABIVersion else {
        FileHandle.standardError.write(Data("Ferrolight: the core does not match this app\n".utf8))
        exit(1)
    }
    let app = NSApplication.shared
    let delegate = AppDelegate()
    app.delegate = delegate
    app.setActivationPolicy(.accessory)
    app.run()
}
