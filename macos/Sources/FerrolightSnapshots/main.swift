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

/// What a screen state searches: the sample apps alone, with no calculation
/// recorded; the sample apps and files, with the saved exchange rates and a few
/// recorded calculations; or the sample apps with exchange rates of which one
/// is old.
enum Sample {
    case apps
    case files
    case oldRates
}

/// Each screen state, named for its file: a Query typed, the arrow presses after
/// it, and what is searched.
typealias SnapshotState = (name: String, query: String, downPresses: Int, sample: Sample)

let states: [SnapshotState] = [
    ("empty-query", "", 0, .apps),
    ("query-saf", "saf", 0, .apps),
    ("query-saf-second-selected", "saf", 1, .apps),
    ("no-matches", "zqxw", 0, .apps),
    ("long-name", "micro", 0, .apps),
    ("many-results", "a", 0, .apps),
    ("files-query-notes", "notes", 0, .files),
    ("files-query-notes-file-selected", "notes", 2, .files),
    ("files-long-name", "quarterly", 0, .files),
    // An answer that fits is drawn in the field, with any files below it.
    ("answer-percentage", "120 + 15%", 0, .files),
    ("answer-percentage-file-selected", "120 + 15%", 1, .files),
    ("answer-time-zone", "3pm PST in Kathmandu", 0, .files),
    ("answer-currency", "100 usd to eur", 0, .files),
    ("answer-currency-npr", "100 usd to npr", 0, .files),
    ("answer-currency-name", "100 usd to nrs", 0, .files),
    // At most two decimal places.
    ("answer-third", "1/3", 0, .files),
    ("answer-temperature", "100 f to c", 0, .files),
    // An answer that does not fit, or warns of an old rate, stays a row.
    ("answer-long", "5 kilometres per hour to metres per second", 0, .files),
    ("answer-currency-old-rate", "100 usd to npr", 0, .oldRates),
    // The calculation history, and what "=" says while it is empty.
    ("answer-recall", "=", 0, .files),
    ("answer-recall-empty", "=", 0, .apps),
]

/// A response from the exchange-rate source with the Nepalese rupee's rate
/// dated more than a week before the US dollar's, so converting between them
/// warns that a rate is old.
let oldExchangeRates = Data(
    #"""
    [{"date":"2026-12-03","base":"EUR","quote":"USD","rate":1.0885},
    {"date":"2026-11-25","base":"EUR","quote":"NPR","rate":160.0}]
    """#.utf8)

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

/// A core holding the sample apps, with exchange rates of which one is old,
/// kept in `data`.
@MainActor
func oldRatesCore(data: String) throws -> Core {
    let core = try appsCore()
    guard core.setDataDirectory(data) else {
        throw SnapshotError.render("the core refused the data directory \(data)")
    }
    guard core.acceptExchangeRates(oldExchangeRates) else {
        throw SnapshotError.render("the core refused the old exchange rates")
    }
    return core
}

/// The cores the screen states search, one for each sample.
struct SampleCores {
    let apps: Core
    let files: Core
    let oldRates: Core

    func core(for sample: Sample) -> Core {
        switch sample {
        case .apps: return apps
        case .files: return files
        case .oldRates: return oldRates
        }
    }
}

@MainActor
func model(for state: SnapshotState, cores: SampleCores) -> SearchModel {
    let model = SearchModel(core: cores.core(for: state.sample), open: { _ in }, copy: { _ in })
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
    editQuery(in: hosting, window: window)
    RunLoop.main.run(until: Date().addingTimeInterval(0.05))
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

/// Makes the Query field the window's first responder with the caret after the
/// Query, as in the app, where the field is being edited whenever the panel is
/// open: the field editor then draws the Query, and the field draws an answer
/// after it from where the field editor put the Query. The window is never key,
/// so no caret is drawn.
@MainActor
func editQuery(in view: NSView, window: NSWindow) {
    guard let field = queryField(in: view), window.makeFirstResponder(field),
        let editor = field.currentEditor()
    else {
        print("note: the Query field could not be edited; it is drawn by its cell")
        return
    }
    editor.selectedRange = NSRange(location: (editor.string as NSString).length, length: 0)
}

@MainActor
func queryField(in view: NSView) -> QueryTextField? {
    if let field = view as? QueryTextField { return field }
    for subview in view.subviews {
        if let field = queryField(in: subview) { return field }
    }
    return nil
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
    let oldRatesData = scratch.appendingPathComponent("data-old-rates", isDirectory: true).path
    let cores = try SampleCores(
        apps: appsCore(), files: filesCore(home: home, data: data),
        oldRates: oldRatesCore(data: oldRatesData))

    var failures = 0
    for state in states {
        for appearance in appearances {
            let file = directory.appendingPathComponent(
                "search-\(state.name)-\(appearance.name).png")
            do {
                let view = SearchView(
                    model: model(for: state, cores: cores), icons: .placeholder, home: home)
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
