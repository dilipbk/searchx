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

/// The sample files and folders, as paths inside a made-up home folder, with how
/// many days ago each last changed; a path that ends in "/" is a folder. They are
/// written to a temporary folder and indexed by a real core, so their rows are
/// genuine Results too, ranked by the core.
let sampleFiles: [(path: String, daysAgo: Double)] = [
    ("Notes/", 2),
    ("Notes/Groceries.txt", 2),
    ("Documents/Notes.txt", 1),
    ("Documents/Work/Meeting notes.md", 4),
    ("Documents/Work/Offsite 2025/Notes from the offsite.pdf", 9),
    ("Documents/Quotes/Quote 120 + 15% margin.pdf", 5),
    ("Downloads/120 + 15% tip.txt", 6),
    (
        "Documents/Clients/Northwind Traders/2025/Quarterly Business Reviews/"
            + "Q3 Final Deliverables/Drafts/Northwind Traders quarterly business review"
            + " presentation with appendix, speaker comments and revised forecasts v12 final.pdf",
        3
    ),
]

/// Each screen state, named for its file: a Query typed, the arrow presses after
/// it, and whether the sample files are indexed beside the sample apps.
typealias SnapshotState = (name: String, query: String, downPresses: Int, files: Bool)

let states: [SnapshotState] = [
    ("empty-query", "", 0, false),
    ("query-saf", "saf", 0, false),
    ("query-saf-second-selected", "saf", 1, false),
    ("no-matches", "zqxw", 0, false),
    ("long-name", "micro", 0, false),
    ("many-results", "a", 0, false),
    ("files-query-notes", "notes", 0, true),
    ("files-query-notes-file-selected", "notes", 2, true),
    ("files-long-name", "quarterly", 0, true),
    ("answer-percentage", "120 + 15%", 0, true),
    ("answer-time-zone", "3pm PST in Kathmandu", 0, true),
    ("answer-currency", "100 usd to eur", 0, true),
    ("answer-currency-npr", "100 usd to npr", 0, true),
    ("answer-recall", "=", 0, true),
]

/// The calculations recorded before the screenshots, oldest first, as if their
/// answers had been copied with Return, so "=" recalls them newest first.
let recordedCalculations = ["120 + 15%", "15% of 80", "100 usd to eur"]

/// A response saved from the exchange-rate source on 3 December 2026, every
/// currency's rate against the euro: the fixture the core's own tests use, read
/// from this checkout.
func sampleExchangeRates() throws -> Data {
    let fixture = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent()  // FerrolightSnapshots
        .deletingLastPathComponent()  // Sources
        .deletingLastPathComponent()  // macos
        .deletingLastPathComponent()  // the repository
        .appendingPathComponent("crates/ferrolight-answers/tests/fixtures")
        .appendingPathComponent("frankfurter-eur-2026-12-03.json")
    return try Data(contentsOf: fixture)
}

/// A core holding the sample apps.
@MainActor
func appsCore() throws -> Core {
    guard let core = Core() else { throw SnapshotError.render("could not create the core") }
    core.replaceItems(
        kind: .app,
        items: sampleApps.map { Item(name: $0, locator: "/Applications/\($0).app") })
    return core
}

/// Writes the sample files into `home`, the made-up home folder, and returns a
/// core holding the sample apps and indexing that folder, once its index is
/// watching, with the saved exchange rates and a few recorded calculations kept
/// in `data`.
@MainActor
func filesCore(home: String, data: String) throws -> Core {
    let files = FileManager.default
    for (path, _) in sampleFiles {
        let full = home + "/" + path
        if path.hasSuffix("/") {
            try files.createDirectory(atPath: full, withIntermediateDirectories: true)
        } else {
            try files.createDirectory(
                atPath: (full as NSString).deletingLastPathComponent,
                withIntermediateDirectories: true)
            guard files.createFile(atPath: full, contents: Data()) else {
                throw SnapshotError.render("could not create \(full)")
            }
        }
    }
    // Dated once everything exists: adding an entry to a folder changes its date.
    for (path, daysAgo) in sampleFiles {
        try files.setAttributes(
            [.modificationDate: Date().addingTimeInterval(-daysAgo * 86_400)],
            ofItemAtPath: home + "/" + path)
    }
    let core = try appsCore()
    let started = core.indexFolder(home, dataDirectory: nil)
    guard started == .started else {
        throw SnapshotError.render("indexing the sample files did not start: \(started)")
    }
    let deadline = Date().addingTimeInterval(30)
    while core.indexStatus().state != .watching {
        guard Date() < deadline else {
            throw SnapshotError.render("the sample files were not indexed after 30 s")
        }
        Thread.sleep(forTimeInterval: 0.05)
    }
    guard core.setDataDirectory(data) else {
        throw SnapshotError.render("the core refused the data directory \(data)")
    }
    let rates = try sampleExchangeRates()
    guard core.acceptExchangeRates(rates) else {
        throw SnapshotError.render("the core refused the saved exchange rates")
    }
    let recorder = SearchModel(core: core, open: { _ in }, copy: { _ in })
    for query in recordedCalculations {
        recorder.query = query
        guard recorder.selectedResult?.kind == .answer else {
            throw SnapshotError.render("\(query) has no answer to record")
        }
        recorder.openSelection()
    }
    return core
}

@MainActor
func model(for state: SnapshotState, apps: Core, files: Core) -> SearchModel {
    let model = SearchModel(core: state.files ? files : apps, open: { _ in }, copy: { _ in })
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

    let scratch = FileManager.default.temporaryDirectory.appendingPathComponent(
        "ferrolight-snapshots-\(UUID().uuidString)", isDirectory: true)
    defer { try? FileManager.default.removeItem(at: scratch) }
    let home = scratch.appendingPathComponent("home", isDirectory: true).path
    let data = scratch.appendingPathComponent("data", isDirectory: true).path
    let apps = try appsCore()
    let files = try filesCore(home: home, data: data)

    var failures = 0
    for state in states {
        for appearance in appearances {
            let file = directory.appendingPathComponent(
                "search-\(state.name)-\(appearance.name).png")
            do {
                let view = SearchView(
                    model: model(for: state, apps: apps, files: files), icons: .placeholder,
                    home: home)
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
