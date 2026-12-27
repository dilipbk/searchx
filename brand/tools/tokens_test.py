#!/usr/bin/env python3
"""Tests of tokens.py, which checks the design tokens against the rulebook.

Run by hand from the repository root; CI does not run them (its pattern is
test_*.py):

    python3 -m unittest discover -s brand/tools -p "tokens_test.py"
"""
import copy
import unittest
import xml.etree.ElementTree as ET

import tokens


def failing(tree):
    """The must rules that fail for a token tree."""
    flat = tokens.flatten(tree)
    return {c.rule for c in tokens.checks(flat) if c.level == "must" and not c.ok}


class TokensTest(unittest.TestCase):
    def setUp(self):
        import json
        with open(tokens.SOURCE, encoding="utf-8") as f:
            self.tree = json.load(f)
        self.tokens = tokens.flatten(self.tree)

    def test_every_must_rule_holds(self):
        self.assertEqual(failing(self.tree), set())

    def test_the_reference_is_current(self):
        written = tokens.REFERENCE.read_text(encoding="utf-8")
        self.assertEqual(written, tokens.reference(self.tokens, tokens.checks(self.tokens)))

    def test_contrast_matches_wcag(self):
        self.assertAlmostEqual(tokens.contrast([0, 0, 0], [1, 1, 1]), 21)
        self.assertAlmostEqual(tokens.contrast([0.5] * 3, [0.5] * 3), 1)
        # Ember on white, as ADR 0010 measured it: above 3:1 for non-text use.
        self.assertAlmostEqual(tokens.contrast(tokens.rgb(self.tokens, "color.ember"), [1, 1, 1]), 4.29, places=2)

    def test_groups_give_their_type(self):
        self.assertEqual(self.tokens["space.u4"]["$type"], "dimension")
        self.assertEqual(self.tokens["opacity.text.primary"]["$type"], "number")

    def test_aliases_resolve(self):
        self.assertEqual(tokens.px(self.tokens, "panel.inset"), 8)
        self.assertEqual(tokens.resolve(self.tokens, "color.heat")["hex"], "#d9481f")

    def test_an_alias_loop_is_refused(self):
        tree = {"a": {"$value": "{b}"}, "b": {"$value": "{a}"}}
        with self.assertRaises(ValueError):
            tokens.resolve(tokens.flatten(tree), "a")

    def test_a_space_off_the_grid_fails(self):
        tree = copy.deepcopy(self.tree)
        tree["space"]["u3"]["$value"]["value"] = 10
        self.assertIn("G1", failing(tree))

    def test_a_drop_not_concentric_with_the_panel_fails(self):
        tree = copy.deepcopy(self.tree)
        tree["macos"]["radius"]["panel"]["$value"]["value"] = 26
        self.assertTrue({"S1", "S2"} <= failing(tree))

    def test_names_out_of_line_with_the_query_fail(self):
        tree = copy.deepcopy(self.tree)
        tree["panel"]["rowPadding"]["$value"] = "{space.u3}"
        self.assertTrue({"L1", "L2"} <= failing(tree))

    def test_a_type_step_too_close_fails(self):
        tree = copy.deepcopy(self.tree)
        tree["macos"]["font"]["secondary"]["$value"]["value"] = 11
        self.assertIn("T2", failing(tree))

    def test_a_size_off_fluents_ramp_fails(self):
        tree = copy.deepcopy(self.tree)
        tree["windows"]["font"]["body"]["$value"]["value"] = 15
        self.assertIn("T3", failing(tree))

    def test_faint_text_too_faint_fails(self):
        tree = copy.deepcopy(self.tree)
        tree["opacity"]["text"]["faint"]["$value"] = 0.4
        self.assertIn("C2", failing(tree))

    def test_faint_text_too_faint_for_increase_contrast_fails(self):
        # There faint text is drawn at the secondary strength, and needs 7:1.
        tree = copy.deepcopy(self.tree)
        tree["opacity"]["text"]["secondary"]["$value"] = 0.6
        self.assertIn("C9", failing(tree))

    def test_a_faint_drop_edge_fails(self):
        # At 60%, as the drop was first drawn, its edge reads 2.3:1 on a light
        # ground, under the 3:1 a state's indicator needs (WCAG 1.4.11).
        tree = copy.deepcopy(self.tree)
        tree["opacity"]["drop"]["edge"]["$value"] = 0.6
        self.assertIn("C8", failing(tree))

    def test_the_secondary_grey_needs_the_veil(self):
        # Without the veil, the grey nearly disappears over a bright wallpaper,
        # as was found on a Mac (LegibilityTests).
        tree = copy.deepcopy(self.tree)
        tree["opacity"]["veil"]["dark"]["$value"] = 0
        self.assertIn("C1", failing(tree))

    def test_the_dark_veil_can_be_no_lighter_a_grey(self):
        # The lighter the grey, the nearer the system's own glass; at 0.18 Heat
        # and the paths no longer read over a white wallpaper (ADR 0017).
        tree = copy.deepcopy(self.tree)
        tree["opacity"]["veil"]["darkLevel"]["$value"] = 0.18
        self.assertIn("C4", failing(tree))

    def test_heat_needs_the_stronger_light_veil(self):
        # At 0.6, the veil first laid, the glass over a black wallpaper leaves a
        # ground of 213 on a Mac, where Ember reads 2.92:1 (#217, ADR 0015).
        tree = copy.deepcopy(self.tree)
        tree["opacity"]["veil"]["light"]["$value"] = 0.6
        self.assertIn("C4", failing(tree))

    def test_the_glass_lets_through_what_was_measured(self):
        # On a Mac in light appearance the glass alone turns a black wallpaper
        # to 150, so with the 0.6 veil the Panel showed 213 over black.
        light = [step / 255 for step in tokens.through("light")]
        self.assertEqual(round(tokens.over([1.0], 0.6, [light[0]])[0] * 255), 213)
        self.assertEqual(light[-1], 1.0)

    def test_a_colour_of_code_too_faint_fails(self):
        # The blue of number in light appearance, a little lighter.
        tree = copy.deepcopy(self.tree)
        tree["color"]["code"]["number"]["$value"] = {
            "colorSpace": "srgb", "components": [0.0627, 0.451, 0.6275], "hex": "#1073a0"}
        self.assertIn("C10", failing(tree))

    def test_colour_components_must_match_hex(self):
        tree = copy.deepcopy(self.tree)
        tree["color"]["ember"]["$value"]["components"][0] = 0.5
        with self.assertRaises(ValueError):
            tokens.checks(tokens.flatten(tree))



class CodeTest(unittest.TestCase):
    """The code tokens.py writes for each interface (ADR 0014)."""

    def setUp(self):
        import json
        with open(tokens.SOURCE, encoding="utf-8") as f:
            self.tree = json.load(f)
        self.tokens = tokens.flatten(self.tree)

    def test_the_code_is_current(self):
        for path, source in tokens.code(self.tree).items():
            self.assertEqual(path.read_text(encoding="utf-8"), source, path)

    def test_each_file_says_it_is_generated(self):
        for source in tokens.code(self.tree).values():
            self.assertIn("Generated by brand/tools/tokens.py", source.splitlines()[0] + source.splitlines()[1])

    def test_primitives_are_the_grid_and_the_raw_colours(self):
        for path in ("base.unit", "space.u2", "space.half", "color.ember", "color.paper"):
            self.assertTrue(tokens.primitive(self.tokens, path), path)
        for path in ("color.heat", "color.code.comment", "panel.inset", "opacity.tile.light", "macos.radius.drop", "budget.core"):
            self.assertFalse(tokens.primitive(self.tokens, path), path)

    def test_every_semantic_and_platform_token_is_written_and_no_primitive(self):
        swift, csharp = tokens.swift_source(self.tree), tokens.csharp_source(self.tree)
        for path in self.tokens:
            semantic = not tokens.primitive(self.tokens, path)
            self.assertEqual(f"(`{path}`)" in swift, semantic and not path.startswith("windows."), path)
            self.assertEqual(f"(<c>{path}</c>)" in csharp, semantic and not path.startswith("macos."), path)

    def test_a_changed_token_changes_the_code(self):
        tree = copy.deepcopy(self.tree)
        tree["panel"]["width"]["$value"]["value"] = 700
        tree["space"]["u2"]["$value"]["value"] = 12
        swift, csharp = tokens.swift_source(tree), tokens.csharp_source(tree)
        self.assertIn("public static let width: CGFloat = 700\n", swift)
        self.assertIn("public const double Width = 700;", csharp)
        # An alias follows the token it names.
        self.assertIn("public static let inset: CGFloat = 12\n", swift)
        self.assertIn("public const double Inset = 12;", csharp)

    def test_values_take_each_platforms_form(self):
        swift = tokens.swift_source(self.tree)
        for line in ("public static let response: TimeInterval = 0.3\n",
                     "public static let dampingRatio: Double = 0.78\n",
                     "public static let visibleRows: Int = 8\n",
                     "public static let emphasis: NSFont.Weight = .semibold\n",
                     "public static let body: CGFloat = 15\n",
                     "public static let keystroke: TimeInterval = 0.016\n"):
            self.assertIn(line, swift)
        csharp = tokens.csharp_source(self.tree)
        for line in ("public static readonly TimeSpan Response = TimeSpan.FromMilliseconds(300);",
                     "public const double DampingRatio = 0.78;",
                     "public const int VisibleRows = 8;",
                     "public const ushort Emphasis = 600;",
                     "public const double Body = 14;"):
            self.assertIn(line, csharp)

    def test_a_colour_comes_out_in_each_appearance(self):
        swift = tokens.swift_source(self.tree)
        self.assertIn("public static let light: UInt32 = 0xD9481F\n", swift)
        self.assertIn("public static let dark: UInt32 = 0xF5A524\n", swift)
        self.assertIn("public static var contrast: NSColor { .controlAccentColor }\n", swift)
        csharp = tokens.csharp_source(self.tree)
        self.assertIn("public const uint Light = 0xFFD9481F;", csharp)
        self.assertIn("public const uint Dark = 0xFFF5A524;", csharp)
        self.assertIn('public const string Contrast = "SystemColorHighlightColor";', csharp)

    def test_xaml_gives_heat_in_each_theme(self):
        x = "{http://schemas.microsoft.com/winfx/2006/xaml}Key"
        root = ET.fromstring(tokens.xaml_source(self.tree))
        themes = {d.get(x): d for d in root.iter() if d.tag.endswith("ResourceDictionary") and d.get(x)}
        self.assertEqual(set(themes), {"Light", "Dark", "HighContrast"})

        def heat(theme):
            return next(e for e in themes[theme] if e.get(x) == "HeatColor")
        self.assertEqual(heat("Light").text, "#FFD9481F")
        self.assertEqual(heat("Dark").text, "#FFF5A524")
        self.assertEqual(heat("HighContrast").get("ResourceKey"), "SystemColorHighlightColor")

    def test_the_colours_of_code_come_out_by_their_own_names(self):
        swift, xaml = tokens.swift_source(self.tree), tokens.xaml_source(self.tree)
        self.assertIn("public enum Comment {", swift)
        self.assertIn("public static var contrast: NSColor { .labelColor }\n", swift)
        self.assertIn("public const uint Dark = 0xFFB7E6C6;", tokens.csharp_source(self.tree))
        self.assertIn('<Color x:Key="CodeCommentColor">#FF42684F</Color>', xaml)
        self.assertIn('<StaticResource x:Key="CodeCommentColor" ResourceKey="SystemColorWindowTextColor" />', xaml)


if __name__ == "__main__":
    unittest.main()
