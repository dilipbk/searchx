import AppKit
import FerrolightKit

/// Builds the objects the app runs with, so `--self-check` exercises the same path.
@MainActor
func makePanel() -> SearchPanel {
    SearchPanel(content: SearchView(query: "", rows: []))
}

/// Builds everything without entering the run loop; returns the exit status.
@MainActor
func selfCheck() -> Int32 {
    let version = Core.abiVersion
    print("core ABI version: \(version)")
    guard version == Core.expectedABIVersion else {
        print("self-check failed: expected core ABI version \(Core.expectedABIVersion)")
        return 1
    }
    let app = NSApplication.shared
    // Inside the bundle, LSUIElement already makes this an accessory app and the
    // call reports false, so check the policy that results instead.
    app.setActivationPolicy(.accessory)
    guard app.activationPolicy() == .accessory else {
        print("self-check failed: could not become an accessory app")
        return 1
    }
    let panel = makePanel()
    guard panel.isFloatingPanel, panel.styleMask.contains(.borderless),
        panel.contentView != nil, panel.frame.width > 0, panel.frame.height > 0
    else {
        print("self-check failed: search panel was not built as expected")
        return 1
    }
    print("self-check ok")
    return 0
}

final class AppDelegate: NSObject, NSApplicationDelegate {
    private var panel: SearchPanel?

    func applicationDidFinishLaunching(_ notification: Notification) {
        MainActor.assumeIsolated {
            let panel = makePanel()
            panel.center()
            panel.makeKeyAndOrderFront(nil)
            self.panel = panel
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
