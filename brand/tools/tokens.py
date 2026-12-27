#!/usr/bin/env python3
"""Checks Ferrolight's design tokens against the rulebook and writes their reference.

brand/tokens/ferrolight.tokens.json is the one source of every colour, space,
size, radius, type size, opacity, motion and time budget the interfaces draw
with, in the Design Tokens Community Group format (2025.10). This script
resolves its aliases, checks the rules of docs/design/RULEBOOK.md that can be
computed (the grid, concentric corners, one text column, the type ramps,
contrast over the Panel's glass, the time budgets), and writes the reference,
docs/design/tokens.md, and the tokens as code for each interface: Swift for the
Mac, C# and a XAML resource dictionary for Windows. Run from the repository root:

    python3 brand/tools/tokens.py

It exits with 1 when a rule marked "must" fails. A rule marked "watch" is
reported in the reference and does not fail. It is run by hand after a token
changes; CI does not run it.
"""
import json
import sys
from collections import namedtuple
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / "brand/tokens/ferrolight.tokens.json"
REFERENCE = ROOT / "docs/design/tokens.md"
SWIFT = ROOT / "macos/Sources/FerrolightKit/Tokens.swift"
CSHARP = ROOT / "windows/src/Ferrolight.Shell/Tokens.cs"
XAML = ROOT / "windows/src/Ferrolight.App/Tokens.xaml"
NS = "io.github.dilipbk.ferrolight"

# Fluent 2's type ramp for Windows: Caption, Body, Body Large, Subtitle, Title,
# Title Large, Display (docs/research/notes/design_systems_and_tokens.md).
FLUENT_RAMP = (12, 14, 18, 20, 28, 40, 68)

# The greys, 0 to 255, the Panel's glass shows a wallpaper as before the veil, as
# LegibilityTests models them. Dark: up to 80% of white, measured on a screenshot
# over a bright beach photo. Light: from 150 over black to white, measured with
# `FerrolightSnapshots --glass` on a Mac (glass-over-black-light.png showed 213
# under the 0.6 veil, #217): the glass itself whitens what is behind it.
GLASS = {"light": (150, 255), "dark": (0, 204)}


def through(appearance):
    """Every grey, 0 to 255, the glass can show a wallpaper as in `appearance`."""
    darkest, brightest = GLASS[appearance]
    return range(darkest, brightest + 1)

# The groups whose dimensions are layout and must sit on the grid (rule G1).
GRID_GROUPS = ("space.", "panel.", "macos.field.", "macos.radius.", "windows.radius.")

Check = namedtuple("Check", "rule level what value limit ok")


# --- Reading ------------------------------------------------------------------

def load(path=SOURCE):
    with open(path, encoding="utf-8") as f:
        return flatten(json.load(f))


def flatten(tree, prefix="", inherited=None):
    """Every token by its dotted path, each carrying the $type its groups give it."""
    out = {}
    kind = tree.get("$type", inherited)
    for name, node in tree.items():
        if name.startswith("$") or not isinstance(node, dict):
            continue
        path = prefix + name
        if "$value" in node:
            out[path] = dict(node, **{"$type": node.get("$type", kind)})
        else:
            out.update(flatten(node, path + ".", kind))
    return out


def resolve(tokens, path, seen=()):
    """A token's value, its aliases followed."""
    if path in seen:
        raise ValueError(f"alias loop through {path}")
    if path not in tokens:
        raise KeyError(f"no token {path}")
    value = tokens[path]["$value"]
    if is_alias(value):
        return resolve(tokens, alias(value), seen + (path,))
    return value


def extension(tokens, path):
    return tokens[path].get("$extensions", {}).get(NS, {})


def off_grid(tokens, path):
    """Why a dimension is not whole units of the grid, from it or the token it aliases."""
    reason = extension(tokens, path).get("offGrid")
    raw = tokens[path]["$value"]
    if reason is None and is_alias(raw):
        return off_grid(tokens, alias(raw))
    return reason


def px(tokens, path):
    value = resolve(tokens, path)
    if value["unit"] != "px":
        raise ValueError(f"{path} is not in px")
    return value["value"]


def number(tokens, path):
    return resolve(tokens, path)


def ms(tokens, path):
    value = resolve(tokens, path)
    return value["value"] * (1000 if value["unit"] == "s" else 1)


def rgb(tokens, path):
    return channels(resolve(tokens, path), path)


def channels(value, path):
    """A colour value's channels, 0 to 1; `path` names it if they do not match its hex."""
    hexed = value["hex"]
    from_hex = [int(hexed[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    if any(abs(a - b) > 0.5 / 255 for a, b in zip(from_hex, value["components"])):
        raise ValueError(f"{path}: components do not match {hexed}")
    return from_hex


def alias(path):
    """The path of `{path}`."""
    return path[1:-1]


def is_alias(value):
    return isinstance(value, str) and value.startswith("{") and value.endswith("}")


# --- Contrast -------------------------------------------------------------------

def luminance(colour):
    """WCAG 2's relative luminance of an sRGB colour, each channel 0 to 1."""
    linear = [c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4 for c in colour]
    return 0.2126 * linear[0] + 0.7152 * linear[1] + 0.0722 * linear[2]


def contrast(a, b):
    """WCAG 2's contrast ratio, from 1 to 21."""
    la, lb = luminance(a), luminance(b)
    return (max(la, lb) + 0.05) / (min(la, lb) + 0.05)


def over(top, alpha, below):
    """`top` at `alpha` laid over `below`, as the screen blends them."""
    return [t * alpha + b * (1 - alpha) for t, b in zip(top, below)]


def worst_over_glass(tokens, ink, alpha, appearance):
    """The lowest contrast `ink` at `alpha` has with what is behind it, over every
    grey the glass lets through in `appearance`, with the veil between."""
    veil = [1.0 if appearance == "light" else number(tokens, "opacity.veil.darkLevel")] * 3
    strength = number(tokens, f"opacity.veil.{appearance}")
    worst = float("inf")
    for step in through(appearance):
        behind = over(veil, strength, [step / 255] * 3)
        worst = min(worst, contrast(over(ink, alpha, behind), behind))
    return worst


# --- The rules ------------------------------------------------------------------

def checks(tokens):
    out = []

    unit = px(tokens, "base.unit")
    for path, token in tokens.items():
        if token["$type"] != "dimension" or not path.startswith(GRID_GROUPS):
            continue
        value = px(tokens, path)
        reason = off_grid(tokens, path)
        out.append(Check("G1", "must", f"`{path}` is whole units of {unit:g}",
                         f"{value:g}", reason or f"× {unit:g}", value % unit == 0 or bool(reason)))

    for path in tokens:
        ext = extension(tokens, path)
        if "concentric" in ext:
            outer = px(tokens, alias(ext["concentric"]["outer"]))
            inset = px(tokens, alias(ext["concentric"]["inset"]))
            value = px(tokens, path)
            out.append(Check("S1", "must", f"`{path}` is concentric: outer {outer:g} less inset {inset:g}",
                             f"{value:g}", f"{outer - inset:g}", value == outer - inset))
        if "capsuleOf" in ext:
            height = px(tokens, alias(ext["capsuleOf"]))
            value = px(tokens, path)
            out.append(Check("S2", "must", f"`{path}` is a capsule of {height:g}",
                             f"{value:g}", f"{height / 2:g}", value == height / 2))

    field = (px(tokens, "macos.field.leading") + px(tokens, "panel.iconSide")
             + px(tokens, "panel.iconTextGap"))
    row = (px(tokens, "panel.inset") + px(tokens, "panel.rowPadding") + px(tokens, "panel.iconSide")
           + px(tokens, "panel.iconTextGap"))
    out.append(Check("L1", "must", "What is typed and the names below start at one x (macOS)",
                     f"{field:g}", f"{row:g}", field == row))
    glyph = px(tokens, "macos.field.leading") + px(tokens, "panel.iconSide") / 2
    icon = px(tokens, "panel.inset") + px(tokens, "panel.rowPadding") + px(tokens, "panel.iconSide") / 2
    out.append(Check("L2", "must", "The field's glyph and the Results' icons share a centre (macOS)",
                     f"{glyph:g}", f"{icon:g}", glyph == icon))

    sizes = sorted(px(tokens, p) for p, t in tokens.items() if p.startswith("macos.font."))
    for small, large in zip(sizes, sizes[1:]):
        out.append(Check("T2", "must", f"macOS type step {small:g} to {large:g} is at least 1.2×",
                         f"{large / small:.2f}", "1.20", large / small >= 1.2 - 1e-9))
    for path in (p for p in tokens if p.startswith("windows.font.")):
        size = px(tokens, path)
        out.append(Check("T3", "must", f"`{path}` is on Fluent 2's ramp",
                         f"{size:g}", "Fluent", size in FLUENT_RAMP))

    black, white = [0.0] * 3, [1.0] * 3
    for role, limit in (("primary", 4.5), ("secondary", 4.5), ("faint", 3.0)):
        alpha = number(tokens, f"opacity.text.{role}")
        for appearance, ink in (("light", black), ("dark", white)):
            value = worst_over_glass(tokens, ink, alpha, appearance)
            out.append(Check("C1" if limit > 3 else "C2", "must",
                             f"{role} text over the glass, {appearance}, worst wallpaper",
                             f"{value:.2f}", f"{limit:g}", value >= limit))

    # The colours of code are text of their own, drawn solid.
    for path in (p for p in tokens if p.startswith("color.code.")):
        forms = {"light": resolve(tokens, path), "dark": extension(tokens, path)["dark"]}
        for appearance, form in forms.items():
            value = worst_over_glass(tokens, channels(form, path), 1.0, appearance)
            out.append(Check("C10", "must", f"`{path}` over the glass, {appearance}, worst wallpaper",
                             f"{value:.2f}", "4.5", value >= 4.5))

    # Increase Contrast turns on Reduce Transparency, so its grounds are solid.
    # Faint text takes the secondary strength there, and needs WCAG's enhanced contrast.
    alpha = number(tokens, "opacity.text.secondary")
    for ink, grounds in ((black, ("color.paper", "color.white")), (white, ("color.ink", "color.black"))):
        for ground in grounds:
            below = rgb(tokens, ground)
            value = contrast(over(ink, alpha, below), below)
            out.append(Check("C9", "must", f"faint text under Increase Contrast, on `{ground}`",
                             f"{value:.2f}", "7", value >= 7))

    heat = {"light": rgb(tokens, "color.ember"), "dark": rgb(tokens, "color.molten")}
    for appearance, grounds in (("light", ("color.paper", "color.white")), ("dark", ("color.ink", "color.black"))):
        for ground in grounds:
            value = contrast(heat[appearance], rgb(tokens, ground))
            out.append(Check("C3", "must", f"Heat on `{ground}`, {appearance}",
                             f"{value:.2f}", "3", value >= 3))
    edge = number(tokens, "opacity.drop.edge")
    for appearance in ("light", "dark"):
        for what, alpha in (("the caret", 1.0), ("the drop's edge", edge)):
            value = worst_over_glass(tokens, heat[appearance], alpha, appearance)
            out.append(Check("C4", "must", f"Heat as {what} over the glass, {appearance}, worst wallpaper",
                             f"{value:.2f}", "3", value >= 3))

    fill = number(tokens, "opacity.drop.top")
    for appearance, grounds in (("light", ("color.paper", "color.white")), ("dark", ("color.ink", "color.black"))):
        for ground in grounds:
            below = rgb(tokens, ground)
            drawn = over(heat[appearance], edge, below)
            for what, against in (("the Panel", below), ("its fill", over(heat[appearance], fill, below))):
                value = contrast(drawn, against)
                out.append(Check("C8", "must", f"the drop's edge against {what}, on `{ground}`",
                                 f"{value:.2f}", "3", value >= 3))

    order = ("core", "keystroke", "summon", "instant", "progress", "percentDone")
    for a, b in zip(order, order[1:]):
        out.append(Check("B2", "must", f"budget `{a}` is shorter than `{b}`",
                         f"{ms(tokens, f'budget.{a}'):g} ms", f"< {ms(tokens, f'budget.{b}'):g} ms",
                         ms(tokens, f"budget.{a}") < ms(tokens, f"budget.{b}")))
    return out


# --- Code for the interfaces ------------------------------------------------------

GENERATED = "Generated by brand/tools/tokens.py from brand/tokens/ferrolight.tokens.json; do not edit by hand."
PLATFORMS = ("macos", "windows")
MAC_WEIGHTS = {400: "regular", 500: "medium", 600: "semibold", 700: "bold"}


def primitive(tokens, path):
    """A primitive (rulebook, section 4): the grid, and a colour given as a value
    for every appearance. Only other tokens use them, so no code is written for them."""
    return path.startswith(("base.", "space.")) or (
        tokens[path]["$type"] == "color" and "dark" not in extension(tokens, path))


def given(tree, tokens, platform):
    """What one interface is given: the semantic tokens and its platform's own,
    with the platform's group unwrapped. Each entry is a token's path, or a
    group as (name, description, entries)."""
    def entries(node, prefix):
        out = []
        for name, child in node.items():
            if name.startswith("$") or not isinstance(child, dict):
                continue
            path = prefix + name
            if "$value" in child:
                if not primitive(tokens, path):
                    out.append(path)
            elif path in PLATFORMS:
                if path == platform:
                    out.extend(entries(child, path + "."))
            else:
                inner = entries(child, path + ".")
                if inner:
                    out.append((name, child.get("$description"), inner))
        return out
    return entries(tree, "")


def appearances(tokens, path, platform):
    """A colour's light and dark forms as RRGGBB, and the system colour that
    replaces it under Increase Contrast or a contrast theme."""
    forms = extension(tokens, path)
    dark = forms.get("dark", tokens[path]["$value"])
    dark = resolve(tokens, alias(dark)) if is_alias(dark) else dark
    return resolve(tokens, path)["hex"][1:].upper(), dark["hex"][1:].upper(), forms["contrast"][platform]


def num(value):
    return f"{value:g}"


def upper(name):
    return name[0].upper() + name[1:]


def leaf(path):
    return path.rsplit(".", 1)[1]


def described(tokens, path):
    """A written token's description: every one has one (rule P10)."""
    if "$description" not in tokens[path]:
        raise ValueError(f"{path} has no $description")
    return tokens[path]["$description"]


def swift_source(tree):
    tokens = flatten(tree)

    def entries(items, indent):
        out = []
        for item in items:
            if isinstance(item, tuple):
                name, doc, inner = item
                if doc:
                    out.append(f"{indent}/// {doc}")
                out += [f"{indent}public enum {upper(name)} {{", *entries(inner, indent + "    "), f"{indent}}}"]
            else:
                out += token(item, indent)
        return out

    def token(path, indent):
        kind, name = tokens[path]["$type"], leaf(path)
        out = [f"{indent}/// {described(tokens, path)} (`{path}`)"]
        if kind == "color":
            light, dark, contrast = appearances(tokens, path, "macos")
            return out + [f"{indent}public enum {upper(name)} {{",
                          f"{indent}    public static let light: UInt32 = 0x{light}",
                          f"{indent}    public static let dark: UInt32 = 0x{dark}",
                          f"{indent}    public static var contrast: NSColor {{ .{contrast} }}",
                          f"{indent}}}"]
        value = resolve(tokens, path)
        declared = {
            "dimension": lambda: f"CGFloat = {num(px(tokens, path))}",
            "duration": lambda: f"TimeInterval = {num(ms(tokens, path) / 1000)}",
            "fontWeight": lambda: f"NSFont.Weight = .{MAC_WEIGHTS[value]}",
            "number": lambda: f"{'Int' if isinstance(value, int) else 'Double'} = {num(value)}",
        }[kind]()
        return out + [f"{indent}public static let {name}: {declared}"]

    return "\n".join([
        f"// {GENERATED}",
        "",
        "import AppKit",
        "",
        "/// Ferrolight's design tokens for the Mac (ADR 0014): every value the",
        "/// interface draws with, named as in docs/design/RULEBOOK.md. Dimensions are",
        "/// points, durations seconds, colours 0xRRGGBB.",
        "public enum Tokens {",
        *entries(given(tree, tokens, "macos"), "    "),
        "}",
    ]) + "\n"


def xml_text(text):
    return text.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def csharp_source(tree):
    tokens = flatten(tree)

    def entries(items, indent):
        out = []
        for item in items:
            if isinstance(item, tuple):
                name, doc, inner = item
                if doc:
                    out.append(f"{indent}/// <summary>{xml_text(doc)}</summary>")
                out += [f"{indent}public static class {upper(name)}", f"{indent}{{",
                        *entries(inner, indent + "    "), f"{indent}}}"]
            else:
                out += token(item, indent)
        return out

    def token(path, indent):
        kind, name = tokens[path]["$type"], upper(leaf(path))
        out = [f"{indent}/// <summary>{xml_text(described(tokens, path))} (<c>{path}</c>)</summary>"]
        if kind == "color":
            light, dark, contrast = appearances(tokens, path, "windows")
            return out + [f"{indent}public static class {name}", f"{indent}{{",
                          f"{indent}    public const uint Light = 0xFF{light};",
                          f"{indent}    public const uint Dark = 0xFF{dark};",
                          f'{indent}    public const string Contrast = "{contrast}";',
                          f"{indent}}}"]
        value = resolve(tokens, path)
        declared = {
            "dimension": lambda: f"const double {name} = {num(px(tokens, path))};",
            "duration": lambda: f"static readonly TimeSpan {name} = TimeSpan.FromMilliseconds({num(ms(tokens, path))});",
            "fontWeight": lambda: f"const ushort {name} = {value};",
            "number": lambda: f"const {'int' if isinstance(value, int) else 'double'} {name} = {num(value)};",
        }[kind]()
        return out + [f"{indent}public {declared}"]

    return "\n".join([
        f"// {GENERATED}",
        "",
        "namespace Ferrolight.Shell;",
        "",
        "/// <summary>",
        "/// Ferrolight's design tokens for Windows (ADR 0014): every value the interface",
        "/// draws with, named as in docs/design/RULEBOOK.md. Dimensions are effective",
        "/// pixels, colours 0xAARRGGBB; Tokens.xaml gives the colours per theme.",
        "/// </summary>",
        "public static class Tokens",
        "{",
        *entries(given(tree, tokens, "windows"), "    "),
        "}",
    ]) + "\n"


def xaml_source(tree):
    tokens = flatten(tree)
    colours = [p for p in tokens if tokens[p]["$type"] == "color" and not primitive(tokens, p)]

    def theme(key, resource):
        return [f'        <ResourceDictionary x:Key="{key}">',
                *(resource(p, appearances(tokens, p, "windows")) for p in colours),
                "        </ResourceDictionary>"]

    def key(path):
        return "".join(map(upper, path.split(".")[1:])) + "Color"

    return "\n".join([
        '<?xml version="1.0" encoding="utf-8"?>',
        f"<!-- {GENERATED} -->",
        "<!--",
        "  Ferrolight's colours for Windows, per theme (ADR 0014), for the Panel to merge:",
        *(f"  {key(p)}: {xml_text(described(tokens, p))} ({p})" for p in colours),
        "-->",
        "<ResourceDictionary",
        '    xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation"',
        '    xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">',
        "    <ResourceDictionary.ThemeDictionaries>",
        *theme("Light", lambda p, f: f'            <Color x:Key="{key(p)}">#FF{f[0]}</Color>'),
        *theme("Dark", lambda p, f: f'            <Color x:Key="{key(p)}">#FF{f[1]}</Color>'),
        *theme("HighContrast", lambda p, f: f'            <StaticResource x:Key="{key(p)}" ResourceKey="{f[2]}" />'),
        "    </ResourceDictionary.ThemeDictionaries>",
        "</ResourceDictionary>",
    ]) + "\n"


def code(tree):
    """Each generated file and what it holds."""
    return {SWIFT: swift_source(tree), CSHARP: csharp_source(tree), XAML: xaml_source(tree)}


# --- The reference --------------------------------------------------------------

def shown(tokens, path):
    token = tokens[path]
    raw = token["$value"]
    value = resolve(tokens, path)
    if isinstance(value, dict) and "hex" in value:
        text = value["hex"].upper()
    elif isinstance(value, dict):
        text = f"{value['value']:g} {value['unit']}"
    else:
        text = f"{value:g}" if isinstance(value, (int, float)) else str(value)
    if isinstance(raw, str):
        text += f" (`{raw}`)"
    ext = extension(tokens, path)
    if "dark" in ext:
        text += f"; dark {shown_alias(tokens, ext['dark'])}"
    if "contrast" in ext:
        text += "; contrast: " + ", ".join(f"{k} `{v}`" for k, v in ext["contrast"].items())
    return text


def shown_alias(tokens, value):
    if not is_alias(value):
        return value["hex"].upper()
    path = alias(value)
    return f"{resolve(tokens, path)['hex'].upper()} (`{value}`)"


def reference(tokens, results):
    lines = [
        "# Design tokens",
        "",
        "Written by `brand/tools/tokens.py` from `brand/tokens/ferrolight.tokens.json`; do not edit.",
        "The rules these values follow, and why, are in [RULEBOOK.md](RULEBOOK.md).",
        "A px is a point on macOS and an effective pixel on Windows.",
        "",
    ]
    groups = {}
    for path in tokens:
        groups.setdefault(path.split(".")[0], []).append(path)
    for group, paths in groups.items():
        lines += [f"## {group}", "", "| Token | Value | Use |", "|---|---|---|"]
        for path in paths:
            use = tokens[path].get("$description", "").replace("|", "\\|")
            lines.append(f"| `{path}` | {shown(tokens, path)} | {use} |")
        lines.append("")
    lines += [
        "## Checks",
        "",
        "Each rule the tokens can be checked against, computed. A **must** that fails makes `tokens.py` exit with an error;",
        "a **watch** is reported here until the rulebook's open question about it is settled.",
        "",
        "| Rule | Level | Check | Value | Limit | Result |",
        "|---|---|---|---|---|---|",
    ]
    for c in results:
        lines.append(f"| {c.rule} | {c.level} | {c.what} | {c.value} | {c.limit} | {'pass' if c.ok else 'FAIL'} |")
    return "\n".join(lines) + "\n"


def main():
    with open(SOURCE, encoding="utf-8") as f:
        tree = json.load(f)
    tokens = flatten(tree)
    results = checks(tokens)
    REFERENCE.parent.mkdir(parents=True, exist_ok=True)
    REFERENCE.write_text(reference(tokens, results), encoding="utf-8")
    for path, source in code(tree).items():
        path.write_text(source, encoding="utf-8")
    failed = [c for c in results if c.level == "must" and not c.ok]
    for c in failed:
        print(f"{c.rule}: {c.what}: {c.value}, limit {c.limit}", file=sys.stderr)
    watched = sum(1 for c in results if c.level == "watch" and not c.ok)
    print(f"{len(results)} checks, {len(failed)} failed, {watched} watched; "
          f"wrote {REFERENCE.relative_to(ROOT)} and the Swift, C# and XAML tokens")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
