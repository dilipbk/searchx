#!/usr/bin/env python3
"""Draws Ferrolight's brand marks: the F mark, the menu-bar and tray glyph, and the wordmark.

The geometry lives here so that every file is made from one source; a designer
may also edit the SVGs directly. Run from the repository root:

    python3 brand/tools/draw.py            # every file
    python3 brand/tools/draw.py windows    # only Windows' .ico files (#156)

The wordmark needs fontTools and Inter Display Black (SIL Open Font Licence),
whose outlines are converted to paths so the SVG needs no font. The .ico files
need nothing beyond Python: their pixels are drawn here from the same geometry,
at each size, and written as Windows reads them.
"""
import math
import os
import re
import struct
import sys
import zlib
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


def squircle_points(size, n=4.6, steps=256):
    """The continuous-corner tile's outline, a superellipse filling the canvas."""
    a = size / 2
    pts = []
    for i in range(steps):
        th = 2 * math.pi * i / steps
        c, s = math.cos(th), math.sin(th)
        pts.append((a + a * math.copysign(abs(c) ** (2 / n), c),
                    a + a * math.copysign(abs(s) ** (2 / n), s)))
    return pts


def squircle(size, n=4.6, steps=256):
    """The continuous-corner tile, as SVG path data."""
    return "M" + " L".join(f"{x:.2f} {y:.2f}" for x, y in squircle_points(size, n, steps)) + " Z"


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


def xaml_path(d):
    """SVG path data as the Windows app reads it (FlickPath): F1, the nonzero rule, then absolute M, L, C and Z.

    Only the commands the wordmark has are known: M, H, V, C and Z, and the droplet's half circle, an A
    below a level diameter, drawn as two quarters.
    """
    def n(value):
        return f"{value:.3f}".rstrip("0").rstrip(".")

    out, x, y = ["F1"], 0.0, 0.0
    for command, numbers in re.findall(r"([MHVCAZ])([^A-Za-z]*)", d):
        v = [float(number) for number in re.findall(r"-?[\d.]+", numbers)]
        if command == "Z":
            out.append("Z")
            continue
        if command == "A":
            r, left = v[0], v[5]
            assert v[:5] == [r, r, 0, 0, 1] and v[6] == y and abs(x - left - 2 * r) < 0.01, "half a circle, right to left"
            k, middle = r * 0.55228, x - r
            out.append(f"C{n(x)} {n(y + k)} {n(middle + k)} {n(y + r)} {n(middle)} {n(y + r)}")
            out.append(f"C{n(middle - k)} {n(y + r)} {n(left)} {n(y + k)} {n(left)} {n(y)}")
        elif command in "HV":
            v = [v[0], y] if command == "H" else [x, v[0]]
            out.append("L" + " ".join(map(n, v)))
        else:
            out.append(command + " ".join(map(n, v)))
        x, y = v[-2:]
    return " ".join(out)


def csharp_wordmark():
    """The wordmark's two paths as C#, for the Setup welcome page on Windows (#157)."""
    art = (ROOT / "wordmark/ferrolight-wordmark.svg").read_text()
    width, height = re.search(r'viewBox="0 0 (\d+) (\d+)"', art).groups()
    letters, droplet = (xaml_path(d) for d in re.findall(r' d="([^"]+)"', art))
    return f'''// Generated by brand/tools/draw.py from brand/wordmark/ferrolight-wordmark.svg; do not edit by hand.

namespace Ferrolight.Shell;

/// <summary>Ferrolight's wordmark (ADR 0010) as path data in a {width} × {height} box, y down, read as Flick's is (<see cref="FlickPath"/>).</summary>
public static class WordmarkDrawing
{{
    public const double Width = {width};
    public const double Height = {height};

    /// <summary>The letters, filled with Heat, Ember at the left to Molten at the right.</summary>
    public const string Letters = "{letters}";

    /// <summary>The dot of the i, a Molten droplet.</summary>
    public const string Droplet = "{droplet}";
}}
'''


# --- Windows: the app icon's .ico and the tray glyph (#156) -------------------
# Drawn from the geometry above at each size, not scaled down from one picture,
# by a small rasteriser of our own, so the files need no other tool and come out
# the same on every machine.

def flatten(cmds, transform, steps=16):
    """A rounded polygon's path commands as one closed outline of points, each curve cut into steps."""
    pts = []
    for op, ps in cmds:
        ps = [transform(*p) for p in ps]
        if op in ("M", "L"):
            pts.append(ps[0])
        elif op == "C":
            (x0, y0), (x1, y1), (x2, y2), (x3, y3) = pts[-1], ps[0], ps[1], ps[2]
            for i in range(1, steps + 1):
                t = i / steps
                u = 1 - t
                pts.append((u ** 3 * x0 + 3 * u * u * t * x1 + 3 * u * t * t * x2 + t ** 3 * x3,
                            u ** 3 * y0 + 3 * u * u * t * y1 + 3 * u * t * t * y2 + t ** 3 * y3))
    return pts


SUBROWS = 16  # sub-scanlines per pixel row; across a row coverage is exact


def coverage(polygons, size):
    """How much of each pixel of a size × size canvas the polygons cover, 0 to 1, rows from the top.

    The polygons are one layer, filled by the nonzero rule, as SVG fills a path."""
    edges = []
    for poly in polygons:
        for i in range(len(poly)):
            (x0, y0), (x1, y1) = poly[i - 1], poly[i]
            if y0 != y1:
                edges.append((x0, y0, x1, y1, 1 if y1 > y0 else -1))
    rows = []
    for row in range(size):
        acc = [0.0] * size
        for k in range(SUBROWS):
            y = row + (k + 0.5) / SUBROWS
            crossings = []
            for x0, y0, x1, y1, winding in edges:
                if min(y0, y1) <= y < max(y0, y1):
                    crossings.append((x0 + (y - y0) / (y1 - y0) * (x1 - x0), winding))
            crossings.sort()
            inside = 0
            for (a, w), (b, _) in zip(crossings, crossings[1:] + [(0, 0)]):
                inside += w
                if inside == 0:
                    continue
                a, b = max(a, 0.0), min(b, float(size))
                if b <= a:
                    continue
                ia, ib = int(a), int(b)
                if ia == ib:
                    acc[ia] += b - a
                    continue
                acc[ia] += ia + 1 - a
                for x in range(ia + 1, min(ib, size)):
                    acc[x] += 1
                if ib < size:
                    acc[ib] += b - ib
        rows.append([min(c / SUBROWS, 1.0) for c in acc])
    return rows


def rgb(colour):
    return tuple(int(colour[i:i + 2], 16) / 255 for i in (1, 3, 5))


def paint(layers, size, clear=(0.0, 0.0, 0.0)):
    """Layers of (polygons, colour) laid over one another, the colour an (r, g, b) or a
    function of the pixel's centre; the picture as rows of straight (r, g, b, a), 0 to 1.
    Where nothing is drawn the pixel is clear, coloured clear."""
    out = [[(*clear, 0.0)] * size for _ in range(size)]
    for polygons, colour in layers:
        cov = coverage(polygons, size)
        for y in range(size):
            for x in range(size):
                a = cov[y][x]
                if a == 0:
                    continue
                r, g, b = colour(x + 0.5, y + 0.5) if callable(colour) else colour
                dr, dg, db, da = out[y][x]
                oa = a + da * (1 - a)
                out[y][x] = ((r * a + dr * da * (1 - a)) / oa, (g * a + dg * da * (1 - a)) / oa,
                             (b * a + db * da * (1 - a)) / oa, oa)
    return [[tuple(round(c * 255) for c in p) for p in row] for row in out]


def heat_at(t):
    """Heat as a function of a point: Ember at the F's lower left, Molten at its upper right."""
    (x1, y1), (x2, y2) = t(0, 100), t(88, 0)
    dx, dy = x2 - x1, y2 - y1
    ember, molten = rgb(EMBER), rgb(MOLTEN)

    def colour(x, y):
        f = min(max(((x - x1) * dx + (y - y1) * dy) / (dx * dx + dy * dy), 0.0), 1.0)
        return tuple(e + (m - e) * f for e, m in zip(ember, molten))
    return colour


def f_polygons(t):
    return [flatten(rounded(TOP), t), flatten(rounded(MIDDLE), t)], [flatten(rounded(ACCENT), t)]


def png(rows):
    """An 8-bit RGBA PNG of the rows, each written unfiltered."""
    def chunk(tag, body):
        return struct.pack(">I", len(body)) + tag + body + struct.pack(">I", zlib.crc32(tag + body))
    raw = b"".join(b"\0" + bytes(c for p in row for c in p) for row in rows)
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">IIBBBBB", len(rows[0]), len(rows), 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


def bmp(rows):
    """A 32-bit icon bitmap of the rows, as an .ico holds one: bottom row first, then the AND
    mask, set where a pixel is wholly transparent, for whatever still reads it."""
    w, h = len(rows[0]), len(rows)
    stride = ((w + 31) // 32) * 4
    colours = b"".join(bytes(c for r, g, b, a in row for c in (b, g, r, a)) for row in reversed(rows))
    mask = bytearray()
    for row in reversed(rows):
        line = bytearray(stride)
        for x, p in enumerate(row):
            if p[3] == 0:
                line[x // 8] |= 0x80 >> (x % 8)
        mask += line
    return struct.pack("<IiiHHIIiiII", 40, w, 2 * h, 1, 32, 0, len(colours) + len(mask), 0, 0, 0, 0) + colours + bytes(mask)


def ico(pictures):
    """An .ico of the pictures, smallest first: 256 as a PNG, as Windows recommends, the rest as bitmaps."""
    images = [png(rows) if len(rows) >= 256 else bmp(rows) for rows in pictures]
    out = struct.pack("<HHH", 0, 1, len(images))
    offset = 6 + 16 * len(images)
    for rows, image in zip(pictures, images):
        side = len(rows) % 256  # 256 is written as 0
        out += struct.pack("<BBBBHHII", side, side, 0, 0, 1, 32, len(image), offset)
        offset += len(image)
    return out + b"".join(images)


# The sizes Windows draws an app's icon at with display scaling from 100% to 200%:
# small icons (title bars, lists) 16 to 32, large ones (the taskbar, Alt+Tab,
# Explorer's medium icons) 32 to 64, and 256 for Explorer's largest. Any other
# size is scaled from the nearest larger one.
APP_ICON_SIZES = (16, 20, 24, 32, 40, 48, 64, 256)
# The notification area draws a small icon: 16 at 100% up to 48 at 300%.
TRAY_SIZES = (16, 20, 24, 32, 40, 48)
TRAY_WIDTH = 0.875  # the F's width in the tray glyph's box: a pixel clear each side at 16
TRAY_COLOURS = {"light": "#000000", "dark": "#FFFFFF"}  # by the taskbar's theme


def app_ico():
    """Ferrolight.exe's icon, the dark appearance: Heat on the near-black tile, the Molten foot."""
    pictures = []
    for size in APP_ICON_SIZES:
        t = placer(size, ICON_WIDTH)
        f, accent = f_polygons(t)
        pictures.append(paint([([squircle_points(size)], rgb(NEAR_BLACK)), (f, heat_at(t)), (accent, rgb(MOLTEN))], size))
    return ico(pictures)


def tray_ico(theme):
    """The tray glyph for a light or a dark taskbar: the F and its parallelogram in one colour."""
    pictures = []
    for size in TRAY_SIZES:
        f, accent = f_polygons(placer(size, TRAY_WIDTH))
        colour = rgb(TRAY_COLOURS[theme])
        # Clear pixels in the glyph's colour too: Windows scales an icon to a size it lacks
        # (28 at 175%) without premultiplying, and black there would darken the white's edges.
        pictures.append(paint([(f + accent, colour)], size, clear=colour))
    return ico(pictures)


def windows_icons():
    path = ROOT / "icon/ferrolight.ico"
    path.write_bytes(app_ico())
    print("wrote", path.relative_to(ROOT.parent))
    for theme in TRAY_COLOURS:
        path = ROOT / f"glyph/tray-glyph-{theme}.ico"
        path.write_bytes(tray_ico(theme))
        print("wrote", path.relative_to(ROOT.parent))
    write(ROOT.parent / "windows/src/Ferrolight.Shell/WordmarkDrawing.cs", csharp_wordmark())


if __name__ == "__main__":
    os.chdir(ROOT.parent)
    if sys.argv[1:] == ["windows"]:
        windows_icons()
        sys.exit()
    icon_layers()
    glyph()
    wordmark()
    icon_json()
    swift_glyph()
    swift_wordmark()
    windows_icons()
