// Renders each screen state of the search window to PNG files, offscreen, in light
// and dark appearance, so they can be looked at without a Mac.
//
// Usage: FerrolightSnapshots <output-directory>

import AppKit
import FerrolightKit
import SwiftUI

let scale: CGFloat = 2

/// The names of the sample apps the screenshots search, given to a real core so
/// every row is a genuine Result in ranked order.
let sampleApps = [
    "Safari", "Safari Technology Preview", "Notes", "Visual Studio Code", "Terminal",
    "System Settings", "Calendar", "Calculator", "Activity Monitor", "App Store", "Preview",
    "Photo Booth", "Font Book", "Mail", "Maps", "Messages", "Music", "Podcasts", "Pages",
    "Microsoft Word", "Microsoft Excel",
    "Microsoft Remote Desktop Connection Assistant for Enterprise Deployments and Shared Workstations",
]

/// Each screen state, named for its file: a Query typed and the arrow presses after it.
let states: [(name: String, query: String, downPresses: Int)] = [
    ("empty-query", "", 0),
    ("query-saf", "saf", 0),
    ("query-saf-second-selected", "saf", 1),
    ("no-matches", "zqxw", 0),
    ("long-name", "micro", 0),
    ("many-results", "a", 0),
]

@MainActor
func model(for state: (name: String, query: String, downPresses: Int)) throws -> SearchModel {
    guard let core = Core() else { throw SnapshotError.render("could not create the core") }
    core.replaceItems(
        kind: .app,
        items: sampleApps.map { Item(name: $0, locator: "/Applications/\($0).app") })
    let model = SearchModel(core: core, open: { _ in })
    model.query = state.query
    for _ in 0..<state.downPresses { model.selectNext() }
    return model
}

let appearances: [(name: String, appearance: NSAppearance.Name)] = [
    ("light", .aqua),
    ("dark", .darkAqua),
]

enum SnapshotError: Error, CustomStringConvertible {
    case usage
    case render(String)

    var description: String {
        switch self {
        case .usage: return "usage: FerrolightSnapshots <output-directory>"
        case .render(let message): return message
        }
    }
}

/// Draws `view` through AppKit, hosted in a window that is never shown, at `scale`.
///
/// Going through NSHostingView, as the app does, rather than SwiftUI's ImageRenderer
/// means controls backed by AppKit, such as an editable text field, are drawn too.
@MainActor
func render(_ view: SearchView, appearance: NSAppearance.Name) throws -> NSBitmapImageRep {
    guard let nsAppearance = NSAppearance(named: appearance) else {
        throw SnapshotError.render("no appearance named \(appearance.rawValue)")
    }
    let hosting = NSHostingView(rootView: view)
    hosting.appearance = nsAppearance
    let size = hosting.fittingSize
    guard size.width > 0, size.height > 0 else {
        throw SnapshotError.render("view has no size")
    }
    hosting.frame = NSRect(origin: .zero, size: size)

    // An offscreen window gives the view an appearance and a backing to lay out in;
    // it is never ordered onto the screen.
    let window = NSWindow(
        contentRect: hosting.frame, styleMask: [.borderless], backing: .buffered, defer: false)
    window.appearance = nsAppearance
    window.isOpaque = false
    window.backgroundColor = .clear
    window.contentView = hosting
    hosting.layoutSubtreeIfNeeded()
    // Let SwiftUI finish its first update before drawing.
    RunLoop.main.run(until: Date().addingTimeInterval(0.2))
    hosting.layoutSubtreeIfNeeded()

    guard
        let bitmap = NSBitmapImageRep(
            bitmapDataPlanes: nil,
            pixelsWide: Int(size.width * scale),
            pixelsHigh: Int(size.height * scale),
            bitsPerSample: 8,
            samplesPerPixel: 4,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: .deviceRGB,
            bytesPerRow: 0,
            bitsPerPixel: 0)
    else {
        throw SnapshotError.render("could not allocate a bitmap")
    }
    bitmap.size = size
    nsAppearance.performAsCurrentDrawingAppearance {
        hosting.cacheDisplay(in: hosting.bounds, to: bitmap)
    }
    try checkNotBlank(bitmap)
    return bitmap
}

/// Fails if the inside of the image holds only a few colours, which means no text
/// was drawn. The edges are left out, because rounded corners alone add colours.
func checkNotBlank(_ bitmap: NSBitmapImageRep) throws {
    var colours = Set<UInt32>()
    let inset = Int(24 * scale)
    guard bitmap.pixelsWide > 2 * inset, bitmap.pixelsHigh > 2 * inset else {
        throw SnapshotError.render("rendered image is too small")
    }
    for y in inset..<(bitmap.pixelsHigh - inset) {
        for x in inset..<(bitmap.pixelsWide - inset) {
            var pixel = [Int](repeating: 0, count: 4)
            bitmap.getPixel(&pixel, atX: x, y: y)
            let packed = pixel.reduce(UInt32(0)) { ($0 << 8) | UInt32($1 & 0xff) }
            colours.insert(packed)
            if colours.count > 16 { return }
        }
    }
    throw SnapshotError.render("rendered image is blank (\(colours.count) colours)")
}

@MainActor
func run() throws {
    let arguments = CommandLine.arguments
    guard arguments.count == 2 else { throw SnapshotError.usage }
    let directory = URL(fileURLWithPath: arguments[1], isDirectory: true)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)

    let app = NSApplication.shared
    app.setActivationPolicy(.prohibited)

    var failures = 0
    for state in states {
        for appearance in appearances {
            let file = directory.appendingPathComponent(
                "search-\(state.name)-\(appearance.name).png")
            do {
                let view = SearchView(model: try model(for: state), icons: .placeholder)
                let bitmap = try render(view, appearance: appearance.appearance)
                guard let png = bitmap.representation(using: .png, properties: [:]) else {
                    throw SnapshotError.render("could not encode PNG")
                }
                try png.write(to: file)
                print("wrote \(file.path) (\(bitmap.pixelsWide)x\(bitmap.pixelsHigh))")
            } catch {
                failures += 1
                print("FAILED \(file.lastPathComponent): \(error)")
            }
        }
    }
    if failures > 0 { throw SnapshotError.render("\(failures) snapshots failed") }
}

MainActor.assumeIsolated {
    do {
        try run()
    } catch {
        FileHandle.standardError.write(Data("FerrolightSnapshots: \(error)\n".utf8))
        exit(1)
    }
}
