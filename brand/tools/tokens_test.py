#!/usr/bin/env python3
"""Tests of tokens.py, which checks the design tokens against the rulebook.

Run by hand from the repository root; CI does not run them (its pattern is
test_*.py):

    python3 -m unittest discover -s brand/tools -p "tokens_test.py"
"""
import copy
import unittest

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

    def test_colour_components_must_match_hex(self):
        tree = copy.deepcopy(self.tree)
        tree["color"]["ember"]["$value"]["components"][0] = 0.5
        with self.assertRaises(ValueError):
            tokens.checks(tokens.flatten(tree))


if __name__ == "__main__":
    unittest.main()
