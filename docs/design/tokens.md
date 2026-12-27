# Design tokens

Written by `brand/tools/tokens.py` from `brand/tokens/ferrolight.tokens.json`; do not edit.
The rules these values follow, and why, are in [RULEBOOK.md](RULEBOOK.md).
A px is a point on macOS and an effective pixel on Windows.

## base

| Token | Value | Use |
|---|---|---|
| `base.unit` | 4 px | The grid. Every space and size is a whole number of units, unless its token says why not (rule G1). |

## color

| Token | Value | Use |
|---|---|---|
| `color.ember` | #D9481F | Heat in light appearance. |
| `color.molten` | #F5A524 | Heat in dark appearance. |
| `color.ink` | #121012 | Near-black: the dark icon tile and the brand's dark ground. |
| `color.paper` | #F7F5F2 | Near-white: the light icon tile and the brand's light ground. |
| `color.black` | #000000 |  |
| `color.white` | #FFFFFF |  |
| `color.heat` | #D9481F (`{color.ember}`); dark #F5A524 (`{color.molten}`); contrast: macos `controlAccentColor`, windows `SystemColorHighlightColor` | The accent, for the signature moments only: the Selected Result's drop, the caret, keyboard focus and Flick. Never text (ADR 0010). |
| `color.code.comment` | #42684F; dark #B7E6C6; contrast: macos `labelColor`, windows `SystemColorWindowTextColor` | A comment: a muted green. |
| `color.code.string` | #686209; dark #E2DE97; contrast: macos `labelColor`, windows `SystemColorWindowTextColor` | A string: olive, or a pale yellow far from Molten. |
| `color.code.number` | #08668F; dark #B9E1EE; contrast: macos `labelColor`, windows `SystemColorWindowTextColor` | A number: blue. |
| `color.code.keyword` | #854698; dark #EED1F2; contrast: macos `labelColor`, windows `SystemColorWindowTextColor` | A keyword, or the name of a tag: violet. |

## opacity

| Token | Value | Use |
|---|---|---|
| `opacity.text.primary` | 0.85 | Names, titles and what was typed. The system's label colour: black or white at this strength. Solid under Increase Contrast. |
| `opacity.text.secondary` | 0.77 | Paths, Key Hints, the shortcut column, headings, the name of the Scope entered. Solid under Increase Contrast. |
| `opacity.text.faint` | 0.55 | Fainter on purpose, so it does not read as typed: the placeholder, the Completion, an answer's note. At the secondary strength under Increase Contrast. |
| `opacity.veil.light` | 0.67 | White laid inside the glass in light appearance, so the greys and Heat read over any wallpaper (ADR 0015). None under Reduce Transparency. |
| `opacity.veil.dark` | 0.65 | Dark grey laid inside the glass in dark appearance, for the same (ADR 0017). |
| `opacity.veil.darkLevel` | 0.14 | How light that grey is, from black at 0 to white at 1: about #242424, so that a dark wallpaper does not come through darker still. |
| `opacity.drop.top` | 0.18 | Heat at the top of the drop's fill. |
| `opacity.drop.bottom` | 0.1 | Heat at the bottom of the drop's fill. |
| `opacity.drop.edge` | 1 | Heat in the drop's 1 px edge, at full strength: the fill alone cannot show the selection, so the edge keeps 3:1 against the Panel and the fill (rule C8). |
| `opacity.tile.light` | 0.06 | Black in the tile behind the icon of the Scope entered, before the field: neutral, never Heat. |
| `opacity.tile.dark` | 0.1 | White in the same tile in dark appearance. |
| `opacity.glow.light.centre` | 0.3 | Molten at the centre of Flick's glow. |
| `opacity.glow.light.middle` | 0.08 | Ember 55% of the way out. |
| `opacity.glow.dark.centre` | 0.28 | Molten at the centre of Flick's glow in dark appearance. |
| `opacity.glow.dark.middle` | 0.1 | Ember 55% of the way out, in dark appearance. |

## space

| Token | Value | Use |
|---|---|---|
| `space.hairline` | 1 px | Separators and edges only. |
| `space.half` | 2 px | Optical nudges and the gap between a title and its subtitle only. |
| `space.u1` | 4 px |  |
| `space.u2` | 8 px |  |
| `space.u3` | 12 px |  |
| `space.u4` | 16 px |  |
| `space.u5` | 20 px |  |
| `space.u6` | 24 px |  |
| `space.u8` | 32 px |  |
| `space.u10` | 40 px |  |
| `space.u12` | 48 px |  |

## panel

| Token | Value | Use |
|---|---|---|
| `panel.width` | 680 px | The Results, and the whole Panel while the Preview is off. |
| `panel.previewWidth` | 340 px | What the Preview adds at the right: half the Results' width. |
| `panel.previewMin` | 220 px | The least the Preview shrinks to on a narrow screen. |
| `panel.fieldHeight` | 56 px | The search field's row. |
| `panel.rowPitch` | 44 px | From one Result's top to the next: the drop and a gap of 2 above and below it. |
| `panel.dropHeight` | 40 px | The Selected Result's drop: the row pitch less 2 above and 2 below. |
| `panel.headingHeight` | 32 px | A line above the list: the Correction, or the Result the action list is about. |
| `panel.inset` | 8 px (`{space.u2}`) | From the Panel's edge to the drop's edge, on every side (rule S3). |
| `panel.rowPadding` | 8 px (`{space.u2}`) | From the drop's edge to the icon inside it. |
| `panel.iconSide` | 28 px | A Result's icon, and the box the field's glyph is drawn in, so both sit in one column (rule L2). |
| `panel.iconTextGap` | 12 px (`{space.u3}`) | From an icon to the text after it. |
| `panel.lineGap` | 2 px (`{space.half}`) | From a Result's name to the folder under it, and between the Preview's lines. |
| `panel.paragraphGap` | 4 px (`{space.u1}`) | From a title to the text under it, as in the Tip. |
| `panel.symbolInset` | 4 px (`{space.u1}`) | How far inside the icon box a grey symbol is drawn, the field's magnifying glass included: 20 in 28. |
| `panel.tagPaddingX` | 8 px (`{space.u2}`) | From a tag's edge to its word, at each side, as "Default" in the apps Open with lists. |
| `panel.tagPaddingY` | 4 px (`{space.u1}`) | From a tag's edge to its word, above and below. |
| `panel.messagePadding` | 24 px (`{space.u6}`) | From the end of the line that says something was copied to its words, at each side. |
| `panel.noteGap` | 20 px (`{space.u5}`) | From an answer drawn in the field to its note. |
| `panel.answerEnd` | 12 px (`{space.u3}`) | Kept clear after an answer drawn in the field. |
| `panel.shortcutWidth` | 24 px (`{space.u6}`) | The column at a row's right that holds its shortcut while Command is held: as wide as ⌘9. |
| `panel.previewPadding` | 16 px (`{space.u4}`) | Around the Preview's contents. |
| `panel.previewGap` | 12 px (`{space.u3}`) | From the Preview's picture to the name under it. |
| `panel.previewFade` | 24 px (`{space.u6}`) | How much of a text's end fades in the Preview while there is more to scroll to. |
| `panel.previewIcon` | 112 px | An icon shown large in the Preview: four row icons. |
| `panel.previewSymbol` | 56 px | A symbol shown in the Preview for a Result with no icon: two row icons. |
| `panel.separator` | 1 px (`{space.hairline}`) | The line between the field and the Results, and beside the Preview. |
| `panel.edge` | 1 px (`{space.hairline}`) | The width of Heat's edge on the drop. Twice this under Increase Contrast. |
| `panel.visibleRows` | 8 | The most Results shown before the list scrolls (rule P6). |
| `panel.topFraction` | 0.2 | The Panel's top sits this far down the screen's visible height. |

## macos

| Token | Value | Use |
|---|---|---|
| `macos.field.leading` | 16 px | From the Panel's edge to the box of the field's glyph, so the glyph's column is the icons' column. |
| `macos.field.textInset` | 0 px | Where the field editor starts the Query in the borderless NSTextField, measured on macOS 26; the gap before the field is iconTextGap less this. |
| `macos.radius.panel` | 28 px | The Panel: half the field's height, so a Panel with no Results is a capsule. |
| `macos.radius.drop` | 20 px | The drop: concentric with the Panel, and a capsule. |
| `macos.radius.control` | 8 px | The tile behind the icon of the Scope entered, a keyboard focus ring's outline and other small controls in Setup and Settings. |
| `macos.radius.welcomeIcon` | 36 px | The glass tile behind the icon on Setup's welcome page. |
| `macos.radius.thumbnail` | 4 px | The thumbnail of a copied image, and the swatch of a copied colour, in a row's icon box. |
| `macos.font.caption` | 10 px | macOS Caption: an answer's note. |
| `macos.font.secondary` | 12 px | macOS Callout: paths, Key Hints, the shortcut column, a Tip's text, a tag. |
| `macos.font.body` | 15 px | macOS Title 3 size, regular: names, the action list, a Tip's and the Preview's title. |
| `macos.font.answer` | 20 px | An Instant Answer shown as a row, with monospaced digits. |
| `macos.font.query` | 24 px | What is typed, and an answer drawn after it in the field. |
| `macos.weight.regular` | 400 | Regular: names, paths, Key Hints, everything not emphasised. |
| `macos.weight.emphasis` | 600 | Semibold: the name after a lead, a question, a title. |
| `macos.weight.answer` | 700 | Bold: an Instant Answer, what the person came for. |

## windows

| Token | Value | Use |
|---|---|---|
| `windows.radius.panel` | 8 px | Fluent's OverlayCornerRadius: a flyout's corners. |
| `windows.radius.drop` | 4 px | Fluent's ControlCornerRadius: a list item's selection, and the tile behind the icon of the Scope entered. |
| `windows.font.caption` | 12 px | Fluent Caption: paths, Key Hints, notes, a Tip's text. |
| `windows.font.body` | 14 px | Fluent Body: names, the action list; Body Strong for titles. |
| `windows.font.answer` | 20 px | Fluent Subtitle, semibold: an Instant Answer shown as a row. |
| `windows.font.query` | 20 px | Fluent Subtitle: what is typed. |
| `windows.font.welcome` | 20 px | Fluent Subtitle: the Setup welcome page's one sentence, under the wordmark. |
| `windows.weight.regular` | 400 | Regular: names, paths, Key Hints, everything not emphasised. |
| `windows.weight.emphasis` | 600 | Semibold: the name after a lead, a question, a title. |
| `windows.weight.answer` | 600 | Semibold: an Instant Answer. Fluent has no bold in its ramp. |
| `windows.layout.wordGap` | 4 px (`{space.u1}`) | Between two words drawn as separate text, about a space: a lead and the name after it, or "Showing results for" and its Correction. |
| `windows.layout.shortcutWidth` | 44 px | The column at a row's right that holds its shortcut while Ctrl is held: as wide as Ctrl+9. |

## motion

| Token | Value | Use |
|---|---|---|
| `motion.drop.response` | 300 ms | The drop's spring: the time one swing would take undamped. |
| `motion.drop.dampingRatio` | 0.78 | Below 1, so the drop settles with a small overshoot, like a liquid. |
| `motion.drop.maxStretch` | 6 px | The most the drop grows in height while it moves. |
| `motion.drop.stretchPerSpeed` | 0.012 | Stretch, in px, per px/s of the drop's speed. |
| `motion.summon` | 150 ms | The longest the material may settle as the Panel appears. It never delays a key, and is left out under Reduce Motion. |
| `motion.tip.interval` | 7000 ms | A new Tip, while the Panel shows and nothing is selected. |
| `motion.tip.lower` | 240 ms | Flick lowers its arm and the old sign. |
| `motion.tip.raise` | 380 ms | Flick raises its arm with the new sign, overshooting a little. |
| `motion.tip.breathe` | 3200 ms | Flick rises 5 px and settles. |
| `motion.tip.flicker` | 1700 ms | The flame stretches 4% upward and narrows 2%. |
| `motion.tip.blink` | 4600 ms | Both eyes close for about 200 ms. |
| `motion.message.shows` | 1000 ms | The line that says something was copied, "Copied 138", once the Panel is hidden. |
| `motion.message.reads` | 5000 ms | A line with something to do: "Copied. Press ⌘V to paste", and "Deleted. ⌘Z to undo" at the field's right. |
| `motion.message.fade` | 150 ms | The line fades away. It is gone at once under Reduce Motion. |

## budget

| Token | Value | Use |
|---|---|---|
| `budget.core` | 10 ms | The core answers a Query over one million file names (merge gate). |
| `budget.keystroke` | 16 ms | From a key to the Results drawn: one frame at 60 Hz. |
| `budget.summon` | 50 ms | From the hotkey to the Panel visible and taking keys. |
| `budget.instant` | 100 ms | Anything slower than this no longer feels instant (rule B4). |
| `budget.aiIdle` | 500 ms | The pause in typing before an AI Answer may start by itself. |
| `budget.progress` | 1000 ms | Past this, a wait says what is happening; before it, nothing flashes (rule B5). |
| `budget.percentDone` | 10000 ms | Past this, a wait shows how much is done (rule B5). |

## Checks

Each rule the tokens can be checked against, computed. A **must** that fails makes `tokens.py` exit with an error;
a **watch** is reported here until the rulebook's open question about it is settled.

| Rule | Level | Check | Value | Limit | Result |
|---|---|---|---|---|---|
| G1 | must | `space.hairline` is whole units of 4 | 1 | a line one pixel wide | pass |
| G1 | must | `space.half` is whole units of 4 | 2 | an optical nudge, smaller than the grid | pass |
| G1 | must | `space.u1` is whole units of 4 | 4 | × 4 | pass |
| G1 | must | `space.u2` is whole units of 4 | 8 | × 4 | pass |
| G1 | must | `space.u3` is whole units of 4 | 12 | × 4 | pass |
| G1 | must | `space.u4` is whole units of 4 | 16 | × 4 | pass |
| G1 | must | `space.u5` is whole units of 4 | 20 | × 4 | pass |
| G1 | must | `space.u6` is whole units of 4 | 24 | × 4 | pass |
| G1 | must | `space.u8` is whole units of 4 | 32 | × 4 | pass |
| G1 | must | `space.u10` is whole units of 4 | 40 | × 4 | pass |
| G1 | must | `space.u12` is whole units of 4 | 48 | × 4 | pass |
| G1 | must | `panel.width` is whole units of 4 | 680 | × 4 | pass |
| G1 | must | `panel.previewWidth` is whole units of 4 | 340 | × 4 | pass |
| G1 | must | `panel.previewMin` is whole units of 4 | 220 | × 4 | pass |
| G1 | must | `panel.fieldHeight` is whole units of 4 | 56 | × 4 | pass |
| G1 | must | `panel.rowPitch` is whole units of 4 | 44 | × 4 | pass |
| G1 | must | `panel.dropHeight` is whole units of 4 | 40 | × 4 | pass |
| G1 | must | `panel.headingHeight` is whole units of 4 | 32 | × 4 | pass |
| G1 | must | `panel.inset` is whole units of 4 | 8 | × 4 | pass |
| G1 | must | `panel.rowPadding` is whole units of 4 | 8 | × 4 | pass |
| G1 | must | `panel.iconSide` is whole units of 4 | 28 | × 4 | pass |
| G1 | must | `panel.iconTextGap` is whole units of 4 | 12 | × 4 | pass |
| G1 | must | `panel.lineGap` is whole units of 4 | 2 | an optical nudge, smaller than the grid | pass |
| G1 | must | `panel.paragraphGap` is whole units of 4 | 4 | × 4 | pass |
| G1 | must | `panel.symbolInset` is whole units of 4 | 4 | × 4 | pass |
| G1 | must | `panel.tagPaddingX` is whole units of 4 | 8 | × 4 | pass |
| G1 | must | `panel.tagPaddingY` is whole units of 4 | 4 | × 4 | pass |
| G1 | must | `panel.messagePadding` is whole units of 4 | 24 | × 4 | pass |
| G1 | must | `panel.noteGap` is whole units of 4 | 20 | × 4 | pass |
| G1 | must | `panel.answerEnd` is whole units of 4 | 12 | × 4 | pass |
| G1 | must | `panel.shortcutWidth` is whole units of 4 | 24 | × 4 | pass |
| G1 | must | `panel.previewPadding` is whole units of 4 | 16 | × 4 | pass |
| G1 | must | `panel.previewGap` is whole units of 4 | 12 | × 4 | pass |
| G1 | must | `panel.previewFade` is whole units of 4 | 24 | × 4 | pass |
| G1 | must | `panel.previewIcon` is whole units of 4 | 112 | × 4 | pass |
| G1 | must | `panel.previewSymbol` is whole units of 4 | 56 | × 4 | pass |
| G1 | must | `panel.separator` is whole units of 4 | 1 | a line one pixel wide | pass |
| G1 | must | `panel.edge` is whole units of 4 | 1 | a line one pixel wide | pass |
| G1 | must | `macos.field.leading` is whole units of 4 | 16 | × 4 | pass |
| G1 | must | `macos.field.textInset` is whole units of 4 | 0 | × 4 | pass |
| G1 | must | `macos.radius.panel` is whole units of 4 | 28 | × 4 | pass |
| G1 | must | `macos.radius.drop` is whole units of 4 | 20 | × 4 | pass |
| G1 | must | `macos.radius.control` is whole units of 4 | 8 | × 4 | pass |
| G1 | must | `macos.radius.welcomeIcon` is whole units of 4 | 36 | × 4 | pass |
| G1 | must | `macos.radius.thumbnail` is whole units of 4 | 4 | × 4 | pass |
| G1 | must | `windows.radius.panel` is whole units of 4 | 8 | × 4 | pass |
| G1 | must | `windows.radius.drop` is whole units of 4 | 4 | × 4 | pass |
| S2 | must | `macos.radius.panel` is a capsule of 56 | 28 | 28 | pass |
| S1 | must | `macos.radius.drop` is concentric: outer 28 less inset 8 | 20 | 20 | pass |
| S2 | must | `macos.radius.drop` is a capsule of 40 | 20 | 20 | pass |
| L1 | must | What is typed and the names below start at one x (macOS) | 56 | 56 | pass |
| L2 | must | The field's glyph and the Results' icons share a centre (macOS) | 30 | 30 | pass |
| T2 | must | macOS type step 10 to 12 is at least 1.2× | 1.20 | 1.20 | pass |
| T2 | must | macOS type step 12 to 15 is at least 1.2× | 1.25 | 1.20 | pass |
| T2 | must | macOS type step 15 to 20 is at least 1.2× | 1.33 | 1.20 | pass |
| T2 | must | macOS type step 20 to 24 is at least 1.2× | 1.20 | 1.20 | pass |
| T3 | must | `windows.font.caption` is on Fluent 2's ramp | 12 | Fluent | pass |
| T3 | must | `windows.font.body` is on Fluent 2's ramp | 14 | Fluent | pass |
| T3 | must | `windows.font.answer` is on Fluent 2's ramp | 20 | Fluent | pass |
| T3 | must | `windows.font.query` is on Fluent 2's ramp | 20 | Fluent | pass |
| T3 | must | `windows.font.welcome` is on Fluent 2's ramp | 20 | Fluent | pass |
| C1 | must | primary text over the glass, light, worst wallpaper | 11.77 | 4.5 | pass |
| C1 | must | primary text over the glass, dark, worst wallpaper | 5.19 | 4.5 | pass |
| C1 | must | secondary text over the glass, light, worst wallpaper | 9.29 | 4.5 | pass |
| C1 | must | secondary text over the glass, dark, worst wallpaper | 4.60 | 4.5 | pass |
| C2 | must | faint text over the glass, light, worst wallpaper | 4.39 | 3 | pass |
| C2 | must | faint text over the glass, dark, worst wallpaper | 3.20 | 3 | pass |
| C10 | must | `color.code.comment` over the glass, light, worst wallpaper | 4.62 | 4.5 | pass |
| C10 | must | `color.code.comment` over the glass, dark, worst wallpaper | 4.63 | 4.5 | pass |
| C10 | must | `color.code.string` over the glass, light, worst wallpaper | 4.60 | 4.5 | pass |
| C10 | must | `color.code.string` over the glass, dark, worst wallpaper | 4.63 | 4.5 | pass |
| C10 | must | `color.code.number` over the glass, light, worst wallpaper | 4.65 | 4.5 | pass |
| C10 | must | `color.code.number` over the glass, dark, worst wallpaper | 4.61 | 4.5 | pass |
| C10 | must | `color.code.keyword` over the glass, light, worst wallpaper | 4.62 | 4.5 | pass |
| C10 | must | `color.code.keyword` over the glass, dark, worst wallpaper | 4.60 | 4.5 | pass |
| C9 | must | faint text under Increase Contrast, on `color.paper` | 10.71 | 7 | pass |
| C9 | must | faint text under Increase Contrast, on `color.white` | 11.26 | 7 | pass |
| C9 | must | faint text under Increase Contrast, on `color.ink` | 11.34 | 7 | pass |
| C9 | must | faint text under Increase Contrast, on `color.black` | 12.08 | 7 | pass |
| C3 | must | Heat on `color.paper`, light | 3.94 | 3 | pass |
| C3 | must | Heat on `color.white`, light | 4.29 | 3 | pass |
| C3 | must | Heat on `color.ink`, dark | 9.28 | 3 | pass |
| C3 | must | Heat on `color.black`, dark | 10.29 | 3 | pass |
| C4 | must | Heat as the caret over the glass, light, worst wallpaper | 3.14 | 3 | pass |
| C4 | must | Heat as the drop's edge over the glass, light, worst wallpaper | 3.14 | 3 | pass |
| C4 | must | Heat as the caret over the glass, dark, worst wallpaper | 3.15 | 3 | pass |
| C4 | must | Heat as the drop's edge over the glass, dark, worst wallpaper | 3.15 | 3 | pass |
| C8 | must | the drop's edge against the Panel, on `color.paper` | 3.94 | 3 | pass |
| C8 | must | the drop's edge against its fill, on `color.paper` | 3.11 | 3 | pass |
| C8 | must | the drop's edge against the Panel, on `color.white` | 4.29 | 3 | pass |
| C8 | must | the drop's edge against its fill, on `color.white` | 3.36 | 3 | pass |
| C8 | must | the drop's edge against the Panel, on `color.ink` | 9.28 | 3 | pass |
| C8 | must | the drop's edge against its fill, on `color.ink` | 6.69 | 3 | pass |
| C8 | must | the drop's edge against the Panel, on `color.black` | 10.29 | 3 | pass |
| C8 | must | the drop's edge against its fill, on `color.black` | 7.96 | 3 | pass |
| B2 | must | budget `core` is shorter than `keystroke` | 10 ms | < 16 ms | pass |
| B2 | must | budget `keystroke` is shorter than `summon` | 16 ms | < 50 ms | pass |
| B2 | must | budget `summon` is shorter than `instant` | 50 ms | < 100 ms | pass |
| B2 | must | budget `instant` is shorter than `progress` | 100 ms | < 1000 ms | pass |
| B2 | must | budget `progress` is shorter than `percentDone` | 1000 ms | < 10000 ms | pass |
