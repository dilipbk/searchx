import AppKit
import FerrolightKit

// Screenshots of the brand marks (issue #153): the bundled app's icon as macOS
// draws it, at 16, 32, 128 and 512 pixels; the menu-bar glyph in a light and a
// dark menu bar; and the wordmark on light and dark.
//
// Usage: FerrolightSnapshots --brand <Ferrolight.app> <output-directory> <light|dark>
//
// macOS picks an app icon's appearance from the system's icon style, not from
// the drawing appearance, so the icon is rendered once per run, named for the
// appearance the run was started in: CI switches the style between two runs.

/// The brand folder of this checkout.
func brandFolder() -> URL {
    URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent()  // FerrolightSnapshots
        .deletingLastPathComponent()  // Sources
        .deletingLastPathComponent()  // macos
        .deletingLastPathComponent()  // the repository
        .appendingPathComponent("brand")
}

/// The app icon's preview for `appearance`, as this tool has no icon of its own.
func brandIcon(_ appearance: NSAppearance.Name) throws -> NSImage {
    let name = appearance == .darkAqua ? "dark" : "light"
    let file = brandFolder().appendingPathComponent("icon/ferrolight-icon-\(name).svg")
    guard let icon = NSImage(contentsOf: file) else {
        throw SnapshotError.render("could not read \(file.path)")
    }
    return icon
}

/// Draws into a bitmap `width` × `height` points at `pixelsPerPoint`, in `appearance`.
@MainActor
func drawBitmap(
    width: CGFloat, height: CGFloat, pixelsPerPoint: CGFloat, appearance: NSAppearance.Name,
    _ draw: (NSRect) -> Void
) throws -> NSBitmapImageRep {
    guard let nsAppearance = NSAppearance(named: appearance),
        let rep = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: Int(width * pixelsPerPoint),
            pixelsHigh: Int(height * pixelsPerPoint), bitsPerSample: 8, samplesPerPixel: 4,
            hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB, bytesPerRow: 0,
            bitsPerPixel: 0)
    else { throw SnapshotError.render("could not make a bitmap") }
    rep.size = NSSize(width: width, height: height)
    NSGraphicsContext.saveGraphicsState()
    defer { NSGraphicsContext.restoreGraphicsState() }
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: rep)
    nsAppearance.performAsCurrentDrawingAppearance {
        draw(NSRect(x: 0, y: 0, width: width, height: height))
    }
    return rep
}

func writePNG(_ rep: NSBitmapImageRep, to file: URL) throws {
    guard let png = rep.representation(using: .png, properties: [:]) else {
        throw SnapshotError.render("could not encode PNG")
    }
    try png.write(to: file)
    print("wrote \(file.path) (\(rep.pixelsWide)x\(rep.pixelsHigh))")
}

/// A template image filled with `colour`, as the menu bar tints one.
func tinted(_ image: NSImage, _ colour: NSColor) -> NSImage {
    let copy = NSImage(size: image.size, flipped: false) { rect in
        image.draw(in: rect)
        colour.set()
        rect.fill(using: .sourceAtop)
        return true
    }
    return copy
}

/// Fails if the image holds only a few colours, which means nothing was drawn.
func checkHasDrawing(_ bitmap: NSBitmapImageRep) throws {
    var colours = Set<UInt32>()
    for y in 0..<bitmap.pixelsHigh {
        for x in 0..<bitmap.pixelsWide {
            var pixel = [Int](repeating: 0, count: 4)
            bitmap.getPixel(&pixel, atX: x, y: y)
            colours.insert(pixel.reduce(UInt32(0)) { ($0 << 8) | UInt32($1 & 0xff) })
            if colours.count > 8 { return }
        }
    }
    throw SnapshotError.render("rendered image is blank (\(colours.count) colours)")
}

/// Renders the brand screenshots; returns how many failed.
@MainActor
func renderBrand(app: URL, to directory: URL, iconAppearance: String) -> Int {
    var failures = 0
    func attempt(_ name: String, _ body: () throws -> Void) {
        do { try body() } catch {
            failures += 1
            print("FAILED \(name): \(error)")
        }
    }
    let backgrounds: [String: NSColor] = [
        "light": NSColor(white: 0.93, alpha: 1), "dark": NSColor(white: 0.12, alpha: 1),
    ]

    // The app icon, as macOS draws it from the bundled .icon, one pixel per point.
    let icon = NSWorkspace.shared.icon(forFile: app.path)
    attempt("the app's own icon") {
        // macOS falls back to the generic app icon when a bundle's icon is missing.
        let generic = NSWorkspace.shared.icon(for: .applicationBundle)
        @MainActor func pixels(_ image: NSImage) throws -> Data? {
            try drawBitmap(width: 128, height: 128, pixelsPerPoint: 1, appearance: .aqua) { rect in
                image.draw(in: rect)
            }.tiffRepresentation
        }
        if try pixels(icon) == pixels(generic) {
            throw SnapshotError.render("\(app.path) shows the generic app icon")
        }
    }
    for appearance in appearances where appearance.name == iconAppearance {
        attempt("the \(appearance.name) icon's tile") {
            // The tile, inside the glass rim, is near-white in light and near-black in dark.
            let rep = try drawBitmap(
                width: 128, height: 128, pixelsPerPoint: 1, appearance: appearance.appearance
            ) { rect in icon.draw(in: rect) }
            guard let colour = rep.colorAt(x: 24, y: 64)?.usingColorSpace(.deviceRGB) else {
                throw SnapshotError.render("could not read the icon's tile")
            }
            let brightness = colour.brightnessComponent
            if appearance.name == "dark" ? brightness > 0.3 : brightness < 0.7 {
                throw SnapshotError.render(
                    "the \(appearance.name) icon's tile has brightness \(brightness)")
            }
        }
        for side in [16, 32, 128, 512] {
            let name = "brand-icon-\(side)px-\(appearance.name).png"
            attempt(name) {
                let pad = CGFloat(max(4, side / 8))
                let box = CGFloat(side) + 2 * pad
                let rep = try drawBitmap(
                    width: box, height: box, pixelsPerPoint: 1, appearance: appearance.appearance
                ) { rect in
                    backgrounds[appearance.name]!.setFill()
                    rect.fill()
                    icon.draw(in: NSRect(x: pad, y: pad, width: CGFloat(side), height: CGFloat(side)))
                }
                try checkHasDrawing(rep)
                try writePNG(rep, to: directory.appendingPathComponent(name))
            }
        }
    }

    // The glyph in a menu bar, beside the clock and two system symbols, at 2x.
    let bars: [(name: String, appearance: NSAppearance.Name, bar: NSColor, ink: NSColor)] = [
        ("light", .aqua, NSColor(white: 0.96, alpha: 1), NSColor(white: 0, alpha: 0.85)),
        ("dark", .darkAqua, NSColor(white: 0.16, alpha: 1), NSColor(white: 1, alpha: 0.9)),
    ]
    for bar in bars {
        let name = "brand-glyph-menu-bar-\(bar.name).png"
        attempt(name) {
            let rep = try drawBitmap(
                width: 260, height: 24, pixelsPerPoint: 2, appearance: bar.appearance
            ) { rect in
                bar.bar.setFill()
                rect.fill()
                var x: CGFloat = 12
                tinted(MenuBarGlyph.image(), bar.ink).draw(
                    in: NSRect(x: x, y: 3, width: 18, height: 18))
                x += 30
                for symbol in ["wifi", "battery.75percent"] {
                    let config = NSImage.SymbolConfiguration(pointSize: 13, weight: .regular)
                    if let image = NSImage(systemSymbolName: symbol, accessibilityDescription: nil)?
                        .withSymbolConfiguration(config)
                    {
                        let size = image.size
                        tinted(image, bar.ink).draw(
                            in: NSRect(
                                x: x, y: (24 - size.height) / 2, width: size.width,
                                height: size.height))
                        x += size.width + 14
                    }
                }
                let clock = NSAttributedString(
                    string: "Tue 15 Dec  9:41",
                    attributes: [
                        .font: NSFont.menuBarFont(ofSize: 0), .foregroundColor: bar.ink,
                    ])
                clock.draw(at: NSPoint(x: x, y: (24 - clock.size().height) / 2))
            }
            try writePNG(rep, to: directory.appendingPathComponent(name))
        }
    }

    // The wordmark, from its vector file, on light and dark.
    let wordmarkFile = brandFolder().appendingPathComponent("wordmark/ferrolight-wordmark.svg")
    for appearance in appearances {
        let name = "brand-wordmark-\(appearance.name).png"
        attempt(name) {
            guard let wordmark = NSImage(contentsOf: wordmarkFile), wordmark.size.width > 0 else {
                throw SnapshotError.render("could not read \(wordmarkFile.path)")
            }
            let width: CGFloat = 480
            let height = width * wordmark.size.height / wordmark.size.width
            let pad: CGFloat = 32
            let rep = try drawBitmap(
                width: width + 2 * pad, height: height + 2 * pad, pixelsPerPoint: 2,
                appearance: appearance.appearance
            ) { rect in
                (appearance.name == "light" ? NSColor.white : NSColor(white: 0.07, alpha: 1))
                    .setFill()
                rect.fill()
                wordmark.draw(in: NSRect(x: pad, y: pad, width: width, height: height))
            }
            try checkHasDrawing(rep)
            try writePNG(rep, to: directory.appendingPathComponent(name))
        }
    }
    return failures
}
