import AppKit
import FerrolightKit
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

/// Draws the backdrop's stripes over its whole bounds.
final class BackdropView: NSView {
    override func draw(_ dirtyRect: NSRect) {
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
    // A Scope's chip as the screen draws it, beside its offscreen rendering.
    GlassState(name: "scope-chip", query: "/file notes", downPresses: 0, sample: .files),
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
        cores = [.apps: try appsCore(), .files: try filesCore(home: home, data: data)]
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
    backdrop.contentView = BackdropView(frame: NSRect(origin: .zero, size: screen.frame.size))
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
            let panel = SearchPanel(model: model, icons: .placeholder, home: home)
            panel.show(selectingQuery: false)
            panel.orderFrontRegardless()
            // The glass settles, and the window server composites it.
            RunLoop.main.run(until: Date().addingTimeInterval(1.5))
            let margin: CGFloat = 24
            let frame = panel.frame.insetBy(dx: -margin, dy: -margin)
            // screencapture counts from the top of the main screen.
            let top = (NSScreen.screens.first?.frame.maxY ?? screen.frame.maxY) - frame.maxY
            let region = "\(Int(frame.minX)),\(Int(top)),\(Int(frame.width)),\(Int(frame.height))"
            let capture = Process()
            capture.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
            capture.arguments = ["-x", "-R", region, file.path]
            do {
                try capture.run()
                capture.waitUntilExit()
                if capture.terminationStatus == 0,
                    FileManager.default.fileExists(atPath: file.path)
                {
                    print("wrote \(file.path) (region \(region))")
                } else {
                    failures += 1
                    print("FAILED \(file.lastPathComponent): screencapture exited \(capture.terminationStatus)")
                }
            } catch {
                failures += 1
                print("FAILED \(file.lastPathComponent): \(error)")
            }
            panel.hide()
            RunLoop.main.run(until: Date().addingTimeInterval(0.2))
        }
    }
    backdrop.orderOut(nil)
    return failures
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
