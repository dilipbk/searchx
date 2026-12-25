import AppKit
import FerrolightKit
import ImageIO
import SwiftUI

// Screenshots of the real panel on screen, its Liquid Glass and all, over a
// bright and busy backdrop: what a person sees over a photo wallpaper. The
// other screenshots are drawn offscreen, where glass shows nothing, so they
// stand a solid background in for it and cannot show whether the rows' text
// can be read over what is behind the panel.
//
// Usage: FerrolightSnapshots --glass <output-directory>
//
// Captured with screencapture, so the runner must let the process record the
// screen; without that, the pictures hold only the desktop.

/// The backdrop's stripes, from left to right and repeated: white, a pale sky,
/// sand, a mid grey, a dark rock and a deep blue, so every row of the panel
/// crosses the lightest and the darkest of a photo.
let backdropStripes: [NSColor] = [
    NSColor(srgbRed: 1, green: 1, blue: 1, alpha: 1),
    NSColor(srgbRed: 0.81, green: 0.89, blue: 0.96, alpha: 1),
    NSColor(srgbRed: 0.91, green: 0.79, blue: 0.63, alpha: 1),
    NSColor(srgbRed: 0.54, green: 0.54, blue: 0.54, alpha: 1),
    NSColor(srgbRed: 0.17, green: 0.16, blue: 0.16, alpha: 1),
    NSColor(srgbRed: 0.10, green: 0.20, blue: 0.40, alpha: 1),
]

/// The width of one stripe, in points.
let backdropStripeWidth: CGFloat = 80

/// Draws the backdrop's stripes over its whole bounds, or one solid colour.
final class BackdropView: NSView {
    /// A wallpaper of one colour in place of the stripes, to measure the glass over.
    var solid: NSColor? {
        didSet { needsDisplay = true }
    }

    override func draw(_ dirtyRect: NSRect) {
        if let solid {
            solid.setFill()
            bounds.fill()
            return
        }
        var x: CGFloat = 0
        var index = 0
        while x < bounds.maxX {
            backdropStripes[index % backdropStripes.count].setFill()
            NSRect(x: x, y: 0, width: backdropStripeWidth, height: bounds.height).fill()
            x += backdropStripeWidth
            index += 1
        }
    }
}

/// A screen state of the panel over the backdrop: a Query, the arrow presses
/// after it, and the sample it searches.
struct GlassState {
    let name: String
    let query: String
    let downPresses: Int
    let sample: Sample
}

let glassStates: [GlassState] = [
    // Files with their paths under them, and the Key Hint on the selected row.
    GlassState(name: "files", query: "notes", downPresses: 0, sample: .files),
    // The placeholder, with nothing typed and nothing learned.
    GlassState(name: "empty", query: "", downPresses: 0, sample: .apps),
    // An answer drawn in the field, with its note, and files below it.
    GlassState(name: "answer", query: "120 + 15%", downPresses: 0, sample: .files),
    // A Scope entered, and one offered, as the screen draws them.
    GlassState(name: "scope-chip", query: "/file notes", downPresses: 0, sample: .files),
    GlassState(name: "scope-offered", query: "app", downPresses: 0, sample: .apps),
    // One of each type of thing people copy, with the real thumbnail of the
    // image file and the real icon of the app.
    GlassState(name: "clipboard-types", query: "/clipboard ", downPresses: 0, sample: .clipboardTypes),
    GlassState(
        name: "clipboard-types-files", query: "/clipboard finder", downPresses: 0,
        sample: .clipboardTypes),
    // What was copied, in the Preview, on real glass: a text with more to read,
    // a colour and an image.
    GlassState(
        name: "preview-copied-text", query: "/clipboard ", downPresses: 0,
        sample: .clipboardPreview),
    GlassState(
        name: "preview-copied-color", query: "/clipboard ", downPresses: 1,
        sample: .clipboardPreview),
    GlassState(
        name: "preview-copied-image", query: "/clipboard ", downPresses: 2,
        sample: .clipboardPreview),
]

/// Shows the real panel over the backdrop in each appearance and captures it
/// from the screen; returns how many pictures failed.
@MainActor
func renderOnGlass(to directory: URL) -> Int {
    let app = NSApplication.shared
    app.setActivationPolicy(.accessory)
    app.finishLaunching()

    let scratch = FileManager.default.temporaryDirectory.appendingPathComponent(
        "ferrolight-glass-\(UUID().uuidString)", isDirectory: true)
    defer { try? FileManager.default.removeItem(at: scratch) }
    let home = scratch.appendingPathComponent("home", isDirectory: true).path
    let data = scratch.appendingPathComponent("data", isDirectory: true).path
    let cores: [Sample: Core]
    do {
        cores = [
            .apps: try appsCore(), .files: try filesCore(home: home, data: data),
            .clipboardTypes: try clipboardTypesCore(data: scratch.appendingPathComponent("clipboard").path),
            .clipboardPreview: try clipboardPreviewCore(
                data: scratch.appendingPathComponent("clipboard-preview").path),
        ]
    } catch {
        print("FAILED glass samples: \(error)")
        return 1
    }

    print("Reduce Transparency: \(Legibility.reducesTransparency() ? "on, so the glass is solid" : "off")")
    guard let screen = NSScreen.main ?? NSScreen.screens.first else {
        print("FAILED glass: no screen")
        return 1
    }
    let backdrop = NSWindow(
        contentRect: screen.frame, styleMask: [.borderless], backing: .buffered, defer: false)
    let backdropView = BackdropView(frame: NSRect(origin: .zero, size: screen.frame.size))
    backdrop.contentView = backdropView
    backdrop.level = .normal
    backdrop.isReleasedWhenClosed = false
    backdrop.orderFrontRegardless()

    var failures = 0
    for (appearanceName, appearance) in [("light", NSAppearance.Name.aqua), ("dark", .darkAqua)] {
        app.appearance = NSAppearance(named: appearance)
        for state in glassStates {
            let file = directory.appendingPathComponent(
                "glass-\(state.name)-\(appearanceName).png")
            guard let core = cores[state.sample] else { continue }
            let model = SearchModel(
                core: core, open: { _ in }, copy: { _ in }, run: { _ in },
                appsToOpen: { _ in sampleOpenWithApps })
            model.query = state.query
            for _ in 0..<state.downPresses { model.selectNext() }
            let icons: IconProvider =
                [.clipboardTypes, .clipboardPreview].contains(state.sample) ? .workspace(clipboardEntries: core) : .placeholder
            let panel = SearchPanel(model: model, icons: icons, home: home)
            panel.show(selectingQuery: false)
            panel.orderFrontRegardless()
            // The glass settles, and the window server composites it.
            RunLoop.main.run(until: Date().addingTimeInterval(1.5))
            if !screenshot(panel.frame.insetBy(dx: -24, dy: -24), to: file) { failures += 1 }
            panel.hide()
            RunLoop.main.run(until: Date().addingTimeInterval(0.2))
        }
        failures += pictureScopeEntered(
            core: cores[.apps], home: home, appearanceName: appearanceName, to: directory)
        // The line that says what was copied, where the panel was: an answer, a path
        // too long for it, and how to paste when Ferrolight may not.
        let line = CopiedLine()
        let place = NSRect(
            x: screen.frame.midX - SearchView.width / 2, y: screen.frame.midY,
            width: SearchView.width, height: 100)
        for (name, words, instruction) in [
            ("answer", "Copied 138", nil),
            (
                "path",
                "Copied /Users/you/Documents/Acme/Contracts/2026/Signed and countersigned/Acme contract, final version.pdf",
                nil
            ),
            ("paste-it-yourself", CopiedLine.pasteItYourself, CopiedLine.howToAllowPasting),
        ] as [(String, String, String?)] {
            let file = directory.appendingPathComponent("glass-copied-\(name)-\(appearanceName).png")
            line.show(words, instruction: instruction, in: place, for: 60)
            RunLoop.main.run(until: Date().addingTimeInterval(1.5))
            if !screenshot(line.window.frame.insetBy(dx: -24, dy: -24), to: file) { failures += 1 }
            line.hide()
        }
    }
    failures += measureGlass(over: backdropView, core: cores[.files], home: home, to: directory)
    backdrop.orderOut(nil)
    return failures
}

/// The real panel entering the clipboard history while it is open, by its
/// shortcut and with Tab: what the empty field says must follow (#235). Returns
/// how many pictures failed.
@MainActor
func pictureScopeEntered(
    core: Core?, home: String, appearanceName: String, to directory: URL
) -> Int {
    guard let core else { return 1 }
    var failures = 0
    let model = SearchModel(core: core, open: { _ in }, copy: { _ in })
    let panel = SearchPanel(model: model, icons: .placeholder, home: home)
    func picture(_ name: String) {
        RunLoop.main.run(until: Date().addingTimeInterval(1))
        let file = directory.appendingPathComponent("glass-entered-\(name)-\(appearanceName).png")
        if !screenshot(panel.frame.insetBy(dx: -24, dy: -24), to: file) { failures += 1 }
    }
    func showEmpty() {
        model.query = ""
        panel.show()
        panel.orderFrontRegardless()
        RunLoop.main.run(until: Date().addingTimeInterval(1))
    }
    showEmpty()
    model.showClipboardHistory()
    picture("by-shortcut")
    panel.hide()

    showEmpty()
    model.edit(fieldText: "clip")
    RunLoop.main.run(until: Date().addingTimeInterval(0.5))
    _ = model.enterScope()
    picture("with-tab")
    panel.hide()
    return failures
}

/// Captures `frame`, in screen points, to `file` with screencapture; false,
/// said why, if it could not.
@MainActor
func screenshot(_ frame: NSRect, to file: URL) -> Bool {
    // screencapture counts from the top of the main screen.
    let top = (NSScreen.screens.first?.frame.maxY ?? frame.maxY) - frame.maxY
    let region = "\(Int(frame.minX)),\(Int(top)),\(Int(frame.width)),\(Int(frame.height))"
    let capture = Process()
    capture.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
    capture.arguments = ["-x", "-R", region, file.path]
    do {
        try capture.run()
        capture.waitUntilExit()
        if capture.terminationStatus == 0, FileManager.default.fileExists(atPath: file.path) {
            print("wrote \(file.path) (region \(region))")
            return true
        }
        print("FAILED \(file.lastPathComponent): screencapture exited \(capture.terminationStatus)")
    } catch {
        print("FAILED \(file.lastPathComponent): \(error)")
    }
    return false
}

/// The wallpapers the glass is measured over (#217): black, a mid grey of
/// L* 50, the worst ground for Ember, and white.
let measuredWallpapers: [(name: String, level: Int)] = [("black", 0), ("mid-grey", 119), ("white", 255)]

/// Measures how much of the wallpaper the Panel's glass lets through, in each
/// appearance, as rule C4 needs (#217): the Panel holding Results is captured
/// over each of `measuredWallpapers`, and its clearest glass found where the
/// captures over black and over white differ most, which text and icons,
/// letting little through, never are. What the clearest glass shows over each
/// wallpaper is written beside the pictures, and printed; returns how many
/// captures failed.
@MainActor
func measureGlass(over backdrop: BackdropView, core: Core?, home: String, to directory: URL) -> Int {
    guard let core else { return 1 }
    var failures = 0
    var lines: [String] = []
    for (appearanceName, appearance) in [("light", NSAppearance.Name.aqua), ("dark", .darkAqua)] {
        NSApplication.shared.appearance = NSAppearance(named: appearance)
        let model = SearchModel(
            core: core, open: { _ in }, copy: { _ in }, run: { _ in },
            appsToOpen: { _ in sampleOpenWithApps })
        model.query = "notes"
        let panel = SearchPanel(model: model, icons: .placeholder, home: home)
        var captures: [Greys] = []
        for wallpaper in measuredWallpapers {
            let level = CGFloat(wallpaper.level) / 255
            backdrop.solid = NSColor(srgbRed: level, green: level, blue: level, alpha: 1)
            panel.show(selectingQuery: false)
            panel.orderFrontRegardless()
            RunLoop.main.run(until: Date().addingTimeInterval(1.5))
            let file = directory.appendingPathComponent("glass-over-\(wallpaper.name)-\(appearanceName).png")
            if screenshot(panel.frame, to: file), let greys = Greys(png: file) {
                captures.append(greys)
            } else {
                failures += 1
            }
            panel.hide()
            RunLoop.main.run(until: Date().addingTimeInterval(0.2))
        }
        backdrop.solid = nil
        guard captures.count == measuredWallpapers.count else { continue }
        lines.append("\(appearanceName): " + glassReading(captures, cornerRadius: SearchView.cornerRadius / panel.frame.width))
    }
    let text = lines.joined(separator: "\n") + "\n"
    print("glass measured over black, mid grey (119) and white:\n" + text, terminator: "")
    do {
        try text.write(to: directory.appendingPathComponent("glass-measurement.txt"), atomically: true, encoding: .utf8)
    } catch {
        failures += 1
        print("FAILED glass-measurement.txt: \(error)")
    }
    return failures
}

/// A picture's pixels as greys from 0 to 255, the mean of red, green and
/// blue in sRGB, top row first.
struct Greys {
    let width: Int
    let height: Int
    let values: [Double]

    init?(png file: URL) {
        guard let source = CGImageSourceCreateWithURL(file as CFURL, nil),
            let image = CGImageSourceCreateImageAtIndex(source, 0, nil),
            let space = CGColorSpace(name: CGColorSpace.sRGB),
            let context = CGContext(
                data: nil, width: image.width, height: image.height, bitsPerComponent: 8,
                bytesPerRow: image.width * 4, space: space,
                bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue),
            let bytes = context.data?.assumingMemoryBound(to: UInt8.self)
        else { return nil }
        context.draw(image, in: CGRect(x: 0, y: 0, width: image.width, height: image.height))
        width = image.width
        height = image.height
        values = (0..<(width * height)).map { pixel in
            (Double(bytes[pixel * 4]) + Double(bytes[pixel * 4 + 1]) + Double(bytes[pixel * 4 + 2])) / 3
        }
    }

    /// Whether pixel `x`, `y` is on the glass: inside the Panel's rounded
    /// outline, `cornerRadius` a fraction of its width, two pixels in.
    func onGlass(_ x: Int, _ y: Int, cornerRadius: Double) -> Bool {
        let inset = 2.0
        let radius = cornerRadius * Double(width)
        let px = Double(x) + 0.5, py = Double(y) + 0.5
        let left = inset, right = Double(width) - inset, top = inset, bottom = Double(height) - inset
        guard px >= left, px <= right, py >= top, py <= bottom else { return false }
        let cx = min(max(px, left + radius), right - radius)
        let cy = min(max(py, top + radius), bottom - radius)
        return (px - cx) * (px - cx) + (py - cy) * (py - cy) <= radius * radius
    }
}

/// What the clearest glass shows over each wallpaper, from captures of the
/// Panel over black, mid grey and white: of the pixels on the glass, those
/// whose captures over black and white differ by at least nine tenths of the
/// most any do. Its edges included, where the glass bends what is behind it.
func glassReading(_ captures: [Greys], cornerRadius: Double) -> String {
    let width = captures.map(\.width).min() ?? 0
    let height = captures.map(\.height).min() ?? 0
    var pixels: [(black: Double, grey: Double, white: Double)] = []
    for y in 0..<height {
        for x in 0..<width where captures[0].onGlass(x, y, cornerRadius: cornerRadius) {
            let at = { (greys: Greys) in greys.values[y * greys.width + x] }
            pixels.append((at(captures[0]), at(captures[1]), at(captures[2])))
        }
    }
    let most = pixels.map { $0.white - $0.black }.max() ?? 0
    let clearest = pixels.filter { $0.white - $0.black >= most * 0.9 }
    func median(_ values: [Double]) -> Int {
        let sorted = values.sorted()
        return sorted.isEmpty ? -1 : Int(sorted[sorted.count / 2].rounded())
    }
    return "the clearest glass (\(clearest.count) of \(pixels.count) pixels) lets through "
        + "\(Int((most / 255 * 100).rounded()))% of the difference between black and white; "
        + "it shows \(median(clearest.map { $0.black })) over black, \(median(clearest.map { $0.grey })) over mid grey (119), "
        + "\(median(clearest.map { $0.white })) over white; "
        + "the commonest glass shows \(median(pixels.map { $0.black })) over black, \(median(pixels.map { $0.grey })) over mid grey, "
        + "\(median(pixels.map { $0.white })) over white"
}

/// The screen states also drawn over `ClearGlassStandIn`.
let clearGlassStates: Set<String> = [
    "empty-query", "files-query-notes", "answer-percentage", "answer-recall",
]

/// What clear glass over the backdrop looks like on a Mac that draws it: the
/// stripes blurred, a fifth darker in dark appearance, as measured on a
/// person's screenshot of the panel over a bright photo, with the veil inside
/// the glass over them. The runners' glass comes out almost solid, so it
/// cannot show this itself.
struct ClearGlassStandIn: View {
    let appearance: NSAppearance

    var body: some View {
        let isDark = appearance.bestMatch(from: [.aqua, .darkAqua]) == .darkAqua
        ZStack {
            HStack(spacing: 0) {
                ForEach(0..<16, id: \.self) { index in
                    Rectangle()
                        .fill(Color(nsColor: backdropStripes[index % backdropStripes.count]))
                        .frame(width: backdropStripeWidth)
                }
            }
            .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .leading)
            .blur(radius: 10, opaque: true)
            if isDark { Color.black.opacity(0.2) }
            if let veil = Legibility.veilColor(for: appearance) { Color(nsColor: veil) }
        }
        .clipShape(RoundedRectangle(cornerRadius: SearchView.cornerRadius, style: .continuous))
    }
}
