import AppKit
import FerrolightKit

/// Renders each alert a launch can show before anything else: the offer to
/// move to Applications, with and without a Ferrolight already there, why a
/// move failed, and another copy that would not quit. The offers are made by
/// the app's own code over folders in `scratch`. Returns how many failed.
@MainActor
func renderLaunchAlerts(to directory: URL, scratch: URL) -> Int {
    var failures = 0
    for appearance in appearances {
        do {
            for (name, alert) in try launchAlerts(scratch: scratch) {
                let file = directory.appendingPathComponent("launch-\(name)-\(appearance.name).png")
                try renderAlert(alert, appearance: appearance.appearance).write(to: file)
                print("wrote \(file.path)")
            }
        } catch {
            failures += 1
            print("FAILED launch alerts, \(appearance.name): \(error)")
        }
    }
    return failures
}

@MainActor
private func launchAlerts(scratch: URL) throws -> [(String, NSAlert)] {
    let files = FileManager.default
    let root = scratch.appendingPathComponent("launch-\(UUID().uuidString)", isDirectory: true)
    let download = root.appendingPathComponent("Downloads/Ferrolight.app", isDirectory: true)
    let empty = root.appendingPathComponent("empty/Applications", isDirectory: true)
    let used = root.appendingPathComponent("used/Applications", isDirectory: true)
    let old = used.appendingPathComponent("Ferrolight.app/Contents", isDirectory: true)
    for folder in [download, empty, old] {
        try files.createDirectory(at: folder, withIntermediateDirectories: true)
    }
    let plist = [
        "CFBundleIdentifier": "io.github.dilipbk.ferrolight", "CFBundleShortVersionString": "1.3.1",
    ]
    try PropertyListSerialization.data(fromPropertyList: plist, format: .xml, options: 0)
        .write(to: old.appendingPathComponent("Info.plist"))
    func offer(_ folder: URL) throws -> NSAlert {
        guard
            let move = MoveToApplications(
                running: download, keptAt: download, version: "1.4.0", folders: [folder])
        else { throw SnapshotError.render("no move was offered") }
        return move.offerAlert
    }
    let refused = CocoaError(
        .fileWriteNoPermission,
        userInfo: [NSUnderlyingErrorKey: NSError(domain: NSPOSIXErrorDomain, code: Int(EPERM))])
    return [
        ("move", try offer(empty)),
        ("move-replacing", try offer(used)),
        ("move-failed", MoveToApplications.failureAlert(CocoaError(.fileWriteOutOfSpace))),
        ("move-refused", MoveToApplications.failureAlert(refused)),
        ("still-running", OtherCopies.stillRunningAlert()),
    ]
}

/// Draws the alert's window, which is never shown, over the colour of a window.
@MainActor
private func renderAlert(_ alert: NSAlert, appearance: NSAppearance.Name) throws -> Data {
    guard let appearance = NSAppearance(named: appearance) else {
        throw SnapshotError.render("no such appearance")
    }
    alert.window.appearance = appearance
    alert.layout()
    guard let view = alert.window.contentView else { throw SnapshotError.render("no alert") }
    view.layoutSubtreeIfNeeded()
    RunLoop.main.run(until: Date().addingTimeInterval(0.1))
    guard let drawn = view.bitmapImageRepForCachingDisplay(in: view.bounds),
        let picture = view.bitmapImageRepForCachingDisplay(in: view.bounds)
    else { throw SnapshotError.render("could not allocate a bitmap") }
    view.cacheDisplay(in: view.bounds, to: drawn)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: picture)
    appearance.performAsCurrentDrawingAppearance {
        NSColor(cgColor: NSColor.windowBackgroundColor.cgColor)?.setFill()
        view.bounds.fill()
    }
    drawn.draw(
        in: view.bounds, from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: false,
        hints: nil)
    NSGraphicsContext.restoreGraphicsState()
    guard let png = picture.representation(using: .png, properties: [:]) else {
        throw SnapshotError.render("could not encode PNG")
    }
    return png
}
