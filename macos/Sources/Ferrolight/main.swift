import AppKit
import FerrolightKit

/// Builds the objects the app runs with, lists this Mac's real apps, indexes a
/// small folder tree made for the check (never the home folder) and checks a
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

    if let problem = checkFileIndex(controller) {
        return fail(problem)
    }
    controller.model.query = ""

    // A runner may refuse a global hotkey, so this is reported, not checked.
    let status = controller.registerHotKey()
    print("hotkey \(HotKey.optionSpace): \(status)")

    print("self-check ok")
    return 0
}

/// Indexes a temporary folder tree through the app's own core and checks what a
/// Query finds in it. Returns what went wrong, or nil.
@MainActor
func checkFileIndex(_ controller: AppController) -> String? {
    let files = FileManager.default
    let base = files.temporaryDirectory.appendingPathComponent(
        "ferrolight-self-check-\(UUID().uuidString)", isDirectory: true)
    defer { try? files.removeItem(at: base) }
    let tree = base.appendingPathComponent("home", isDirectory: true).path
    let data = base.appendingPathComponent("data", isDirectory: true).path

    let receipt = tree + "/Documents/Taxes/Ferrolight receipt 2024.pdf"
    let taxes = tree + "/Documents/Taxes"
    let dotfile = tree + "/.ferrolightrc"
    let dependency = tree + "/Projects/site/node_modules/left-pad/ferrolight dependency.js"
    let package = tree + "/Applications/Ferrolight Sample.app"
    do {
        for file in [receipt, dotfile, dependency, package + "/Contents/Info.plist"] {
            try files.createDirectory(
                atPath: (file as NSString).deletingLastPathComponent,
                withIntermediateDirectories: true)
            guard files.createFile(atPath: file, contents: Data()) else {
                return "could not create \(file)"
            }
        }
        try files.createDirectory(atPath: data, withIntermediateDirectories: true)
    } catch {
        return "could not create the folder tree to index: \(error)"
    }

    let core = controller.core
    let started = core.indexFolder(tree, dataDirectory: data)
    guard started == .started else { return "indexing \(tree) did not start: \(started)" }
    let deadline = Date().addingTimeInterval(30)
    while core.indexStatus().state != .watching {
        guard Date() < deadline else {
            return "the file index was not watching after 30 s: \(core.indexStatus())"
        }
        Thread.sleep(forTimeInterval: 0.1)
    }
    let status = core.indexStatus()
    print(
        "file index: \(status.files) files, \(status.folders) folders,"
            + " \(status.unreadableFolders) unreadable folders, \(status.state)")

    /// The Result of `query` at `path`, if the model shows one.
    func found(_ query: String, at path: String) -> SearchResult? {
        controller.model.query = query
        return controller.model.results.first { $0.locator == path }
    }

    controller.model.query = "ferrolight receipt"
    guard let first = controller.model.results.first, first.kind == .file,
        first.locator == receipt
    else {
        return "Query \"ferrolight receipt\" should find the receipt file first: "
            + "\(controller.model.results)"
    }
    print("Query \"ferrolight receipt\": first Result \(first.kind.label) \(first.locator)")

    guard found("taxes", at: taxes)?.kind == .folder else {
        return "Query \"taxes\" should find the folder \(taxes)"
    }
    print("Query \"taxes\": Folder \(taxes)")

    guard found("ferrolight dependency", at: dependency) == nil else {
        return "the file inside node_modules was found: \(dependency)"
    }
    print("Query \"ferrolight dependency\": nothing inside node_modules")

    guard found("ferrolightrc", at: dotfile) == nil else {
        return "the dotfile was found by a Query without a leading dot"
    }
    guard found(".ferrolightrc", at: dotfile)?.kind == .file else {
        return "Query \".ferrolightrc\" should find the dotfile \(dotfile)"
    }
    print("Query \".ferrolightrc\": File \(dotfile), not found without the dot")

    guard found("ferrolight sample", at: package)?.kind == .file,
        found("info", at: package + "/Contents/Info.plist") == nil
    else {
        return "the .app package should be one file, with nothing inside it found"
    }
    print("Query \"ferrolight sample\": File \(package), nothing inside it")

    guard core.saveIndex() else { return "the file index could not be saved" }
    let saved = (try? files.contentsOfDirectory(atPath: data)) ?? []
    guard !saved.isEmpty else { return "saving left nothing in \(data)" }
    print("saved file index: \(saved.sorted().joined(separator: ", "))")
    return nil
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
