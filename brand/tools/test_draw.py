#!/usr/bin/env python3
"""Tests of draw.py's Windows marks: the app icon's .ico and the tray glyph (ADR 0010, issue #156).

Run from the repository root:

    python3 -m unittest discover -s brand/tools -p "test_*.py"
"""
import struct
import unittest
import zlib
from pathlib import Path

import draw

BRAND = Path(__file__).resolve().parents[1]


def entries(ico):
    """The ICO file's directory: (width, height, bytes of the image) for each entry."""
    reserved, kind, count = struct.unpack_from("<HHH", ico, 0)
    assert (reserved, kind) == (0, 1), "not an icon file"
    out = []
    for i in range(count):
        w, h, colours, _, planes, bits, size, offset = struct.unpack_from("<BBBBHHII", ico, 6 + 16 * i)
        assert colours == 0 and planes == 1 and bits == 32
        out.append((w or 256, h or 256, ico[offset:offset + size]))
    return out


def decode(image):
    """An entry's pixels as rows of (r, g, b, a), top row first: a PNG, or a 32-bit BMP with its mask."""
    if image[:8] == b"\x89PNG\r\n\x1a\n":
        pos, idat, width, height = 8, b"", 0, 0
        while pos < len(image):
            length, tag = struct.unpack_from(">I4s", image, pos)
            body = image[pos + 8:pos + 8 + length]
            if tag == b"IHDR":
                width, height, depth, colour = struct.unpack_from(">IIBB", body)
                assert (depth, colour) == (8, 6), "an 8-bit RGBA PNG"
            elif tag == b"IDAT":
                idat += body
            pos += 12 + length
        raw = zlib.decompress(idat)
        stride = width * 4 + 1
        rows = []
        for y in range(height):
            assert raw[y * stride] == 0, "rows are written unfiltered"
            line = raw[y * stride + 1:(y + 1) * stride]
            rows.append([tuple(line[x * 4:x * 4 + 4]) for x in range(width)])
        return rows
    header, width, height2, planes, bits, compression = struct.unpack_from("<IiiHHI", image, 0)
    assert (header, planes, bits, compression) == (40, 1, 32, 0)
    height = height2 // 2
    rows = []
    for y in range(height):
        start = 40 + (height - 1 - y) * width * 4  # bottom row first
        rows.append([(image[start + x * 4 + 2], image[start + x * 4 + 1], image[start + x * 4], image[start + x * 4 + 3])
                     for x in range(width)])
    # The AND mask, after the colours: set where the pixel is wholly transparent.
    mask_stride = ((width + 31) // 32) * 4
    mask = 40 + width * height * 4
    for y in range(height):
        row = image[mask + (height - 1 - y) * mask_stride:]
        for x in range(width):
            masked = row[x // 8] >> (7 - x % 8) & 1
            assert masked == (rows[y][x][3] == 0), f"the mask disagrees with alpha at {x},{y}"
    return rows


def hex_rgb(colour):
    return tuple(int(colour[i:i + 2], 16) for i in (1, 3, 5))


def close(a, b, within=24):
    return all(abs(x - y) <= within for x, y in zip(a, b))


class Coverage(unittest.TestCase):
    """The rasteriser: how much of each pixel a shape covers, as Windows would draw it smooth."""

    def test_a_square_on_whole_pixels_covers_them_wholly_and_nothing_else(self):
        cov = draw.coverage([[(1, 1), (3, 1), (3, 3), (1, 3)]], 4)
        self.assertEqual([[round(c, 3) for c in row] for row in cov],
                         [[0, 0, 0, 0], [0, 1, 1, 0], [0, 1, 1, 0], [0, 0, 0, 0]])

    def test_an_edge_through_the_middle_of_a_pixel_covers_half_of_it(self):
        cov = draw.coverage([[(0.5, 0), (2, 0), (2, 2), (0.5, 2)]], 2)
        self.assertAlmostEqual(cov[0][0], 0.5, places=3)
        self.assertAlmostEqual(cov[1][1], 1, places=3)
        cov = draw.coverage([[(0, 0.5), (2, 0.5), (2, 2), (0, 2)]], 2)
        self.assertAlmostEqual(cov[0][1], 0.5, places=2)

    def test_a_diagonal_covers_half_of_each_pixel_it_crosses(self):
        cov = draw.coverage([[(0, 0), (4, 4), (0, 4)]], 4)
        for i in range(4):
            self.assertAlmostEqual(cov[i][i], 0.5, places=2)
        self.assertAlmostEqual(sum(map(sum, cov)), 8, places=2)

    def test_the_shapes_of_one_layer_are_filled_by_the_nonzero_rule_as_svg_fills_them(self):
        # Two overlapping squares in one layer are covered once, not twice.
        cov = draw.coverage([[(0, 0), (2, 0), (2, 2), (0, 2)], [(1, 1), (3, 1), (3, 3), (1, 3)]], 3)
        self.assertAlmostEqual(cov[1][1], 1, places=3)
        self.assertAlmostEqual(sum(map(sum, cov)), 7, places=3)


class AppIcon(unittest.TestCase):
    """The .ico on Ferrolight.exe and its windows: the dark icon, Heat on near-black, at every size Windows asks for."""

    @classmethod
    def setUpClass(cls):
        cls.ico = draw.app_ico()
        cls.images = {w: decode(image) for w, _, image in entries(cls.ico)}

    def test_it_holds_every_size_the_shell_draws_at_100_to_200_percent(self):
        self.assertEqual([(w, h) for w, h, _ in entries(self.ico)],
                         [(s, s) for s in (16, 20, 24, 32, 40, 48, 64, 256)])
        for size, rows in self.images.items():
            self.assertEqual((len(rows), len(rows[0])), (size, size))

    def test_the_largest_is_a_png_and_the_rest_bitmaps(self):
        for w, _, image in entries(self.ico):
            self.assertEqual(image[:4] == b"\x89PNG", w == 256, w)

    def test_the_tile_is_near_black_with_its_corners_cut_away(self):
        for size, rows in self.images.items():
            self.assertEqual(rows[0][0][3], 0, size)
            self.assertEqual(rows[-1][-1][3], 0, size)
            # Inside the tile, left of the F.
            r, g, b, a = rows[size // 2][max(1, size // 12)]
            self.assertEqual(a, 255, size)
            self.assertTrue(close((r, g, b), hex_rgb(draw.NEAR_BLACK), 2), (size, (r, g, b)))

    def test_the_f_rises_from_ember_to_molten_and_its_foot_is_molten(self):
        rows = self.images[256]
        t = draw.placer(256, draw.ICON_WIDTH)
        # Inside the top bar near its right end, and the middle stem near its foot.
        top = rows[round(t(80, 12)[1])][round(t(80, 12)[0])]
        stem = rows[round(t(44, 94)[1])][round(t(44, 94)[0])]
        self.assertGreater(top[1], stem[1] + 40, "greener, nearer Molten, at the upper right")
        self.assertTrue(close(top[:3], hex_rgb(draw.MOLTEN), 60), top)
        self.assertTrue(close(stem[:3], hex_rgb(draw.EMBER), 60), stem)
        foot = rows[round(t(12, 82)[1])][round(t(12, 82)[0])]
        self.assertTrue(close(foot[:3], hex_rgb(draw.MOLTEN), 2), foot)

    def test_every_size_is_drawn_from_the_same_picture(self):
        # The share of the tile the F and its foot cover stays the same at every size.
        def lit(rows):
            return sum(1 for row in rows for r, g, b, a in row if a > 128 and r > 120) / len(rows) ** 2
        big = lit(self.images[256])
        for size in (16, 24, 32, 48):
            self.assertAlmostEqual(lit(self.images[size]), big, delta=0.06)

    def test_the_file_in_the_repository_is_the_one_draw_py_writes(self):
        self.assertEqual((BRAND / "icon/ferrolight.ico").read_bytes(), self.ico)


class TrayGlyph(unittest.TestCase):
    """The tray glyph: the F and its parallelogram in one colour, dark for a light taskbar and white for a dark one."""

    @classmethod
    def setUpClass(cls):
        cls.ico = {theme: draw.tray_ico(theme) for theme in ("light", "dark")}

    def test_both_hold_every_size_the_notification_area_draws_at_100_to_300_percent(self):
        for ico in self.ico.values():
            self.assertEqual([(w, h) for w, h, _ in entries(ico)],
                             [(s, s) for s in (16, 20, 24, 32, 40, 48)])

    def test_each_is_one_colour_on_transparency(self):
        for theme, colour in (("light", (0, 0, 0)), ("dark", (255, 255, 255))):
            for w, _, image in entries(self.ico[theme]):
                rows = decode(image)
                drawn = [p for row in rows for p in row if p[3] > 0]
                self.assertTrue(drawn, (theme, w))
                # Transparent pixels too: Windows scales an icon to a size it lacks without
                # premultiplying, so a black there would darken the white glyph's edges.
                self.assertTrue(all(p[:3] == colour for row in rows for p in row), (theme, w))
                self.assertTrue(any(p[3] == 255 for p in drawn), (theme, w))
                self.assertEqual(rows[0][0][3], 0)

    def test_the_two_are_the_same_shape(self):
        for (_, _, light), (_, _, dark) in zip(entries(self.ico["light"]), entries(self.ico["dark"])):
            self.assertEqual([[p[3] for p in row] for row in decode(light)],
                             [[p[3] for p in row] for row in decode(dark)])

    def test_the_f_keeps_a_pixel_clear_on_each_side_at_16(self):
        rows = decode(entries(self.ico["light"])[0][2])
        columns = [x for row in rows for x, p in enumerate(row) if p[3] > 0]
        self.assertGreaterEqual(min(columns), 1)
        self.assertLessEqual(max(columns), 14)

    def test_the_files_in_the_repository_are_the_ones_draw_py_writes(self):
        for theme, ico in self.ico.items():
            self.assertEqual((BRAND / f"glyph/tray-glyph-{theme}.ico").read_bytes(), ico, theme)


class WordmarkForWindows(unittest.TestCase):
    """The wordmark's SVG as the paths the Windows app reads: absolute M, L, C and Z only (#157)."""

    def test_level_and_upright_lines_are_written_as_lines(self):
        self.assertEqual(draw.xaml_path("M1 2H5V7.5Z"), "F1 M1 2 L5 2 L5 7.5 Z")

    def test_a_curve_is_kept_and_what_follows_it_starts_at_its_end(self):
        self.assertEqual(draw.xaml_path("M0 0C1 1 2 2 3 4H9Z"), "F1 M0 0 C1 1 2 2 3 4 L9 4 Z")

    def test_the_droplets_half_circle_is_two_quarters(self):
        self.assertEqual(draw.xaml_path("M42 10 A21 21 0 0 1 0 10 Z"),
                         "F1 M42 10 C42 21.598 32.598 31 21 31 C9.402 31 0 21.598 0 10 Z")

    def test_the_file_in_the_repository_is_the_one_draw_py_writes(self):
        written = (BRAND.parent / "windows/src/Ferrolight.Shell/WordmarkDrawing.cs").read_text()
        self.assertEqual(written, draw.csharp_wordmark())


class Reproducible(unittest.TestCase):
    def test_drawing_twice_writes_the_same_bytes(self):
        self.assertEqual(draw.app_ico(), draw.app_ico())
        self.assertEqual(draw.tray_ico("dark"), draw.tray_ico("dark"))


if __name__ == "__main__":
    unittest.main()
