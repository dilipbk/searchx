#!/usr/bin/env python3
"""Draws Ferrolight's brand marks as SVG: the F mark, the menu-bar glyph and the wordmark.

The geometry lives here so that every file is made from one source; a designer
may also edit the SVGs directly. Run from the repository root:

    python3 brand/tools/draw.py

The wordmark needs fontTools and Inter Display Black (SIL Open Font Licence),
whose outlines are converted to paths so the SVG needs no font.
"""
import math
import os
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

EMBER = "#D9481F"
MOLTEN = "#F5A524"
NEAR_BLACK = "#121012"
NEAR_WHITE = "#F7F5F2"

# --- The F, drawn upright in a 100-unit grid, then slanted -------------------
# Two stacked strokes, each a bar with a stem below its left end, and the
# Molten parallelogram where the top stroke's stem would continue.
STEM = 24   # stem width
BAR = 24    # bar thickness
GAP = 8     # every gap between pieces
SLANT = math.tan(math.radians(24))

TOP = [  # (x, y, corner radius), clockwise, y down
    (0, 0, 5), (88, 0, 4), (88, BAR, 10), (STEM, BAR, 7), (STEM, 56, 4), (0, 56, 4)]
MID_Y = 44
MIDDLE = [
    (STEM + GAP, MID_Y, 4), (80, MID_Y, 4), (80, MID_Y + BAR, 10),
    (2 * STEM + GAP, MID_Y + BAR, 7), (2 * STEM + GAP, 100, 4), (STEM + GAP, 100, 4)]
ACCENT = [(0, 56 + GAP, 4), (STEM, 56 + GAP, 4), (STEM, 100, 4), (0, 100, 4)]


def rounded(points):
    """A closed polygon with rounded corners, as a list of path commands in grid units."""
    n = len(points)
    cmds = []
    k = 0.5523  # cubic approximation of a quarter circle
    for i in range(n):
        x0, y0, _ = points[i - 1]
        x1, y1, r = points[i]
        x2, y2, _ = points[(i + 1) % n]
        d0 = math.hypot(x1 - x0, y1 - y0)
        d2 = math.hypot(x2 - x1, y2 - y1)
        r = min(r, d0 / 2, d2 / 2)
        ax, ay = x1 + (x0 - x1) / d0 * r, y1 + (y0 - y1) / d0 * r
        bx, by = x1 + (x2 - x1) / d2 * r, y1 + (y2 - y1) / d2 * r
        cmds.append(("M" if i == 0 else "L", [(ax, ay)]))
        c1 = (ax + (x1 - ax) * k, ay + (y1 - ay) * k)
        c2 = (bx + (x1 - bx) * k, by + (y1 - by) * k)
        cmds.append(("C", [c1, c2, (bx, by)]))
    cmds.append(("Z", []))
    return cmds


def path_d(cmds, transform):
    out = []
    for op, pts in cmds:
        coords = " ".join(f"{x:.2f} {y:.2f}" for x, y in (transform(*p) for p in pts))
        out.append(f"{op}{coords}" if coords else op)
    return " ".join(out)


def slant(x, y):
    return x + SLANT * (100 - y), y


# Bounds of the slanted F in grid units.
F_WIDTH = 88 + SLANT * 100
F_HEIGHT = 100


def placer(size, width_fraction, dx=0.0, dy=0.0):
    """Maps grid units to a size × size canvas, the F centred and width_fraction of it wide."""
    s = size * width_fraction / F_WIDTH
    ox = (size - F_WIDTH * s) / 2 + dx * size
    oy = (size - F_HEIGHT * s) / 2 + dy * size

    def t(x, y):
        sx, sy = slant(x, y)
        return ox + sx * s, oy + sy * s
    return t


def f_paths(t):
    return (path_d(rounded(TOP), t) + " " + path_d(rounded(MIDDLE), t),
            path_d(rounded(ACCENT), t))


def heat_gradient(gid, t):
    # Ember at the F's lower left, Molten at its upper right.
    x1, y1 = t(0, 100)
    x2, y2 = t(88, 0)
    return (f'<linearGradient id="{gid}" gradientUnits="userSpaceOnUse" '
            f'x1="{x1:.1f}" y1="{y1:.1f}" x2="{x2:.1f}" y2="{y2:.1f}">'
            f'<stop offset="0" stop-color="{EMBER}"/><stop offset="1" stop-color="{MOLTEN}"/>'
            f'</linearGradient>')


def squircle(size, n=4.6, steps=256):
    """The continuous-corner tile, as a superellipse filling the canvas."""
    a = size / 2
    pts = []
    for i in range(steps):
        th = 2 * math.pi * i / steps
        c, s = math.cos(th), math.sin(th)
        x = a + a * math.copysign(abs(c) ** (2 / n), c)
        y = a + a * math.copysign(abs(s) ** (2 / n), s)
        pts.append(f"{x:.2f} {y:.2f}")
    return "M" + " L".join(pts) + " Z"


def svg(size, body, w=None, h=None):
    w = w or size
    h = h or size
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" '
            f'viewBox="0 0 {w} {h}">\n{body}\n</svg>\n')


ICON_WIDTH = 0.60  # the F's width as a fraction of the tile


def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    print("wrote", path.relative_to(ROOT.parent))


def icon_layers():
    size = 1024
    t = placer(size, ICON_WIDTH)
    f, accent = f_paths(t)
    # Icon Composer layers: each on transparency, coloured for the default
    # (light) appearance; icon.json gives the dark and tinted fills.
    write(ROOT / "icon/Ferrolight.icon/Assets/F.svg",
          svg(size, f'<path fill="{NEAR_BLACK}" d="{f}"/>'))
    write(ROOT / "icon/Ferrolight.icon/Assets/Accent.svg",
          svg(size, f'<path fill="{MOLTEN}" d="{accent}"/>'))
    # Whole-icon previews, also the source for the Windows .ico (#156).
    for name, tile, fill in (("dark", NEAR_BLACK, "url(#heat)"), ("light", NEAR_WHITE, NEAR_BLACK)):
        body = (f'<defs>{heat_gradient("heat", t)}</defs>\n'
                f'<path fill="{tile}" d="{squircle(size)}"/>\n'
                f'<path fill="{fill}" d="{f}"/>\n'
                f'<path fill="{MOLTEN}" d="{accent}"/>')
        write(ROOT / f"icon/ferrolight-icon-{name}.svg", svg(size, body))


def glyph():
    # A template image: one colour on transparency, filling most of its box.
    size = 1024
    t = placer(size, 0.94)
    f, accent = f_paths(t)
    write(ROOT / "glyph/menu-bar-glyph.svg",
          svg(size, f'<path fill="#000000" d="{f} {accent}"/>'))


def wordmark():
    from fontTools.pens.svgPathPen import SVGPathPen
    from fontTools.pens.transformPen import TransformPen
    from fontTools.ttLib import TTFont

    font = TTFont("/usr/share/fonts/opentype/inter/InterDisplay-Black.otf")
    gs = font.getGlyphSet()
    cmap = font.getBestCmap()
    upm = font["head"].unitsPerEm
    word = "Ferrolight"
    # Hand spacing, in font units added after each letter (tighter than the font's).
    tracking = {"F": -40, "e": -30, "r": -38, "o": -30, "l": -26, "i": -22, "g": -30, "h": -30}
    scale = 200 / upm      # cap height near 145 px
    baseline = 230
    pad = 40
    x = 0.0
    paths = []
    i_stem = None
    for ch in word:
        name = cmap[ord(ch)]
        if ch == "i":
            name = "dotlessi"
        glyph = gs[name]
        pen = SVGPathPen(gs)
        tp = TransformPen(pen, (scale, 0, 0, -scale, pad + x * scale, baseline))
        glyph.draw(tp)
        paths.append(pen.getCommands())
        if ch == "i":
            i_stem = (pad + x * scale, glyph.width * scale)
        x += glyph.width + tracking.get(ch, 0)
    width = pad * 2 + x * scale
    height = 300
    # The dot of the i is a Molten droplet, point up.
    ix, iw = i_stem
    cx = ix + iw / 2
    r = 21
    x_height = font["OS/2"].sxHeight * scale
    cy = baseline - x_height - 16 - r  # the droplet's round end sits just above the stem
    drop = (f"M{cx:.1f} {cy - r * 2.0:.1f} "
            f"C{cx + r * 0.35:.1f} {cy - r * 1.35:.1f} {cx + r:.1f} {cy - r * 0.75:.1f} {cx + r:.1f} {cy:.1f} "
            f"A{r} {r} 0 0 1 {cx - r:.1f} {cy:.1f} "
            f"C{cx - r:.1f} {cy - r * 0.75:.1f} {cx - r * 0.35:.1f} {cy - r * 1.35:.1f} {cx:.1f} {cy - r * 2.0:.1f} Z")
    body = (f'<defs><linearGradient id="heat" gradientUnits="userSpaceOnUse" x1="{pad}" y1="0" '
            f'x2="{width - pad:.1f}" y2="0"><stop offset="0" stop-color="{EMBER}"/>'
            f'<stop offset="1" stop-color="{MOLTEN}"/></linearGradient></defs>\n'
            f'<path fill="url(#heat)" d="{" ".join(paths)}"/>\n'
            f'<path fill="{MOLTEN}" d="{drop}"/>')
    write(ROOT / "wordmark/ferrolight-wordmark.svg", svg(0, body, w=round(width), h=height))


def srgb(hex_colour):
    r, g, b = (int(hex_colour[i:i + 2], 16) / 255 for i in (1, 3, 5))
    return f"srgb:{r:.5f},{g:.5f},{b:.5f},1.00000"


def icon_json():
    """The Icon Composer document: the tile's fill and the two layers, per appearance."""
    import json
    t = placer(1024, ICON_WIDTH)
    (x1, y1), (x2, y2) = t(0, 100), t(88, 0)
    heat = {
        "linear-gradient": [srgb(EMBER), srgb(MOLTEN)],
        "orientation": {"start": {"x": round(x1 / 1024, 4), "y": round(y1 / 1024, 4)},
                        "stop": {"x": round(x2 / 1024, 4), "y": round(y2 / 1024, 4)}},
    }
    doc = {
        "fill-specializations": [
            {"value": {"solid": srgb(NEAR_WHITE)}},
            {"appearance": "dark", "value": {"solid": srgb(NEAR_BLACK)}},
        ],
        "groups": [{
            "layers": [
                {"image-name": "Accent.svg", "name": "Accent", "glass": True,
                 "fill": {"solid": srgb(MOLTEN)}},
                {"image-name": "F.svg", "name": "F", "glass": True,
                 "fill-specializations": [
                     {"value": {"solid": srgb(NEAR_BLACK)}},
                     {"appearance": "dark", "value": heat},
                 ]},
            ],
            "shadow": {"kind": "neutral", "opacity": 0.5},
            # Opaque, so Heat and Molten keep their colours under the glass.
            "translucency": {"enabled": False, "value": 0},
        }],
        "supported-platforms": {"squares": ["macOS"]},
    }
    write(ROOT / "icon/Ferrolight.icon/icon.json", json.dumps(doc, indent=2) + "\n")


def swift_glyph():
    """The menu-bar glyph as Swift drawing code, so the app needs no image resource."""
    t = placer(1, 0.94)
    lines = []
    for poly in (TOP, MIDDLE, ACCENT):
        for op, pts in rounded(poly):
            p = [t(*q) for q in pts]
            if op == "M":
                lines.append(f"        path.move(to: NSPoint(x: {p[0][0]:.4f}, y: {p[0][1]:.4f}))")
            elif op == "L":
                lines.append(f"        path.line(to: NSPoint(x: {p[0][0]:.4f}, y: {p[0][1]:.4f}))")
            elif op == "C":
                lines.append(
                    f"        path.curve(to: NSPoint(x: {p[2][0]:.4f}, y: {p[2][1]:.4f}), "
                    f"controlPoint1: NSPoint(x: {p[0][0]:.4f}, y: {p[0][1]:.4f}), "
                    f"controlPoint2: NSPoint(x: {p[1][0]:.4f}, y: {p[1][1]:.4f}))")
            else:
                lines.append("        path.close()")
    body = "\n".join(lines)
    code = f'''// Generated by brand/tools/draw.py from the F mark's geometry; do not edit by hand.

import AppKit

/// Ferrolight's menu-bar glyph: the F and its parallelogram in one colour, as a
/// template image that macOS tints for a light or dark menu bar (ADR 0010).
public enum MenuBarGlyph {{
    /// The glyph's outline in a 1 × 1 square, y down.
    static func unitPath() -> NSBezierPath {{
        let path = NSBezierPath()
{body}
        return path
    }}

    /// The template image, `side` points square.
    public static func image(side: CGFloat = 18) -> NSImage {{
        let image = NSImage(size: NSSize(width: side, height: side), flipped: true) {{ rect in
            let path = unitPath()
            path.transform(using: AffineTransform(scaleByX: rect.width, byY: rect.height))
            NSColor.black.setFill()
            path.fill()
            return true
        }}
        image.isTemplate = true
        image.accessibilityDescription = "Ferrolight"
        return image
    }}
}}
'''
    write(ROOT.parent / "macos/Sources/FerrolightKit/MenuBarGlyph.swift", code)


def swift_wordmark():
    """The wordmark's SVG as a Swift string, so the app needs no image resource."""
    art = (ROOT / "wordmark/ferrolight-wordmark.svg").read_text().strip()
    code = f'''// Generated by brand/tools/draw.py from brand/wordmark/ferrolight-wordmark.svg; do not edit by hand.

import AppKit

/// Ferrolight's wordmark, filled with Heat (ADR 0010).
public enum Wordmark {{
    /// The wordmark, at its drawn size of 1022 × 300; it scales without loss.
    public static func image() -> NSImage {{
        let image = NSImage(data: Data(svg.utf8)) ?? NSImage()
        image.accessibilityDescription = "Ferrolight"
        return image
    }}

    static let svg = #"""
{art}
"""#
}}
'''
    write(ROOT.parent / "macos/Sources/FerrolightKit/Wordmark.swift", code)


if __name__ == "__main__":
    os.chdir(ROOT.parent)
    icon_layers()
    glyph()
    wordmark()
    icon_json()
    swift_glyph()
    swift_wordmark()
