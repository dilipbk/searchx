#!/usr/bin/env python3
"""Draws Flick, Ferrolight's character (ADR 0013, issue #194), once for both systems.

Flick is a small flame in Heat with a face, who holds up a sign for each Tip.
Every part is written as a path in a 200 × 200 box, y down, in absolute M, L, C
and Z commands, which SVG, Core Graphics and XAML all read alike. Each part that
moves (the body, each eye, the pupils, the right arm, the clock's hand, the z's)
is a path of its own, so each interface can animate it alone. Run from the
repository root:

    python3 brand/tools/flick.py

It writes:

- brand/flick/*.svg: a preview of each pose and sign, and every one of them on
  the Tip's glow in light and dark;
- macos/Sources/FerrolightKit/FlickDrawing.swift: the parts as CGPaths;
- windows/src/Ferrolight.Shell/FlickDrawing.cs: the parts as XAML path data.

Text on the signs is turned into paths from Inter Bold (SIL Open Font Licence),
so neither app needs a font for it. It needs fontTools.
"""
import math
import os
import re
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FONT = "/usr/share/fonts/opentype/inter/Inter-Bold.otf"

EMBER = "#D9481F"
MOLTEN = "#F5A524"
NEAR_BLACK = "#121012"
NEAR_WHITE = "#F7F5F2"
WHITE = "#FFFFFF"
ARM = "#E2602A"
CHEEK = "#F08A6B"
HIGHLIGHT = "#FFE2B0"
CARD_EDGE = "#D6D0CC"

# The Tip's glow and the Preview behind it, for the previews: an ellipse filling
# the glow's box, its centre a little below the middle, Molten at its centre,
# Ember at 55% of the way out and nothing at its edge, as the interfaces draw it.
GLOW = {"light": (0.30, 0.08), "dark": (0.28, 0.10)}
GLOW_CENTRE_Y = 0.56
GROUND = {"light": NEAR_WHITE, "dark": "#1E1B1D"}
LABEL = {"light": "#5C5557", "dark": "#B5AEAB"}

K = 0.5522847498  # a quarter circle's cubic control distance, per unit radius


# --- Path data ----------------------------------------------------------------

def parse(text):
    """SVG path data as absolute M, L, C and Z segments: tuples of floats."""
    tokens = re.findall(r"[MmLlHhVvCcQqAaZz]|-?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?", text)
    out = []
    i = 0
    cmd = None
    x = y = sx = sy = 0.0

    def take(n):
        nonlocal i
        vals = [float(v) for v in tokens[i:i + n]]
        i += n
        return vals

    while i < len(tokens):
        if re.match(r"[A-Za-z]", tokens[i]):
            cmd = tokens[i]
            i += 1
        elif cmd is None:
            raise ValueError(f"path data starts with a number: {text}")
        rel = cmd.islower()
        c = cmd.upper()
        ox, oy = (x, y) if rel else (0.0, 0.0)
        if c == "Z":
            out.append(("Z",))
            x, y = sx, sy
            cmd = None
            continue
        if c == "M":
            px, py = take(2)
            x, y = ox + px, oy + py
            sx, sy = x, y
            out.append(("M", x, y))
            cmd = "l" if rel else "L"  # further pairs are lines
        elif c == "L":
            px, py = take(2)
            x, y = ox + px, oy + py
            out.append(("L", x, y))
        elif c == "H":
            (px,) = take(1)
            x = ox + px
            out.append(("L", x, y))
        elif c == "V":
            (py,) = take(1)
            y = oy + py
            out.append(("L", x, y))
        elif c == "C":
            v = take(6)
            pts = [(ox + v[k], oy + v[k + 1]) for k in (0, 2, 4)]
            out.append(("C", *pts[0], *pts[1], *pts[2]))
            x, y = pts[2]
        elif c == "Q":
            qx, qy, ex, ey = take(4)
            qx, qy, ex, ey = ox + qx, oy + qy, ox + ex, oy + ey
            out.append(("C", x + 2 / 3 * (qx - x), y + 2 / 3 * (qy - y),
                        ex + 2 / 3 * (qx - ex), ey + 2 / 3 * (qy - ey), ex, ey))
            x, y = ex, ey
        elif c == "A":
            rx, ry, rot, large, sweep, ex, ey = take(7)
            ex, ey = ox + ex, oy + ey
            out.extend(arc(x, y, rx, ry, rot, bool(large), bool(sweep), ex, ey))
            x, y = ex, ey
        else:
            raise ValueError(f"unsupported command {cmd}")
    return out


def arc(x1, y1, rx, ry, rot, large, sweep, x2, y2):
    """An SVG elliptical arc as cubic segments of at most a quarter turn each."""
    phi = math.radians(rot)
    cp, sp = math.cos(phi), math.sin(phi)
    dx, dy = (x1 - x2) / 2, (y1 - y2) / 2
    x1p, y1p = cp * dx + sp * dy, -sp * dx + cp * dy
    rx, ry = abs(rx), abs(ry)
    lam = x1p ** 2 / rx ** 2 + y1p ** 2 / ry ** 2
    if lam > 1:
        rx, ry = rx * math.sqrt(lam), ry * math.sqrt(lam)
    num = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p
    den = rx * rx * y1p * y1p + ry * ry * x1p * x1p
    coef = math.sqrt(max(0.0, num / den))
    if large == sweep:
        coef = -coef
    cxp, cyp = coef * rx * y1p / ry, -coef * ry * x1p / rx
    cx = cp * cxp - sp * cyp + (x1 + x2) / 2
    cy = sp * cxp + cp * cyp + (y1 + y2) / 2

    def angle(ux, uy, vx, vy):
        a = math.atan2(ux * vy - uy * vx, ux * vx + uy * vy)
        return a

    t1 = angle(1, 0, (x1p - cxp) / rx, (y1p - cyp) / ry)
    dt = angle((x1p - cxp) / rx, (y1p - cyp) / ry, (-x1p - cxp) / rx, (-y1p - cyp) / ry)
    if not sweep and dt > 0:
        dt -= 2 * math.pi
    elif sweep and dt < 0:
        dt += 2 * math.pi
    n = max(1, math.ceil(abs(dt) / (math.pi / 2) - 1e-9))
    step = dt / n
    alpha = 4 / 3 * math.tan(step / 4)

    def point(t):
        ex, ey = rx * math.cos(t), ry * math.sin(t)
        return cx + cp * ex - sp * ey, cy + sp * ex + cp * ey

    def deriv(t):
        ex, ey = -rx * math.sin(t), ry * math.cos(t)
        return cp * ex - sp * ey, sp * ex + cp * ey

    segs = []
    t = t1
    for k in range(n):
        ta, tb = t, t + step
        (ax, ay), (bx, by) = point(ta), point(tb)
        (dax, day), (dbx, dby) = deriv(ta), deriv(tb)
        if k == n - 1:
            bx, by = x2, y2
        segs.append(("C", ax + alpha * dax, ay + alpha * day,
                     bx - alpha * dbx, by - alpha * dby, bx, by))
        t = tb
    return segs


def ellipse(cx, cy, rx, ry):
    """An ellipse as four cubics, clockwise from its right."""
    kx, ky = rx * K, ry * K
    return [("M", cx + rx, cy),
            ("C", cx + rx, cy + ky, cx + kx, cy + ry, cx, cy + ry),
            ("C", cx - kx, cy + ry, cx - rx, cy + ky, cx - rx, cy),
            ("C", cx - rx, cy - ky, cx - kx, cy - ry, cx, cy - ry),
            ("C", cx + kx, cy - ry, cx + rx, cy - ky, cx + rx, cy),
            ("Z",)]


def circle(cx, cy, r):
    return ellipse(cx, cy, r, r)


def rounded_rect(x, y, w, h, r):
    """A rectangle with circular corners of radius r, clockwise from its top left."""
    k = r * K
    return [("M", x + r, y),
            ("L", x + w - r, y), ("C", x + w - r + k, y, x + w, y + r - k, x + w, y + r),
            ("L", x + w, y + h - r), ("C", x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h),
            ("L", x + r, y + h), ("C", x + r - k, y + h, x, y + h - r + k, x, y + h - r),
            ("L", x, y + r), ("C", x, y + r - k, x + r - k, y, x + r, y),
            ("Z",)]


def moved(segments, dx, dy):
    out = []
    for seg in segments:
        vals = list(seg[1:])
        out.append((seg[0], *[v + (dx if i % 2 == 0 else dy) for i, v in enumerate(vals)]))
    return out


def num(v):
    """A coordinate to three decimals at most, without trailing zeros."""
    s = f"{v:.3f}".rstrip("0").rstrip(".")
    return "0" if s in ("-0", "") else s


def d(segments):
    """Segments as path data, which SVG and XAML read alike."""
    return " ".join(seg[0] + " ".join(num(v) for v in seg[1:]) for seg in segments)


# --- Text as paths --------------------------------------------------------------

_font = None


def text(string, size, x, y, anchor="start"):
    """A line of Inter Bold as path segments, its baseline at y."""
    from fontTools.pens.basePen import BasePen
    from fontTools.ttLib import TTFont

    global _font
    if _font is None:
        _font = TTFont(FONT)
    gs = _font.getGlyphSet()
    cmap = _font.getBestCmap()
    scale = size / _font["head"].unitsPerEm
    advance = sum(gs[cmap[ord(ch)]].width for ch in string)
    ox = x - (advance * scale / 2 if anchor == "middle" else 0)

    segs = []

    class Pen(BasePen):
        def _moveTo(self, p):
            segs.append(("M", *at(p)))

        def _lineTo(self, p):
            segs.append(("L", *at(p)))

        def _curveToOne(self, p1, p2, p3):
            segs.append(("C", *at(p1), *at(p2), *at(p3)))

        def _qCurveToOne(self, p1, p2):
            x0, y0 = at(self._getCurrentPoint())
            qx, qy = at(p1)
            ex, ey = at(p2)
            segs.append(("C", x0 + 2 / 3 * (qx - x0), y0 + 2 / 3 * (qy - y0),
                         ex + 2 / 3 * (qx - ex), ey + 2 / 3 * (qy - ey), ex, ey))

        def _closePath(self):
            segs.append(("Z",))

    pen_x = 0.0

    def at(p):
        return ox + (pen_x + p[0]) * scale, y - p[1] * scale

    for ch in string:
        glyph = gs[cmap[ord(ch)]]
        glyph.draw(Pen(gs))
        pen_x += glyph.width
    return segs


# --- Flick ----------------------------------------------------------------------

@dataclass
class Part:
    """One path and its paint. fill is a colour, "flame" or "heat"; a stroke has
    a colour and width and round caps."""
    name: str
    segments: list
    fill: str = None
    stroke: str = None
    width: float = 0
    opacity: float = 1.0


def stroke(name, data, colour, width, opacity=1.0):
    return Part(name, parse(data), stroke=colour, width=width, opacity=opacity)


def fill(name, segments, colour, opacity=1.0):
    return Part(name, segments, fill=colour, opacity=opacity)


EYES = ((84, 126), (116, 126))
EYE_RADII = (11, 13)
PUPILS = ((84, 127), (116, 127))
PUPIL_RADIUS = 6.05
PUPIL_TRAVEL = 4
GLINT_OFFSET = (-2, -3)
SIGN_ORIGIN = (141, 74)

# Points each movement turns or scales about.
ANCHORS = {
    "flicker": (100, 180),   # the middle of the flame's base
    "blink": (100, 126),     # the eyes' centre line
    "wave": (148, 138),      # the right shoulder
    "clockHand": (SIGN_ORIGIN[0] + 22, SIGN_ORIGIN[1] + 22),
}

# ADR 0013's motion, as the prototype plays it.
MOTION = [
    ("breathingRise", 5, "Breathing: Flick rises this many points and settles"),
    ("breathingPeriod", 3.2, "Breathing: seconds for one rise and settle"),
    ("flickerScaleX", 0.98, "Flicker: the flame's width at its narrowest, about the middle of its base"),
    ("flickerScaleY", 1.04, "Flicker: the flame's height at its tallest"),
    ("flickerSkewDegrees", 1.5, "Flicker: how far the flame leans right as it stretches"),
    ("flickerPeriod", 1.7, "Flicker: seconds for one stretch and back"),
    ("blinkPeriod", 4.6, "Blink: seconds from one blink to the next"),
    ("blinkStart", 0.93, "Blink: the part of the period after which the eyes start to close"),
    ("blinkClosed", 0.955, "Blink: the part of the period at which they are closed, opening by its end"),
    ("blinkScaleY", 0.1, "Blink: the eyes' height when closed, about their centre line"),
    ("waveDegrees", 16, "Waving: how far the raised arm turns clockwise about the shoulder, and back"),
    ("wavePeriod", 1.1, "Waving: seconds for one wave"),
    ("clockHandPeriod", 6, "The clock's hand: seconds for one turn"),
    ("zRiseFromY", 4, "The z's: they start this many points low, unseen"),
    ("zDriftX", 6, "The z's: they drift this many points right"),
    ("zDriftY", -10, "The z's: and end this many points up, unseen, fully seen from 30% to 70% of the way"),
    ("zPeriod", 2.6, "The z's: seconds for one drift"),
    ("tipPeriod", 7, "Seconds each Tip shows"),
    ("signLowerDegrees", 99, "Changing Tip: how far the raised arm turns clockwise about the shoulder to lower its sign"),
    ("signLower", 0.24, "Changing Tip: seconds to lower the old sign, which fades as it drops"),
    ("signRaise", 0.38, "Changing Tip: seconds to raise the new sign, overshooting a little"),
    ("wordsFade", 0.16, "Changing Tip: seconds the old words fade out over, and the new ones in over"),
]

PARTS = {p.name: p for p in [
    fill("shadow", ellipse(100, 192, 46, 6), NEAR_BLACK, 0.08),
    fill("body", parse("M100 26 C118 58 152 84 152 128 A52 52 0 0 1 48 128 "
                       "C48 100 66 86 76 62 C84 78 90 84 95 86 C95 64 97 44 100 26 Z"), "flame"),
    stroke("highlight", "M118 78 C128 90 134 98 136 108", HIGHLIGHT, 5, 0.7),
    stroke("armLeft", "M52 138 l-13 15", ARM, 9),
    stroke("armRightRest", "M148 138 l13 15", ARM, 9),
    stroke("armRightRaised", "M148 138 l15 -18", ARM, 9),
    fill("cheeks", circle(72, 140, 7) + circle(128, 140, 7), CHEEK, 0.55),
    fill("eyeLeft", ellipse(*EYES[0], *EYE_RADII), WHITE),
    fill("eyeRight", ellipse(*EYES[1], *EYE_RADII), WHITE),
    fill("pupils", circle(*PUPILS[0], PUPIL_RADIUS) + circle(*PUPILS[1], PUPIL_RADIUS), NEAR_BLACK),
    fill("glints", circle(PUPILS[0][0] + GLINT_OFFSET[0], PUPILS[0][1] + GLINT_OFFSET[1], 2.2)
         + circle(PUPILS[1][0] + GLINT_OFFSET[0], PUPILS[1][1] + GLINT_OFFSET[1], 2.2), WHITE),
    stroke("mouth", "M93 145 q7 7 14 0", NEAR_BLACK, 3),
    stroke("sleepEyes", "M76 126 q8 6 16 0 M108 126 q8 6 16 0", NEAR_BLACK, 3),
    fill("sleepMouth", circle(100, 147, 3.5), NEAR_BLACK),
    Part("zLarge", None, fill=EMBER),   # drawn from the font below
    Part("zSmall", None, fill=MOLTEN),
    stroke("beamEyes", "M76 129 q8 -9 16 0 M108 129 q8 -9 16 0", NEAR_BLACK, 3.5),
    fill("beamMouth", parse("M91 143 q9 12 18 0 z"), NEAR_BLACK),
]}

SIGN_CARD = Part("signCard", rounded_rect(*SIGN_ORIGIN, 44, 44, 10), fill=WHITE,
                 stroke=CARD_EDGE, width=1.5)


def sign_parts():
    """Each sign's parts, drawn in the card's own 44-point box, then placed on the card."""
    def s(name, data, colour, width, opacity=1.0):
        return stroke(name, data, colour, width, opacity)

    def f(name, segments, colour):
        return fill(name, segments, colour)

    def t(name, string, size, baseline, colour):
        return f(name, text(string, size, 22, baseline, "middle"), colour)

    signs = {
        "slash": [s("slash", "M27 10 L17 34", EMBER, 5)],
        "equals": [s("equalBars", "M12 17 h20 M12 27 h20", EMBER, 5)],
        "percent": [t("percentText", "%", 22, 30, EMBER)],
        "coin": [f("coin", circle(22, 22, 14), "heat"), t("coinText", "$", 17, 28, WHITE)],
        "clock": [Part("clockFace", circle(22, 22, 14), stroke=NEAR_BLACK, width=2.5),
                  s("clockHand", "M22 22 V12", EMBER, 3),
                  s("clockShortHand", "M22 22 h7", NEAR_BLACK, 2.5)],
        "initials": [t("initialsText", "vsc", 14, 27, EMBER)],
        "menu": [f("menuBar", rounded_rect(8, 9, 28, 7, 3), "heat"),
                 s("menuLines", "M10 25 h22 M10 34 h16", NEAR_BLACK, 3, 0.5)],
        "number": [t("numberText", "1", 24, 31, EMBER)],
        "clipboard": [Part("clipboard", rounded_rect(11, 10, 22, 27, 4), stroke=NEAR_BLACK, width=2.5),
                      f("clipboardClip", rounded_rect(16, 6, 12, 7, 2.5), "heat"),
                      s("clipboardLines", "M16 22 h12 M16 29 h8", NEAR_BLACK, 2.5, 0.5)],
        "star": [f("star", parse("M22 7 l4.4 9 9.8 1.4 -7.1 6.9 1.7 9.8 -8.8 -4.6 -8.8 4.6 "
                                 "1.7 -9.8 -7.1 -6.9 9.8 -1.4 z"), "heat")],
        "tab": [t("tabText", "Tab", 14, 27, EMBER)],
        "eye": [Part("eyeShape", parse("M7 22 Q22 8 37 22 Q22 36 7 22 Z"), stroke=NEAR_BLACK, width=2.5),
                f("eyeIris", circle(22, 22, 5.5), "heat")],
        "keyword": [f("keywordText", text("g", 24, 15, 27, "middle"), EMBER),
                    s("keywordSpace", "M25 25 v5 h11 v-5", NEAR_BLACK, 2.5, 0.5)],
        "hotkey": [Part("hotkeyHeld", rounded_rect(5, 14, 15, 16, 4), stroke=NEAR_BLACK, width=2.5, opacity=0.5),
                   Part("hotkeyKey", rounded_rect(24, 14, 15, 16, 4), stroke=NEAR_BLACK, width=2.5),
                   f("hotkeyText", text("P", 11.5, 31.5, 26.2, "middle"), EMBER)],
        "snippet": [s("snippetLines", "M9 12 h26 M9 21 h26 M9 31 h11", NEAR_BLACK, 3, 0.5),
                    f("snippetCursor", rounded_rect(25, 25, 4, 12, 2), "heat")],
        "window": [s("windowFrame", "M9 12 h26 v20 h-26 Z", NEAR_BLACK, 3, 0.5),
                   f("windowBar", rounded_rect(13, 16, 18, 4, 2), "heat")],
    }
    for parts in signs.values():
        for part in parts:
            part.segments = moved(part.segments, *SIGN_ORIGIN)
    return signs


SIGNS = {}


def load():
    """Draws the parts that need the font: the z's and the signs' text."""
    PARTS["zLarge"].segments = text("z", 22, 150, 40)
    PARTS["zSmall"].segments = text("z", 15, 168, 22)
    SIGNS.update(sign_parts())


FACES = {
    "awake": ["eyeLeft", "eyeRight", "pupils", "glints", "mouth"],
    "beaming": ["beamEyes", "beamMouth"],
    "asleep": ["sleepEyes", "sleepMouth", "zLarge", "zSmall"],
}
ARMS = {"rest": "armRightRest", "raised": "armRightRaised"}


def compose(face, arm, sign):
    """The parts of one pose, back to front, as the prototype draws them."""
    names = ["shadow", "body", "highlight", "armLeft", ARMS[arm], "cheeks"] + FACES[face]
    parts = [PARTS[n] for n in names]
    if sign:
        parts += [SIGN_CARD] + SIGNS[sign]
    return parts


# Each preview: its file name, face, arm and sign. A sign is held up in the
# right hand; Flick beams for the star, as the prototype has it.
POSES = [("rest", "awake", "rest", None),
         ("wave", "beaming", "raised", None),
         ("beam", "beaming", "rest", None),
         ("asleep", "asleep", "rest", None)]


def poses():
    return POSES + [(f"sign-{s}", "beaming" if s == "star" else "awake", "raised", s) for s in SIGNS]


# --- SVG ---------------------------------------------------------------------------

GRADIENTS = (f'<linearGradient id="flame" x1="0" y1="0" x2="0" y2="1">'
             f'<stop offset="0" stop-color="{MOLTEN}"/><stop offset="1" stop-color="{EMBER}"/>'
             f'</linearGradient>'
             f'<linearGradient id="heat" x1="0" y1="0" x2="1" y2="1">'
             f'<stop offset="0" stop-color="{EMBER}"/><stop offset="1" stop-color="{MOLTEN}"/>'
             f'</linearGradient>')


def svg_paint(p):
    def colour(c):
        return f"url(#{c})" if c in ("flame", "heat") else c
    attrs = [f'fill="{colour(p.fill)}"' if p.fill else 'fill="none"']
    if p.stroke:
        attrs.append(f'stroke="{p.stroke}" stroke-width="{num(p.width)}" stroke-linecap="round"')
    if p.opacity != 1:
        attrs.append(f'opacity="{num(p.opacity)}"')
    return " ".join(attrs)


def svg_parts(parts, indent=""):
    return "\n".join(f'{indent}<path id="{p.name}" {svg_paint(p)} d="{d(p.segments)}"/>' for p in parts)


def pose_svg(parts):
    return ('<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200" viewBox="0 0 200 200">\n'
            f'<defs>{GRADIENTS}</defs>\n{svg_parts(parts)}\n</svg>\n')


def glow_gradient(appearance):
    """The glow behind Flick, filling each tile, as an SVG radial gradient."""
    centre, middle = GLOW[appearance]
    return (f'<radialGradient id="glow" cx="0.5" cy="{GLOW_CENTRE_Y:g}" r="0.5" '
            f'gradientTransform="translate(0.5 {GLOW_CENTRE_Y:g}) scale(1 {2 * (1 - GLOW_CENTRE_Y):g}) '
            f'translate(-0.5 -{GLOW_CENTRE_Y:g})">'
            f'<stop offset="0" stop-color="{MOLTEN}" stop-opacity="{centre:g}"/>'
            f'<stop offset="0.55" stop-color="{EMBER}" stop-opacity="{middle:g}"/>'
            f'<stop offset="1" stop-color="{EMBER}" stop-opacity="0"/></radialGradient>')


def gallery_svg(appearance):
    """Every pose in the Tip's glow, at the size the Preview shows it."""
    tile_w, tile_h, size, cols, gap, label_h = 276, 196, 176, 4, 24, 28
    rows = math.ceil(len(poses()) / cols)
    width = gap + cols * (tile_w + gap)
    height = gap + rows * (tile_h + label_h + gap)
    out = [f'<svg xmlns="http://www.w3.org/2000/svg" width="{width}" height="{height}" '
           f'viewBox="0 0 {width} {height}">',
           f'<defs>{GRADIENTS}{glow_gradient(appearance)}</defs>',
           f'<rect width="{width}" height="{height}" fill="{GROUND[appearance]}"/>']
    for i, (name, face, arm, sign) in enumerate(poses()):
        x = gap + (i % cols) * (tile_w + gap)
        y = gap + (i // cols) * (tile_h + label_h + gap)
        scale = size / 200
        out.append(f'<rect x="{x}" y="{y}" width="{tile_w}" height="{tile_h}" fill="url(#glow)"/>')
        out.append(f'<g transform="translate({num(x + (tile_w - size) / 2)} '
                   f'{num(y + (tile_h - size) / 2)}) scale({num(scale)})">')
        out.append("\n".join(f'<path {svg_paint(p)} d="{d(p.segments)}"/>'
                             for p in compose(face, arm, sign)))
        out.append("</g>")
        out.append(f'<text x="{x + tile_w / 2:g}" y="{y + tile_h + 20}" text-anchor="middle" '
                   f'font-family="Inter, system-ui, sans-serif" font-size="14" '
                   f'fill="{LABEL[appearance]}">{name}</text>')
    out.append("</svg>\n")
    return "\n".join(out)


# --- Swift and C# ----------------------------------------------------------------------

def hex_int(colour):
    return "0x" + colour[1:].upper()


def swift_number(v):
    s = num(v)
    return s


def swift_segments(segments):
    out = []
    for seg in segments:
        op = seg[0].lower()
        if op == "z":
            out.append(".z")
        else:
            out.append(f".{op}({', '.join(swift_number(v) for v in seg[1:])})")
    return ", ".join(out)


def swift_paint(p):
    if p.fill and p.stroke:
        return f".filledAndStroked({hex_int(p.fill)}, {hex_int(p.stroke)}, width: {num(p.width)})"
    if p.stroke:
        return f".stroke({hex_int(p.stroke)}, width: {num(p.width)})"
    if p.fill in ("flame", "heat"):
        return f".{p.fill}"
    return f".fill({hex_int(p.fill)})"


def all_parts():
    return list(PARTS.values()) + [SIGN_CARD] + [p for parts in SIGNS.values() for p in parts]


def swift_source():
    parts = "\n".join(
        f'    static let {p.name} = Part(name: "{p.name}", paint: {swift_paint(p)}, '
        f'opacity: {num(p.opacity)}, segments: [{swift_segments(p.segments)}])'
        for p in all_parts())
    signs = "\n".join(f"        case .{s}: [{', '.join(p.name for p in ps)}]" for s, ps in SIGNS.items())
    faces = "\n".join(f"        case .{f}: [{', '.join(ns)}]" for f, ns in FACES.items())
    motion = "\n".join(f"        /// {doc}.\n        public static let {n}: Double = {num(v)}"
                       for n, v, doc in MOTION)
    anchors = "\n".join(f"    public static let {n}Anchor = CGPoint(x: {num(x)}, y: {num(y)})"
                        for n, (x, y) in ANCHORS.items())
    return f'''// Generated by brand/tools/flick.py from Flick's geometry; do not edit by hand.

import CoreGraphics

/// Flick, Ferrolight's character, drawn once for both systems (ADR 0013): a
/// small flame in Heat with a face, who holds up a sign for each Tip. Every
/// part is a path in a 200 × 200 box, y down; each part that moves is a path of
/// its own, so it can be animated alone. brand/flick/ has a preview of each pose.
public enum FlickDrawing {{
    /// How a part is painted. Colours are 0xRRGGBB; every stroke has round caps.
    public enum Paint: Equatable {{
        case fill(UInt32)
        /// Molten at the top of the part's bounding box to Ember at its bottom.
        case flame
        /// Heat: Ember at the top left of the part's bounding box to Molten at its bottom right.
        case heat
        case stroke(UInt32, width: Double)
        case filledAndStroked(UInt32, UInt32, width: Double)
    }}

    /// One path and how it is painted.
    public struct Part {{
        public let name: String
        public let paint: Paint
        public let opacity: Double
        public let path: CGPath

        init(name: String, paint: Paint, opacity: Double, segments: [Segment]) {{
            self.name = name
            self.paint = paint
            self.opacity = opacity
            let path = CGMutablePath()
            for segment in segments {{
                switch segment {{
                case let .m(x, y): path.move(to: CGPoint(x: x, y: y))
                case let .l(x, y): path.addLine(to: CGPoint(x: x, y: y))
                case let .c(x1, y1, x2, y2, x, y):
                    path.addCurve(
                        to: CGPoint(x: x, y: y), control1: CGPoint(x: x1, y: y1),
                        control2: CGPoint(x: x2, y: y2))
                case .z: path.closeSubpath()
                }}
            }}
            self.path = path
        }}
    }}

    enum Segment {{
        case m(Double, Double)
        case l(Double, Double)
        case c(Double, Double, Double, Double, Double, Double)
        case z
    }}

    /// Awake with eyes open, beaming with eyes closed in a smile, or asleep with drifting z's.
    public enum Face: CaseIterable {{ case awake, beaming, asleep }}

    /// The right arm: down at rest, or raised to hold a sign or wave.
    public enum Arm: CaseIterable {{ case rest, raised }}

    /// What Flick holds up for a Tip.
    public enum Sign: String, CaseIterable {{
        case {", ".join(SIGNS)}
    }}

    /// The parts of one pose, back to front.
    public static func parts(face: Face, arm: Arm, sign: Sign?) -> [Part] {{
        var parts = [shadow, body, highlight, armLeft, arm == .rest ? armRightRest : armRightRaised, cheeks]
        parts += faceParts(face)
        if let sign {{
            parts += [signCard] + signParts(sign)
        }}
        return parts
    }}

    /// The parts of a face, back to front.
    public static func faceParts(_ face: Face) -> [Part] {{
        switch face {{
{faces}
        }}
    }}

    /// A sign's parts, on its card in the raised hand.
    public static func signParts(_ sign: Sign) -> [Part] {{
        switch sign {{
{signs}
        }}
    }}

    /// The pupils at rest, in the middle of each eye and a point low.
    public static let pupilsRest = [CGPoint(x: {num(PUPILS[0][0])}, y: {num(PUPILS[0][1])}), CGPoint(x: {num(PUPILS[1][0])}, y: {num(PUPILS[1][1])})]
    /// How far the pupils and their glints may turn from rest, in any direction.
    public static let pupilTravel: Double = {num(PUPIL_TRAVEL)}

    /// The flicker scales about the middle of the flame's base, the blink about
    /// the eyes' centre line, the wave turns about the right shoulder and the
    /// clock's hand about the clock's centre.
{anchors}

    /// ADR 0013's motion. None of it is needed to read a Tip.
    public enum Motion {{
{motion}
    }}

{parts}
}}
'''


def pascal(name):
    return name[0].upper() + name[1:]


def cs_paint(p):
    if p.fill in ("flame", "heat"):
        return f"PaintKind.{pascal(p.fill)}, 0, 0, 0"
    if p.fill and p.stroke:
        return f"PaintKind.FillAndStroke, {hex_int(p.fill)}, {hex_int(p.stroke)}, {num(p.width)}"
    if p.stroke:
        return f"PaintKind.Stroke, 0, {hex_int(p.stroke)}, {num(p.width)}"
    return f"PaintKind.Fill, {hex_int(p.fill)}, 0, 0"


def csharp_source():
    parts = "\n".join(
        f'    public static readonly Part {pascal(p.name)} = new("{p.name}", {cs_paint(p)}, {num(p.opacity)},\n'
        f'        "F1 {d(p.segments)}");'
        for p in all_parts())
    signs = "\n".join(f"        Sign.{pascal(s)} => [{', '.join(pascal(p.name) for p in ps)}],"
                      for s, ps in SIGNS.items())
    faces = "\n".join(f"        Face.{pascal(f)} => [{', '.join(pascal(n) for n in ns)}],"
                      for f, ns in FACES.items())
    motion = "\n".join(f"        /// <summary>{doc}.</summary>\n        public const double {pascal(n)} = {num(v)};"
                       for n, v, doc in MOTION)
    anchors = "\n".join(f"    public static readonly (double X, double Y) {pascal(n)}Anchor = ({num(x)}, {num(y)});"
                        for n, (x, y) in ANCHORS.items())
    return f'''// Generated by brand/tools/flick.py from Flick's geometry; do not edit by hand.

namespace Ferrolight.Shell;

/// <summary>
/// Flick, Ferrolight's character, drawn once for both systems (ADR 0013): a small
/// flame in Heat with a face, who holds up a sign for each Tip. Every part is a
/// path in a 200 × 200 box, y down, in XAML's path markup (which is SVG's, with
/// F1 for the nonzero fill rule); each part that moves is a path of its own, so it
/// can be animated alone. brand/flick/ has a preview of each pose.
/// </summary>
public static class FlickDrawing
{{
    /// <summary>How a part is painted. Every stroke has round caps.</summary>
    public enum PaintKind
    {{
        Fill,
        /// <summary>Molten at the top of the part's bounding box to Ember at its bottom.</summary>
        Flame,
        /// <summary>Heat: Ember at the top left of the part's bounding box to Molten at its bottom right.</summary>
        Heat,
        Stroke,
        FillAndStroke,
    }}

    /// <summary>One path and how it is painted. Colours are 0xRRGGBB.</summary>
    public sealed record Part(string Name, PaintKind Paint, uint Fill, uint Stroke, double StrokeWidth, double Opacity, string Data);

    /// <summary>Awake with eyes open, beaming with eyes closed in a smile, or asleep with drifting z's.</summary>
    public enum Face {{ Awake, Beaming, Asleep }}

    /// <summary>The right arm: down at rest, or raised to hold a sign or wave.</summary>
    public enum Arm {{ Rest, Raised }}

    /// <summary>What Flick holds up for a Tip.</summary>
    public enum Sign {{ {", ".join(pascal(s) for s in SIGNS)} }}

    /// <summary>The parts of one pose, back to front.</summary>
    public static IReadOnlyList<Part> Parts(Face face, Arm arm, Sign? sign)
    {{
        List<Part> parts = [Shadow, Body, Highlight, ArmLeft, arm == Arm.Rest ? ArmRightRest : ArmRightRaised, Cheeks];
        parts.AddRange(FaceParts(face));
        if (sign is {{ }} held)
        {{
            parts.Add(SignCard);
            parts.AddRange(SignParts(held));
        }}
        return parts;
    }}

    /// <summary>The parts of a face, back to front.</summary>
    public static IReadOnlyList<Part> FaceParts(Face face) => face switch
    {{
{faces}
        _ => throw new ArgumentOutOfRangeException(nameof(face)),
    }};

    /// <summary>A sign's parts, on its card in the raised hand.</summary>
    public static IReadOnlyList<Part> SignParts(Sign sign) => sign switch
    {{
{signs}
        _ => throw new ArgumentOutOfRangeException(nameof(sign)),
    }};

    /// <summary>The pupils at rest, in the middle of each eye and a point low.</summary>
    public static readonly (double X, double Y)[] PupilsRest = [({num(PUPILS[0][0])}, {num(PUPILS[0][1])}), ({num(PUPILS[1][0])}, {num(PUPILS[1][1])})];

    /// <summary>How far the pupils and their glints may turn from rest, in any direction.</summary>
    public const double PupilTravel = {num(PUPIL_TRAVEL)};

    // The flicker scales about the middle of the flame's base, the blink about the
    // eyes' centre line, the wave turns about the right shoulder and the clock's
    // hand about the clock's centre.
{anchors}

    /// <summary>ADR 0013's motion. None of it is needed to read a Tip.</summary>
    public static class Motion
    {{
{motion}
    }}

{parts}
}}
'''


# --- Writing -----------------------------------------------------------------------------

def write(path, text):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)
    print("wrote", path.relative_to(ROOT))


def main():
    os.chdir(ROOT)
    out = ROOT / "brand/flick"
    for name, face, arm, sign in poses():
        write(out / f"flick-{name}.svg", pose_svg(compose(face, arm, sign)))
    for appearance in ("light", "dark"):
        write(out / f"flick-all-{appearance}.svg", gallery_svg(appearance))
    write(ROOT / "macos/Sources/FerrolightKit/FlickDrawing.swift", swift_source())
    write(ROOT / "windows/src/Ferrolight.Shell/FlickDrawing.cs", csharp_source())


load()

if __name__ == "__main__":
    main()
