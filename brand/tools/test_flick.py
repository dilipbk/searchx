#!/usr/bin/env python3
"""Tests of flick.py, the script that draws Flick (ADR 0013, issue #194).

Run from the repository root:

    python3 -m unittest discover -s brand/tools -p "test_*.py"
"""
import math
import re
import unittest
import xml.etree.ElementTree as ET

import flick

SVG = "{http://www.w3.org/2000/svg}"


def points_on(segments, steps=24):
    """Points along a normalised path, every curve sampled."""
    out = []
    pen = None
    for seg in segments:
        op = seg[0]
        if op in ("M", "L"):
            pen = seg[1:]
            out.append(pen)
        elif op == "C":
            x0, y0 = pen
            x1, y1, x2, y2, x3, y3 = seg[1:]
            for i in range(1, steps + 1):
                t = i / steps
                u = 1 - t
                out.append((u ** 3 * x0 + 3 * u * u * t * x1 + 3 * u * t * t * x2 + t ** 3 * x3,
                            u ** 3 * y0 + 3 * u * u * t * y1 + 3 * u * t * t * y2 + t ** 3 * y3))
            pen = (x3, y3)
    return out


def bounds(segments):
    pts = points_on(segments, 200)
    xs = [p[0] for p in pts]
    ys = [p[1] for p in pts]
    return min(xs), min(ys), max(xs), max(ys)


class PathData(unittest.TestCase):
    """Every path is written as absolute M, L, C and Z, which Core Graphics,
    XAML and SVG all read the same way."""

    def test_relative_lines_and_implicit_repeats_become_absolute(self):
        self.assertEqual(flick.parse("M52 138 l-13 15"), [("M", 52, 138), ("L", 39, 153)])
        self.assertEqual(flick.parse("M10 25 h22 M10 34 h16"),
                         [("M", 10, 25), ("L", 32, 25), ("M", 10, 34), ("L", 26, 34)])
        self.assertEqual(flick.parse("M22 22 V12"), [("M", 22, 22), ("L", 22, 12)])
        star = flick.parse("M22 7 l4.4 9 9.8 1.4 z")
        self.assertEqual(star[0], ("M", 22, 7))
        self.assertAlmostEqual(star[1][1], 26.4)
        self.assertAlmostEqual(star[2][1], 36.2)
        self.assertAlmostEqual(star[2][2], 17.4)
        self.assertEqual(star[3], ("Z",))

    def test_a_quadratic_becomes_the_same_curve_as_a_cubic(self):
        (_, (_, x1, y1, x2, y2, x, y)) = flick.parse("M93 145 q7 7 14 0")
        # Control points two thirds of the way to the quadratic's control point.
        self.assertAlmostEqual(x1, 93 + 2 / 3 * 7)
        self.assertAlmostEqual(y1, 145 + 2 / 3 * 7)
        self.assertAlmostEqual(x2, 107 + 2 / 3 * -7)
        self.assertAlmostEqual(y2, 145 + 2 / 3 * 7)
        self.assertEqual((x, y), (107, 145))

    def test_the_flames_round_base_stays_on_its_circle(self):
        segs = flick.parse("M152 128 A52 52 0 0 1 48 128")
        pts = points_on(segs)
        for x, y in pts:
            self.assertAlmostEqual(math.hypot(x - 100, y - 128), 52, delta=0.02)
        self.assertGreater(max(y for _, y in pts), 179.9)  # it bulges down, not up

    def test_circles_ellipses_and_rounded_rectangles_are_closed_paths(self):
        for segs in (flick.circle(22, 22, 14), flick.ellipse(84, 126, 11, 13),
                     flick.rounded_rect(0, 0, 44, 44, 10)):
            self.assertEqual(segs[0][0], "M")
            self.assertEqual(segs[-1], ("Z",))
        for x, y in points_on(flick.ellipse(84, 126, 11, 13)):
            self.assertAlmostEqual(((x - 84) / 11) ** 2 + ((y - 126) / 13) ** 2, 1, delta=0.002)
        self.assertEqual(tuple(round(v, 3) for v in bounds(flick.rounded_rect(8, 9, 28, 7, 3))),
                         (8, 9, 36, 16))

    def test_numbers_are_written_short_and_the_same_every_time(self):
        self.assertEqual(flick.d([("M", 100.0, 26.0), ("L", 39.00004, 153.5), ("Z",)]),
                         "M100 26 L39 153.5 Z")
        self.assertEqual(flick.num(-0.0), "0")
        self.assertEqual(flick.num(2 / 3), "0.667")


class Drawing(unittest.TestCase):
    """The geometry of the prototype the owner chose, in a 200 × 200 box."""

    def test_the_flame_fills_its_box_from_the_tip_to_the_round_base(self):
        x0, y0, x1, y1 = bounds(flick.PARTS["body"].segments)
        self.assertAlmostEqual(x0, 48, delta=0.05)
        self.assertAlmostEqual(y0, 26, delta=0.05)
        self.assertAlmostEqual(x1, 152, delta=0.05)
        self.assertAlmostEqual(y1, 180, delta=0.05)
        self.assertEqual(flick.PARTS["body"].fill, "flame")
        self.assertEqual(flick.ANCHORS["flicker"], (100, 180))

    def test_every_part_that_moves_is_its_own_path(self):
        for name in ("body", "eyeLeft", "eyeRight", "pupils", "glints", "armRightRaised",
                     "zLarge", "zSmall"):
            self.assertIn(name, flick.PARTS)
        self.assertIn("clockHand", [p.name for p in flick.SIGNS["clock"]])

    def test_the_pupils_rest_below_the_eyes_centres_and_the_glints_up_and_left_of_them(self):
        self.assertEqual(flick.PUPILS, ((84, 127), (116, 127)))
        self.assertEqual(flick.PUPIL_TRAVEL, 4)
        x0, y0, x1, y1 = bounds(flick.PARTS["glints"].segments)
        self.assertAlmostEqual((x0 + 2.2, y0 + 2.2), (82, 124))
        self.assertAlmostEqual((x1 - 2.2, y1 - 2.2), (114, 124))

    def test_the_pupils_never_leave_the_whites_of_the_eyes_when_turned_4_px_any_way(self):
        r = 6.05
        for k in range(16):
            a = 2 * math.pi * k / 16
            dx, dy = 4 * math.cos(a), 4 * math.sin(a)
            for (px, py), ex in zip(flick.PUPILS, (84, 116)):
                for j in range(16):
                    b = 2 * math.pi * j / 16
                    x = px + dx + r * math.cos(b)
                    y = py + dy + r * math.sin(b)
                    self.assertLessEqual(((x - ex) / 11) ** 2 + ((y - 126) / 13) ** 2, 1.0)

    def test_the_raised_arm_holds_the_signs_card_at_its_hand(self):
        hand = flick.PARTS["armRightRaised"].segments[-1][1:]
        self.assertEqual(hand, (163, 120))
        x0, y0, x1, y1 = bounds(flick.SIGN_CARD.segments)
        self.assertEqual((round(x0, 3), round(y0, 3), round(x1, 3), round(y1, 3)),
                         (141, 74, 185, 118))
        self.assertEqual(flick.ANCHORS["wave"], (148, 138))

    def test_every_sign_of_adr_0013_is_drawn_inside_its_card(self):
        self.assertEqual(list(flick.SIGNS), ["slash", "equals", "percent", "coin", "clock",
                                             "initials", "menu", "number", "clipboard", "star",
                                             "tab", "eye", "keyword", "hotkey",
                                             "snippet", "window"])
        for name, parts in flick.SIGNS.items():
            for part in parts:
                x0, y0, x1, y1 = bounds(part.segments)
                pad = part.width / 2
                self.assertGreaterEqual(x0 - pad, 141, (name, part.name))
                self.assertGreaterEqual(y0 - pad, 74, (name, part.name))
                self.assertLessEqual(x1 + pad, 185, (name, part.name))
                self.assertLessEqual(y1 + pad, 118, (name, part.name))

    def test_the_clocks_hand_turns_about_the_clocks_centre(self):
        self.assertEqual(flick.ANCHORS["clockHand"], (163, 96))
        hand = [p for p in flick.SIGNS["clock"] if p.name == "clockHand"][0]
        self.assertEqual(hand.segments, [("M", 163, 96), ("L", 163, 86)])

    def test_text_on_a_sign_is_a_path_centred_on_its_anchor(self):
        for sign in ("percent", "initials", "number", "tab"):
            (part,) = [p for p in flick.SIGNS[sign] if p.name.endswith("Text")]
            x0, _, x1, _ = bounds(part.segments)
            self.assertAlmostEqual((x0 + x1) / 2, 163, delta=1.5, msg=sign)
        (dollar,) = [p for p in flick.SIGNS["coin"] if p.name == "coinText"]
        self.assertEqual(dollar.fill, "#FFFFFF")

    def test_the_zs_sit_up_and_right_of_the_sleeping_head(self):
        x0, _, _, y1 = bounds(flick.PARTS["zLarge"].segments)
        self.assertAlmostEqual(x0, 150, delta=2)
        self.assertAlmostEqual(y1, 40, delta=0.5)
        x0, _, _, y1 = bounds(flick.PARTS["zSmall"].segments)
        self.assertAlmostEqual(x0, 168, delta=2)
        self.assertAlmostEqual(y1, 22, delta=0.5)

    def test_poses_draw_the_face_and_arm_they_name(self):
        names = lambda parts: [p.name for p in parts]
        rest = names(flick.compose("awake", "rest", None))
        self.assertEqual(rest[:4], ["shadow", "body", "highlight", "armLeft"])
        self.assertIn("armRightRest", rest)
        self.assertIn("pupils", rest)
        asleep = names(flick.compose("asleep", "rest", None))
        self.assertIn("zLarge", asleep)
        self.assertNotIn("pupils", asleep)
        star = names(flick.compose("beaming", "raised", "star"))
        self.assertIn("beamMouth", star)
        self.assertIn("armRightRaised", star)
        self.assertEqual(star[-2:], ["signCard", "star"])


class Svg(unittest.TestCase):
    def test_each_svg_names_its_parts_by_id(self):
        text = flick.pose_svg(flick.compose("awake", "raised", "clock"))
        root = ET.fromstring(text)
        self.assertEqual(root.get("viewBox"), "0 0 200 200")
        ids = [e.get("id") for e in root.iter(SVG + "path")]
        for name in ("body", "eyeLeft", "eyeRight", "pupils", "armRightRaised", "clockHand"):
            self.assertIn(name, ids)
        self.assertNotIn("<text", text)

    def test_the_flame_and_heat_gradients_follow_each_shapes_own_box(self):
        root = ET.fromstring(flick.pose_svg(flick.compose("beaming", "raised", "star")))
        grads = {g.get("id"): g for g in root.iter(SVG + "linearGradient")}
        self.assertEqual([(s.get("offset"), s.get("stop-color")) for s in grads["flame"]],
                         [("0", "#F5A524"), ("1", "#D9481F")])
        self.assertEqual((grads["flame"].get("x2"), grads["flame"].get("y2")), ("0", "1"))
        self.assertEqual([(s.get("offset"), s.get("stop-color")) for s in grads["heat"]],
                         [("0", "#D9481F"), ("1", "#F5A524")])
        self.assertEqual((grads["heat"].get("x2"), grads["heat"].get("y2")), ("1", "1"))


class Platforms(unittest.TestCase):
    def test_swift_and_csharp_carry_every_part_and_sign(self):
        swift = flick.swift_source()
        cs = flick.csharp_source()
        for name in list(flick.PARTS) + ["signCard"]:
            self.assertIn(f"static let {name} = Part(", swift)
            self.assertIn(f"Part {name[0].upper() + name[1:]} =", cs)
        for sign in flick.SIGNS:
            self.assertIn(f"case .{sign}: [", swift)
        self.assertIn("Generated by brand/tools/flick.py", swift)
        self.assertIn("Generated by brand/tools/flick.py", cs)

    def test_windows_path_data_is_the_svgs_with_the_nonzero_fill_rule(self):
        cs = flick.csharp_source()
        body = flick.d(flick.PARTS["body"].segments)
        self.assertIn(f'"F1 {body}"', cs)
        self.assertRegex(body, r"^M[0-9 .\-LCZ]+$")


if __name__ == "__main__":
    unittest.main()
