# Ferrolight design rulebook

The rules every Ferrolight interface follows, why each exists, and how each is checked. Terms in **bold** are defined in [`CONTEXT.md`](../../CONTEXT.md). Values live in one token file, [`brand/tokens/ferrolight.tokens.json`](../../brand/tokens/ferrolight.tokens.json); their readable reference, with every computed check, is [`tokens.md`](tokens.md) ([ADR 0014](../adr/0014-design-rules-in-a-rulebook-values-in-one-token-file.md)). The research behind the rules is in three notes, cited by name below:

- [`ux_psychology_and_laws.md`](../research/notes/ux_psychology_and_laws.md): how people behave, and the laws and constants of human performance.
- [`design_systems_and_tokens.md`](../research/notes/design_systems_and_tokens.md): how Apple, Microsoft, Google, IBM, GitHub, Shopify and Atlassian build their systems, and the maths of contrast, type, colour and motion.
- [`launcher_ux_patterns.md`](../research/notes/launcher_ux_patterns.md): how Spotlight, Raycast, Alfred, PowerToys Command Palette, VS Code, Linear and Superhuman design each part of the experience.

**How to use it.** A pull request that changes an interface names the rules it touches, by ID (such as S1), and says how each was checked. A reviewer who finds a change against a rule asks for the change, or for a pull request to this file. Rules marked *checked by tokens.py* are computed by running it by hand: it exits with an error when one breaks. CI does not run it; the owner verifies. The others are checked on the screenshots each interface renders on GitHub Actions, and in review.

**What wins.** The ADRs decide what Ferrolight does. This rulebook decides how it looks, moves and reads. Where it disagrees with the operating system's own guidelines, the system wins for its own controls (Settings, Setup, menus), and the rulebook wins for the **Panel**'s signature moments (ADR 0010).

---

## 1. What Ferrolight stands for

### The promise

> **Type a few letters. The right thing is already first.**

Everything in the interface serves that sentence. A person summons Ferrolight dozens of times a day, for a second or two each time. They do not come to look at it; they come to leave it with what they wanted. The interface is good when it is barely noticed, exactly right, and a little warm.

### Five values, and what each asks of the interface

| Value | What it means | So the interface… |
|---|---|---|
| **Instant** | Nothing the person does waits on Ferrolight. | …draws the **Results** within a frame of each key, never animates what is read, and shows no spinner for anything shorter than a second (B1–B6, M1). |
| **Exact** | The same **Query** gives the same first **Result**, and learning never lifts a worse match over a better one. | …keeps the list still while it is read, says on the **Selected Result** what Enter will do, and offers a way to forget wherever learning put a row first (K1, O1–O4, O9, section 5). |
| **Private** | No account, no telemetry, two network requests in all. | …never asks anyone to sign in, never shows a remote picture, and says plainly what leaves the device when it does (W8, E7). |
| **Native** | Each operating system's own materials, fonts and controls. | …uses Liquid Glass and SF Pro on the Mac, Fluent 2, Mica and Segoe UI Variable on Windows, and each system's type ramp (T1, T3). |
| **Warm** | A small spark of character in a tool: Heat, and Flick. | …keeps Heat for a few signature moments, and lets Flick appear only where the **Panel** has nothing else to show (H1–H5). |

The name says the same: *ferro*, iron, the magnet that pulls the right thing to the top; *light*, quick, small, and light to see by. The brand idea, ferrofluid and hot iron, gives Heat (Ember `#D9481F`, Molten `#F5A524`) and Flick, the small flame.

### Why someone chooses Ferrolight over the others

Every launcher searches. Since 2025 nearly every power feature (clipboard history, actions, calculations) exists in at least one free product; what still sets one apart is depth and polish (`competitive_landscape.md` §2). Ferrolight's case:

| A person who… | Has today | Ferrolight gives them |
|---|---|---|
| uses a Mac and a Windows PC, or Linux | no launcher first-class on all three (`competitive_landscape.md` §6) | the same keys, the same ranking and the same habits on each, in each system's own look |
| finds Spotlight unreliable, or Windows Search full of web results | missing apps and files, wrong-intent matches (§4) | its own index, exact **Tiers**, and web search only as a row they choose |
| finds Raycast 2.0 heavy or "non-native" | 350–450 MB, a web interface, AI first (§1, §4) | a native interface over a Rust core, with published speed and memory targets |
| does not want their typing to leave the machine | accounts, sync and AI in the box | nothing sent, nothing to sign in to |

The interface has to *show* this, not claim it. Each promise has a moment that proves it:

- **Instant:** the answer appears in the field as "120 + 15%" is typed, before the finger lifts.
- **Exact:** the app chosen yesterday for "vs" is first today, in the same place; the **Key Hint** says what Enter will do.
- **Private:** Settings says, in one line, the only two things that ever leave the device.
- **Native:** the **Panel** is made of the same glass or acrylic as the system around it.
- **Warm:** Flick holds up a sign in the empty **Preview**, and the drop slides like a liquid.

### What people come for

The rules are judged against these jobs, in order of how often they are done. Each has a keystroke budget (section 3.2).

| Job | Example | Keys for someone who knows it |
|---|---|---|
| Open an app | `vsc` ↵ | hotkey, 3 letters, Return |
| Open a file or folder by part of its name | `qrtrly` ↵ | hotkey, 4–6 letters, Return |
| Get an answer | `120 + 15%` ↵ copies 138 | hotkey, the sum, Return |
| Paste something copied earlier | `clip` ⇥ `rec` ↵ | hotkey, 3–4 letters, Tab, 2–3 letters, Return; with a clipboard hotkey chosen, that hotkey, 2–3 letters, Return |
| Run a system **Command** | `lock` ↵ | hotkey, 2–4 letters, Return |
| Open a settings page | `vpn` ↵ | hotkey, 3 letters, Return |
| Search the web when nothing local fits | a sentence ↵ on the web row | hotkey, the sentence, arrows, Return |
| Do something else to a **Result** | ⌘K, then an action | one chord, arrows, Return |

---

## 2. Principles

Ten principles. Every rule below serves at least one; when two rules disagree, the earlier principle wins.

**P1. Nothing waits.** The person's next key is never held up by anything Ferrolight draws, loads or animates. Speed is the product (`ux_psychology_and_laws.md` §1).

**P2. The same Query gives the same first Result.** Predictability beats cleverness: a person who can trust the first row presses Return without reading, and that is where a launcher's speed comes from (section 3.2; `ux_psychology_and_laws.md` §5 on adaptive interfaces).

**P3. Show the answer, not a step towards it.** An answer belongs where the eyes already are: in the field, in the first row, in the **Preview**. No extra screen, no extra key.

**P4. One thing selected, one thing Enter does, said on that row.** The **Selected Result** is the only place that shows keys, and what it shows is exactly what Return would do.

**P5. Calm by default, character at the edges.** The list is quiet: system fonts, no colour on text, no chips. Heat and Flick appear only at a few signature moments and in space that would otherwise be empty (ADR 0010, ADR 0013).

**P6. Teach in place, never interrupt.** Ferrolight teaches its keys where they are used (the **Key Hint**, the **Completion**, the **Tip**), never in a modal tour, a badge or a notification (`ux_psychology_and_laws.md` §3 on learning shortcuts).

**P7. Native first, brand second.** Each interface looks like it belongs to its operating system before it looks like Ferrolight (ADR 0003, ADR 0010).

**P8. Everyone can use it.** Keyboard alone, screen reader, Reduce Motion, Increase Contrast, larger text and colour blindness are designed for, not patched (section 9).

**P9. The core decides; the interface draws.** What is shown, in what order, with which actions and words, comes from the core, so both interfaces say the same thing (ADR 0004).

**P10. Every value has a reason, and the reason is written down.** No literal in an interface that is not a token; no token without a description; no rule without a check.

---

## 3. The numbers behind the rules

### 3.1 Time budgets

People feel a response under about 0.1 s as instant, keep their flow of thought up to about 1 s, and lose attention past about 10 s. Those are ceilings, not targets, for something typed into: people tell 1 ms from 6 ms when dragging, notice about 50 ms under a demanding task, and 200 ms of keystroke latency slows correcting text by about a fifth, most of all for fast typists. (The often-quoted "400 ms Doherty threshold" is not in the 1982 paper, which reports 0.3 s.) (`ux_psychology_and_laws.md` §1.) Ferrolight's budgets sit well inside those limits. They are tokens (`budget.*`), and `tokens.py` checks their order.

| ID | Rule | Budget | Checked by |
|---|---|---|---|
| B1 | The core answers a **Query** over one million file names. | ≤ 10 ms | merge gate (`docs/PERFORMANCE.md`) |
| B2 | A key changes the **Results** on screen within one frame. | ≤ 16 ms | measurement harness |
| B3 | The hotkey shows the **Panel**, taking keys. Keys pressed after the hotkey and before the **Panel** is drawn are kept, in order. | ≤ 50 ms | measurement harness, UI test |
| B4 | Anything the person sees change because of a key changes within 100 ms, or it does not animate at all. | ≤ 100 ms | review |
| B5 | A wait shorter than 1 s shows nothing, so nothing flashes. Past 1 s, a quiet line says what is happening; past 10 s, how much is done. A progress line never stalls near its end: the slow steps go first. | 1 s / 10 s | review, screenshots |
| B6 | An **AI Answer** starts by itself only after 500 ms without typing, and only when nothing local matches strongly. | 500 ms | core tests |

### 3.2 Keystrokes: what each job costs

The Keystroke-Level Model predicts how long an expert takes for a task from the operators it needs (`ux_psychology_and_laws.md` §2):

| Operator | Meaning | Time |
|---|---|---|
| K | One key press, an average skilled typist | 0.20 s (0.28 s for an average non-typist) |
| P | Point at a target with the mouse | 1.10 s |
| H | Move a hand between keyboard and mouse | 0.40 s |
| B | Press or release a mouse button | 0.10 s |
| M | Mentally prepare: decide, find, or check | 1.35 s |

**Worked example: open Visual Studio Code.** With the hotkey (two keys), three letters and Return: `M + 6K` = 1.35 + 6 × 0.20 = **2.55 s**. From the Dock, starting and ending on the keyboard: `H + M + P + 2B + H` = 0.40 + 1.35 + 1.10 + 0.20 + 0.40 = **3.45 s** (3.05 s for someone who stays on the mouse). The launcher wins by about 0.9 s, and by far more for an app not in the Dock, *only if the person does not stop to check that the first row is right*. That check is another M: **3.90 s**, 53% slower, and slower than the Dock.

So the single largest cost a launcher can add is not a key; it is an M. One M costs as much as about seven keys. That is the arithmetic behind P2, and it gives these rules:

| ID | Rule | Checked by |
|---|---|---|
| K1 | Nothing makes a person who knows what they want stop to check. The first row for a **Query** they have used before is the one they chose last time (one **Pick** is enough), and it is in the same place. | core tests |
| K2 | An app or settings page the person uses opens with the hotkey, at most three letters and Return: at most 6 K and one M. | core tests over the fixture catalogue |
| K3 | Every job in section 1 can be done without the mouse, and with no more than one modifier chord. | review, keyboard-only walk-through per release |
| K4 | No question, confirmation or dialog is added to a frequent path. Only restart, shut down and empty trash ask first, and they ask on the row itself, not in a dialog. | review |

### 3.3 Pointing, choosing and remembering

- **Fitts's law.** The time to point at a target grows with log₂(distance / width + 1). A full-width row 44 px tall, 300 px away, is 2.96 bits; a 24 px target at the same distance is 3.75 bits. Rows stay full-width and 44 tall, so the mouse is never the slow path (`ux_psychology_and_laws.md` §2).
- **Hick–Hyman law.** Only an expert choosing in a layout that stays still chooses in time growing with log₂(n + 1), about 0.24 s + 0.08 s per bit; a person reading the list scans it row by row, about 80 ms a row, and items that move about stop people ever becoming experts. People use the first suggestion far more than the rest: the second gets under 40% of the first's use, and the mean position used was 1.41 even with the list shuffled (`ux_psychology_and_laws.md` §2, §4, §7). So the list is short, the best is first, it holds still, and the rest are there to be skipped.
- **Working memory** holds about four chunks at once (`ux_psychology_and_laws.md` §4). A **Key Hint** shows at most three actions; a **Tip** teaches one idea.
- **Learning keys.** People ignore key labels in menus and tooltips, but showing the keys while a modifier is held, so the novice does what the expert does, raised shortcut use from 35% to 94%; gentle hints that do not block work got everyone in one study to switch (`ux_psychology_and_laws.md` §3). So Ferrolight shows row numbers while ⌘ (Ctrl) is held, and teaches in the **Key Hint** and the **Tip**, never with a dialog.

| ID | Rule | Checked by |
|---|---|---|
| O1 | One ranked list, the best first. No group headings, no sections. The core ranks; the interface never reorders (ADR 0004). Apple's Spotlight lists results together since macOS 26, and Windows Search dropped its preview pane for a single list in October 2026 because "nearly all clicks" went to the list (`launcher_ux_patterns.md` §3, §7). | core tests, review |
| O2 | At most 8 rows are visible before the list scrolls (`panel.visibleRows`). A **Query** that finds more shows the best 8 and lets the arrows go on. | screenshots |
| O3 | An **Instant Answer** is always first when the **Query** is calculable; when it fits, it is drawn in the field itself. | core tests, screenshots |
| O4 | At most two **Suggestions**, right after the first **Result**. | core tests |
| O5 | Each row says what it is in its first line (the name) and where it is in its second (the folder, shortened at its middle so its start and end stay; for a **Quicklink**, its site; for a **Snippet**, the start of its text, cut at its end; for a **Window**, its app's name, or "Open window" where its title is that name, and whether it is minimized or on another desktop), after its **Keyword** if it has one, which a **Quicklink** leaves out once words are typed. Nothing else is on an unselected row. | screenshots |
| O6 | What is not needed to choose is behind one key: other actions behind ⌘K (Ctrl+K), the **Preview** behind ⌘Y (Alt+P), row numbers while ⌘ (Ctrl) is held. | review |
| O7 | When nothing local fits, the last row offers the web; nothing is sent until it is chosen. | core tests |
| O8 | An empty **Scope** or history says how it fills up, in one line ("Press Return on an answer to keep it here"), never only that it is empty. Nothing found is never a dead end: there is always a next step (the web row, a **Correction**, leaving the **Scope**). | screenshots |
| O9 | Once **Results** are drawn for a **Query**, none of them moves because something slower answered later. What arrives late (an **AI Answer**, a slow store) goes below, or into a place kept for it. | core tests |
| O10 | No frame shows a state the final one would not: each key paints the finished list for its **Query**, never an empty list, a passing **Notice** or a loading line on the way. Raycast was still fixing empty states that flash while loading in December 2026; a core that answers within a frame can make the whole class impossible (`launcher_ux_patterns.md` §8). | UI test typing a sequence, frame by frame |

### 3.4 Geometry

The **Panel** is built on a 4 px grid, and its few curves are calculated, not chosen by eye (`design_systems_and_tokens.md` §2, §7).

- **The grid (G1).** Every space and size is a whole number of 4 px units (`base.unit`). The only exceptions are the 1 px hairline, the 2 px optical nudge, and measured platform insets, each named in its token with its reason. *Checked by tokens.py.*
- **Concentric corners (S1).** When one rounded shape sits inside another, the inner radius is the outer radius less the gap between them: `r_inner = r_outer − inset`. Corners that do not follow it look pinched at one end and loose at the other. On the Mac the **Panel** is 28 and the drop sits 8 inside it, so the drop is 20. *Checked by tokens.py.*
- **Capsules (S2).** A shape whose radius is half its height is a capsule, the shape of Liquid Glass's own controls. The **Panel**'s radius is half the field's height (28 = 56 / 2), so a **Panel** with no **Results** is a capsule; the drop's is half its own height (20 = 40 / 2), so it is a capsule too; so is every tag. The tile of an entered **Scope** is no capsule: it is a small box around an icon, so it takes the control corner (`macos.radius.control`). *Checked by tokens.py.*
- **One text column (L1).** What is typed and the names of the **Results** start at the same x: on the Mac, 16 + 28 + 12 = 8 + 8 + 28 + 12 = 56. The eye reads straight down from the **Query** to its matches. *Checked by tokens.py.*
- **One icon column (L2).** The field's magnifying glass is drawn in a 28 px box, the size of a row's icon, so the glass and the icons share a centre (x = 30). *Checked by tokens.py.*
- **Even inset (S3).** The drop sits the same 8 px (`panel.inset`) from the **Panel**'s edge on every side.
- **Windows (S4).** Windows follows Fluent 2's own corners instead of concentric ones: 8 px for the **Panel** (`OverlayCornerRadius`), 4 px for the drop and the tile of an entered **Scope** (`ControlCornerRadius`), capsules for the tags.
- **Proportion (L3).** The **Preview** is half the width of the **Results** (340 beside 680), and shrinks to no less than 220 on a narrow screen.
- **Placement (L4).** The **Panel** is centred across the screen the person is working on, its top a fifth of the way down (`panel.topFraction`), so it grows downward and never moves while typing.

### 3.5 Type

Each platform's own font at every size: SF Pro on the Mac, Segoe UI Variable on Windows. Hierarchy comes from size, weight and the three text strengths, never from colour (`design_systems_and_tokens.md` §3).

| ID | Rule | Checked by |
|---|---|---|
| T1 | Each piece of text has a role, and each role one size and weight on each platform (`macos.font.*`, `windows.font.*`). A thing has one size wherever it is named: a name in a row, in the **Preview** and in the action list's heading. | tokens.py, review |
| T2 | The Mac has five sizes: 10, 12, 15, 20 and 24. Each is at least 1.2 times the one below it, so no two are close enough to be confused. The three smaller are macOS text styles (Caption 10, Callout 12, Title 3 15); names are 15 rather than the HIG's Body 13 on purpose, because the **Panel** is read at a glance from a typing posture, and Spotlight and Raycast also set names above body size. | tokens.py |
| T3 | Windows uses only Fluent 2's type ramp: Caption 12, Body 14, Subtitle 20, Title 28. Microsoft's own launcher, PowerToys Command Palette, draws 14 px titles in 44 px rows with a 28 px icon column, the same rows as ours (`launcher_ux_patterns.md` §3). | tokens.py |
| T4 | Two weights in a row: regular, and semibold for emphasis. Bold only for an **Instant Answer** on the Mac. | review |
| T5 | Numbers that are compared or copied (answers, row numbers, sizes) use the font's tabular figures. | review |
| T6 | Text is never smaller than the platform's caption: 10 on the Mac, 12 on Windows. | tokens.py |

| Role | macOS | Windows | Used for |
|---|---|---|---|
| query | 24 regular | 20 regular | what is typed; an answer drawn after it |
| answer | 20 bold, tabular | 20 semibold, tabular | an **Instant Answer** as a row |
| body | 15 regular (semibold for emphasis) | 14 regular (semibold) | names, the action list, titles in the **Preview** and **Tip** |
| secondary | 12 regular | 12 regular | paths, **Key Hints**, row numbers, a **Tip**'s text, the **Correction** line |
| caption | 10 regular | 12 regular | an answer's note |

### 3.6 Colour and contrast

WCAG 2's contrast ratio is `(L1 + 0.05) / (L2 + 0.05)`, where L is each colour's relative luminance. Text needs 4.5:1, large text 3:1, and the parts of a control or state needed to see it 3:1 (`design_systems_and_tokens.md` §5). The **Panel** is translucent, so its contrast is computed against the worst wallpaper the glass can let through, with the veil laid inside the glass between them, as the Mac's `LegibilityTests` do: in dark appearance up to 80% of white comes through, measured on a screenshot; in light appearance the glass itself whitens what is behind it, so a wallpaper comes through as a grey from 150 over black to white, measured on a Mac with `FerrolightSnapshots --glass` (#217). WCAG 2's formula is the one checked: APCA, the candidate for WCAG 3, is licensed for web content only and WCAG 3's own measure is still to be decided, so APCA may be quoted beside it but never decides a check (`design_systems_and_tokens.md` §5).

| ID | Rule | Checked by |
|---|---|---|
| C1 | Names and secondary text keep 4.5:1 over the worst wallpaper, in light and dark. Today: primary 11.77 and 5.19, secondary 9.29 and 4.60. The dark veil is a dark grey, not black, so that the glass is not far darker than the system's over a dark wallpaper (ADR 0017). | tokens.py, LegibilityTests |
| C2 | Faint text (the placeholder, the **Completion**, a note) keeps 3:1 over the worst wallpaper: faint on purpose, still readable. Today: 4.39 and 3.20. | tokens.py, LegibilityTests |
| C3 | Heat keeps 3:1 on the grounds it is drawn on: Ember on near-white 3.94, on white 4.29; Molten on near-black 9.28, on black 10.29. | tokens.py |
| C4 | Heat as the caret and the drop's edge keeps 3:1 over the worst wallpaper: 3.14 in light appearance and 3.15 in dark. In light the worst is a black wallpaper, which the glass and the veil turn to a ground of 220; Ember is below 3:1 on any ground between L\* 20.7 and 86.2, so the light veil is 0.67, not 0.6, which left 213 and 2.92 (ADR 0015). | tokens.py, LegibilityTests |
| C8 | The drop's tint alone cannot show the selection (it differs from the **Panel** by under 1.5:1), so its 1 px edge is Heat at full strength, keeping 3:1 against both the **Panel** and its own fill: 3.94 and 3.11 on near-white, 9.28 and 6.69 on near-black. The tint stays at or under 18% in light appearance, or the edge loses its 3:1 against it. | tokens.py |
| C10 | The four colours of code in the **Preview** (`color.code.*`, ADR 0018) keep 4.5:1 over the worst wallpaper, as names do: 4.60 or more in light and dark. None is near Heat, and there are none under Increase Contrast or a contrast theme. | tokens.py, LegibilityTests, screenshots |
| C5 | Colour is never the only sign of anything. The **Selected Result** is shown by the drop *and* its **Key Hint**; an entered **Scope** by its icon *and* its word, in the placeholder or at the right of the field. | review |
| C6 | Text is never drawn in Heat (ADR 0010). Text strength comes from three levels only: primary, secondary and faint (`opacity.text.*`). Only code in the **Preview** has colours (C10). | review |
| C7 | Under Increase Contrast or a contrast theme, the system's colours replace Heat; on the Mac, primary and secondary text turn solid and faint text takes the secondary strength; the drop is drawn as a 2 px edge in the system highlight. | LegibilityTests, screenshots |
| C9 | Under Increase Contrast or a contrast theme, the **Completion** is underlined: its grey is too near the typed text it touches to be the only sign (C5). On the Mac, faint text keeps 7:1 there, WCAG's enhanced contrast, on the solid ground Reduce Transparency gives: 10.71 on near-white, 11.34 on near-black. The placeholder is not underlined: it is never beside typed text, and the caret stands before it. An answer has its gap and equals sign. | tokens.py, LegibilityTests, screenshots |

---

## 4. Tokens

### How they are built

Three tiers, as Material, Fluent, Primer and Atlassian build theirs (`design_systems_and_tokens.md` §1):

1. **Primitive** values with no meaning yet: `color.ember`, `space.u4`, `base.unit`.
2. **Semantic** tokens that say what a value is for: `color.heat`, `opacity.text.secondary`, `panel.inset`, `budget.keystroke`. They point at primitives with aliases such as `{space.u2}`; a colour used in one place only, such as `color.code.string`, holds its two forms itself.
3. **Platform** tokens where the two interfaces differ: `macos.radius.drop`, `windows.font.body`.

An interface uses semantic and platform tokens only. A primitive is used directly only by another token.

### Names

`group.role.variant`, in lower camel case, naming what the value is for and never what it looks like: `opacity.drop.edge`, not `opacity.sixty`. Steps of the grid are named by how many units they are (`space.u3` is 3 × 4 = 12), so a name can never lie about its value.

### Appearances

A colour's `$value` is its light form. Its dark form and its contrast form, a system colour named for each platform, are in `$extensions["io.github.dilipbk.ferrolight"]`, the format's place for what it does not standardise. The format's separate resolver document can express appearances as modifiers; with two appearances and one contrast form, the extension is simpler, and the resolver can replace it when the token tools Ferrolight would use read it (`design_systems_and_tokens.md` §1). Reduce Transparency and Reduce Motion are not appearances: the rules that apply under them are in sections 9 and 10.

### The format

The Design Tokens Community Group format, 2025.10: each token has a `$value` and a `$type` (or takes its group's), and a `$description` saying what it is for. Colours are sRGB with their hex; dimensions are `{ "value": n, "unit": "px" }`, where a px is a point on the Mac and an effective pixel on Windows; durations are in ms.

### Adding or changing a token

1. Change `brand/tokens/ferrolight.tokens.json`, with a `$description` that says what the token is for.
2. Run `python3 brand/tools/tokens.py`. It fails if a rule breaks, and rewrites `docs/design/tokens.md` and the tokens as code: `Tokens.swift` for the Mac, `Tokens.cs` and `Tokens.xaml` for Windows. Primitives are not written out (ADR 0014).
3. Commit the rewritten files with the change. An interface reads a value only from them, never as a literal of its own.

---

## 5. The Panel, piece by piece

### The Panel

- At full size on its first frame, taking keys at once (B3). Only the material may settle, in under 150 ms, never delaying a key (`motion.summon`), and not at all under Reduce Motion.
- Liquid Glass, regular and untinted, on the Mac; acrylic on Windows (ADR 0010). The veil inside the glass keeps text readable (C1).
- 680 wide; 1020 with the **Preview**. Its height follows its rows and never animates.
- Esc steps back one level (the Open With list, the action list, a question being asked) and at the top hides the **Panel**. Clicking elsewhere hides it.

### The field

- The **Query** in the query style (T1), primary strength. The placeholder, "Apps, files, answers…", in faint.
- The caret in Heat, the one coloured thing in the field.
- A **Completion** is faint text after the caret; Tab accepts it. Under Increase Contrast or a contrast theme it is underlined (C9). It is never shown when an **Instant Answer** is first.
- An **Instant Answer** that fits is drawn after the **Query** as `  = 138`, faint, with its note in caption size at the right when there is room (`panel.noteGap` clear of it).
- A **Scope** offered is a row, first in the list: its icon, what it lists, "Command" under it, and `⇥ Search in it` as its **Key Hint** whether or not it is selected. From the third letter of its name nothing typed is taken out of the field; the rest of the name is drawn as a **Completion** draws it. The **Selected Result** is the best real one, or the **Scope** when nothing fits better, so Return keeps opening what it did.
- A **Scope** entered (Tab, Return on its row, or a space after `/` and its letters) takes its row out of the list and puts its icon in the magnifying glass's place, on a neutral tile the size of the glass's box (`opacity.tile`): no Heat, no edge, and nothing typed moves. The icon is the operating system's own (SF Symbols, Segoe Fluent Icons). The placeholder says what is searched; once something is typed, the **Scope**'s word stands small and secondary at the right of the field.
- Backspace at the start of the field leaves the **Scope** and puts back what was typed to enter it, before any words typed since. Esc puts back only what was typed to enter it.

### A Result row

- Pitch 44: a 40 px drop with 2 px above and below (`panel.rowPitch`, `panel.dropHeight`).
- From the left: 8 inset, 8 padding, the 28 px icon, 12 gap, then the text column at 56 (L1). Icons are the system's own; a **Result** with none gets a grey symbol in the same box.
- A clipboard entry shows its own picture when it has one: a copied image, an image file alone, or an app alone, whose picture is its icon. A copied colour shows a swatch of itself, with a hairline round it so that one like the **Panel**'s own is still seen, and its name is the colour as written (C5). Everything else gets one grey symbol for what it is: text, a link, an email address, code, a video, audio, a document, a folder, an archive or a file. What a **Scope** lists too has that **Scope**'s symbol, so a symbol means one thing everywhere. A thumbnail and a swatch have 4 px corners (`macos.radius.thumbnail`; on Windows S4's `ControlCornerRadius`).
- Name in body, primary; folder in secondary, secondary strength, 2 px under it (`space.half`). A path is shortened at its middle; a name at its end.
- No kind chip and no colour on an unselected row (ADR 0010). VoiceOver and Narrator still read the kind.
- Rows never animate while typing (M1).

### The Selected Result

- The drop: a capsule (S2) with a Heat tint from 18% at its top to 10% at its bottom and a 1 px edge of full Heat (`opacity.drop.*`, C8). On Windows a 4 px radius (S4). The row's text keeps its colours.
- Its **Key Hint** at the right, in secondary: `↵ Open · ⌘K Actions` on the Mac, `Enter Open · Ctrl+K Actions` on Windows, `↵ Copy` on an answer. At most three actions (section 3.3). No other row shows keys.
- Where learning put the row first, the **Key Hint** also offers how to forget it, and no other row does.
- One selection look everywhere: the action list (⌘K), the **Suggestion** rows and the clipboard history use the same drop.

### Notice, Correction and Suggestion

- A **Notice** is a row in body regular, secondary strength, that cannot be chosen; the drop passes over it.
- A **Correction** is one line above the list, in secondary: "Showing results for **calculator**", the corrected word in primary semibold (ADR 0009).
- A **Suggestion** is a row like any other, its symbol saying it is a past **Query** to run again.

### The action list (⌘K, Ctrl+K)

- Replaces the **Results** in place, under a heading line naming the **Result** it is about (`panel.headingHeight`); the field keeps the **Query**.
- The primary action is first. Each entry is a verb phrase ("Reveal in Finder", "Copy Path"; W1, W2), with its own keys at the right in secondary. An entry that leads to more ends in a chevron.

### The Preview

- Beside the **Results**, 340 wide (L3), separated by a hairline. Still: nothing plays in it, and nothing scrolls but a text (ADR 0012, ADR 0016).
- A picture, the first 16 KB of a text in the platform's monospaced font at secondary size, or the icon at 112 (`panel.previewIcon`); under it the name in body semibold and details in secondary.
- Of a clipboard entry, all that was copied (ADR 0016): the whole text at secondary size, in the system font, or the monospaced one for code; the image; or a color as a swatch with an edge (`panel.edge`), in the corners of a list item, over HEX, RGB, HSL and OKLCH, each named in secondary with its value monospaced. Under it what it is in body semibold, then where and when it was copied in secondary.
- Of a **Snippet**, its whole text in the same way, with the date and the time filled in, over its name (ADR 0021).
- While more of a text is below, it fades out over `panel.previewFade` and "⌥↓ Scroll" ("Alt+↓ Scroll") stands in secondary at the right of what it is. No fade in a contrast theme.
- The comments, strings, numbers and keywords of code, in a file or copied, in the four colours of `color.code.*` (ADR 0018).
- With nothing selected, a **Tip** (ADR 0013).

### The Tip and Flick

- Flick at the top of the **Preview** in its glow (`opacity.glow.*`), the title in body semibold and one or two sentences in secondary under it.
- One idea per **Tip**, named by its keys. The sign Flick holds is decoration; the words say it all (H4).

---

## 6. Heat and Flick: where the brand shows

| ID | Rule |
|---|---|
| H1 | Heat appears only at the signature moments: the drop, the caret, keyboard focus, Flick and its glow. Nowhere else in the **Panel**, and never on text (ADR 0010). |
| H2 | Ordinary controls in Settings and Setup keep the system accent. |
| H3 | Flick appears only where the **Panel** has nothing else to show: the empty **Preview**. Any other appearance is its own decision (ADR 0013). |
| H4 | Flick is decoration: hidden from screen readers, never needed to understand anything, and never in the way of a key. |
| H5 | The fixed brand marks (the icon, the wordmark, the website) may use the whole Heat gradient; the interface uses Ember or Molten, never the gradient on a control. |

---

## 7. Every state, and what it shows

Each state below is rendered as a screenshot on GitHub Actions, in light, dark and high-contrast appearance, and with Reduce Motion where something moves.

| ID | State | Shows |
|---|---|---|
| E1 | Summoned, nothing typed | The learned **Items** by **Frecency**, none selected; a **Tip** if the **Preview** is on. With nothing learned, the bare field. |
| E2 | Typing | The **Results**, the first selected, so Return opens it. |
| E3 | An answer | The answer in the field, or as the first row; Return copies it. |
| E4 | Nothing found | The web row. With a **Scope**, a **Notice** saying the **Scope** has nothing for the **Query**. |
| E5 | A **Correction** | The "Showing results for" line and the corrected list. |
| E6 | Actions open | The action list under its heading. |
| E7 | Something needs permission | A **Notice** saying what is needed and why, in one line, and the key that opens the system's setting. Never a dialog over the **Panel**. |
| E8 | Something failed | What failed in place of the name and why, or what to do, under it, on the row that failed, beside a warning ("Couldn't open Taxes.pdf", then "It was moved or deleted"). An answer in the field says only what failed, at the field's right. Nothing is lost: the **Query** stays, nothing is learned, and the Panel stays or, if it had hidden, comes back. What macOS or Windows has said in a box of its own is not said again. |
| E9 | Waiting longer than 1 s | A quiet line saying what is happening ("Reading your home folder…"); how much is done only past 10 s (B5). Nothing before 1 s. |
| E10 | Reduce Motion, Reduce Transparency, Increase Contrast | Each as section 9 says. |
| E11 | Something was copied | Once the **Panel** hides, a line in its place, at its top and middle and as high as its field, for `motion.message.shows`: "Copied 138", a long path cut in its middle. When the Mac could only copy a clipboard entry, not paste it: "Copied. Press ⌘V to paste", with how to allow pasting under it, for `motion.message.reads`. It takes no key and no focus. Nothing is said after opening (I8), as the thing opening says it. |
| E12 | A clipboard entry was deleted | "Deleted. ⌘Z to undo" at the field's right, in the **Scope**'s name's place, for `motion.message.reads` after the last delete, or until something is typed or the **Panel** hides. There, not in the **Key Hint**: the row selected next is not the one deleted, and none may be left. ⌘Z puts the entry back where it was and selects it; again, the one deleted before it. |

---

## 8. Keys and pointer

| ID | Rule |
|---|---|
| I1 | The arrows move the **Selected Result**; Return does what its **Key Hint** says; Esc steps back one level; Tab enters the **Scope** offered, or accepts a **Completion**; ⌘K (Ctrl+K) opens actions; ⌘1–⌘9 (Ctrl+1–9) open a row; ⌘Y (Alt+P) toggles the **Preview**; ⌥↓ and ⌥↑ (Alt+↓ and Alt+↑) scroll a text in it. |
| I2 | The usual text shortcuts work in the field: select all, copy, cut, paste, undo, redo. Ferrolight never takes a key the platform gives the text field, except ⌘Z (Ctrl+Z) while the field says it undoes a delete (E12). |
| I3 | Keys are written as each platform writes them: symbols on the Mac (⌘ ⌥ ⇧ ↵), words on Windows (Ctrl, Alt, Shift, Enter). The core holds both (ADR 0004). |
| I4 | The selection changes at once on a key; the drop only catches up (M2). Holding an arrow moves as fast as the key repeats. |
| I5 | The pointer selects a row only when the pointer itself moves, never when the list moves under a still pointer. A click opens. |
| I6 | Keyboard focus in Setup, Settings and the update window shows only after Tab or an arrow; a click hides it again (ADR 0010). |
| I7 | A **Command** that cannot be undone (restart, shut down, empty trash) asks on its own row ("Restart now?", with "Press Return again to restart, Esc to cancel"), and nothing else asks. |
| I8 | Once a **Result** is opened, the **Panel** hides within a frame and what was opened takes focus: no closing animation, no "Opened" message. The end of the task is the moment it opens. |

---

## 9. Accessibility

Ferrolight meets WCAG 2.2 level AA for what applies to a desktop app, and the platform's own accessibility settings (`design_systems_and_tokens.md` §5, `ux_psychology_and_laws.md` §8). About 8% of men have a red-green colour deficiency; about a third of adults over 40 have some vestibular dysfunction, for whom motion can be a real harm; screen-reader users rank "screens that change unexpectedly" among their worst problems.

| ID | Rule | Checked by |
|---|---|---|
| A1 | Contrast as section 3.6. | tokens.py, LegibilityTests |
| A2 | Everything can be done from the keyboard alone, and the **Panel** never traps focus. | keyboard walk-through, UI tests |
| A3 | The field and list follow the combobox pattern: focus stays in the field, which owns the list; the **Selected Result** is its active descendant, announced as it changes with its name, kind and folder, and its **Key Hint** as its help; how many **Results** there are is announced at most once per pause in typing. On Windows this matters most: about 86% of screen-reader users are on Windows. | VoiceOver and Narrator walk-through |
| A4 | Decoration (Flick, the drop's tint, the glow) is hidden from screen readers. A **Tip** reads as one element, "Tip:", its title and text; it is not announced when it changes. | UI tests |
| A5 | **Reduce Motion** (macOS) or animations off (Windows): the drop jumps, the material does not settle, Flick is still and the **Tip** does not change while the **Panel** shows. | screenshots |
| A6 | **Reduce Transparency:** the glass turns solid, and no veil is laid. | screenshots, LegibilityTests |
| A7 | **Increase Contrast** or a contrast theme: system colours, stronger greys (C7), an underlined **Completion** (C9), a 2 px edge on the drop, no Flick and no glow. | screenshots |
| A8 | Pointer targets are at least 24 × 24 (WCAG 2.5.8); rows are 44 tall and full width. | tokens.py (`panel.rowPitch`) |
| A9 | Larger text: on Windows the words follow the text-size setting while icons keep their size, and the rows grow with them. | screenshots at 150% text |
| A10 | Anything that moves for more than 5 seconds beside other content can be stopped: Flick stops under Reduce Motion, and ⌘Y (Alt+P) hides the **Preview** with it (WCAG 2.2.2). | review |

---

## 10. Motion

Motion in Ferrolight explains a change of place and nothing else. Most of the **Panel** never moves (`design_systems_and_tokens.md` §6).

| ID | Rule |
|---|---|
| M1 | While typing, nothing moves but the drop. Rows, the **Panel**'s height and the field never animate. |
| M2 | The drop moves on a spring, `motion.drop.response` 0.3 s with a damping ratio of 0.78, so it settles with a small overshoot, like a liquid; it stretches up to 6 px while moving fast. A spring keeps its speed when retargeted, so a held arrow key moves it smoothly. The same spring in each system's terms: stiffness (2π / 0.3)² ≈ 438.6; in SwiftUI a duration of 0.3 s with a bounce of 0.22 (bounce = 1 − damping ratio); on Windows the same curve worked out by the interface (`DropSpring`) and drawn through one point for each frame, as WinUI's own spring cannot be asked where it is, or how fast it moves, when the next key comes. |
| M3 | No motion delays a key, and nothing waits for a motion to end. |
| M4 | Flick's motions are slow and small (`motion.tip.*`), stop while the **Panel** is hidden, and none is needed to read the **Tip** (ADR 0013). |
| M5 | Under Reduce Motion or with animations off, every motion is replaced by its end state, at once. |
| M6 | A transition that is not a spring lasts 50–150 ms for small feedback and up to 250 ms for something entering, as Fluent's and Material's durations agree; never longer than 400 ms. |

---

## 11. Words

Ferrolight writes like a colleague who knows the keys: plainly, briefly, and specifically (`launcher_ux_patterns.md` §9). Both interfaces say the same thing in the same words, changing only the names of keys and of the system's places.

| ID | Rule | Example |
|---|---|---|
| W1 | Each platform's capitalisation: on the Mac, title case for action names, buttons and window titles, as Apple writes them; on Windows, sentence case for those. Sentence case on both for everything else, **Tip** titles included. | "Copy Path" on the Mac, "Copy path" on Windows; "Narrow with /" |
| W2 | Actions are verbs, saying what will happen. | "Copy path", not "Path" |
| W3 | Name the keys the person presses, as their platform names them. | "Press Return again to restart" on the Mac, "Press Enter again" on Windows |
| W4 | Say how to fill an empty place, not only that it is empty. | "Press Return on an answer to keep it here" |
| W5 | An error says what happened and what to do, without blame, apology or exclamation marks. | "Couldn't open Taxes.pdf", then "It was moved or deleted". |
| W6 | Short: a **Notice** in one line, a **Tip**'s title in at most four words, its text in at most two sentences. | |
| W7 | Digits for numbers, the platform's own names for its places. | "Reveal in Finder", "Reveal in File Explorer" |
| W8 | Say plainly what leaves the device, when, and to whom. | "Downloads exchange rates once a day from …" |
| W9 | The glossary's words are for the team; the interface uses the person's words. A **Scope** is shown by what it lists ("Apps", "Files"), never as "Scope". | |
| W10 | Ferrolight never speaks of itself as "I" or "we": it says what happened and what to do. Apple asks apps to avoid "we"; Microsoft allows it; never using it is right on both (`launcher_ux_patterns.md` §9). | "Clipboard history is paused", not "We paused your clipboard history" |

---

## 12. Where today's interface breaks these rules

Found by reading the code on 2026-12-18 and computing with `tokens.py`. Each is a change to propose, for the owner to accept, before the interfaces take their values from the tokens (ADR 0014).

On the Mac, rows 1, 2, 3, 4, 6, 8, 9, 11, 12, 13 and 14 are fixed: the **Panel** takes its values from `Tokens.swift`, and the owner chose a **Panel** of 28 and a drop of 20 (row 1). On Windows, rows 3, 5, 6, 7, 9, 13 and 14 are fixed, and its columns line up as row 2 asks: the **Panel** takes its values from `Tokens.cs` and `Tokens.xaml`, and its drop is 40 high in its 44 row, as on the Mac. Row 10 is fixed on the Mac by a stronger light veil (ADR 0015); Windows lays no veil, and what its acrylic lets through is still to measure.

| # | Rule | Today | Proposed |
|---|---|---|---|
| 1 | S1, S2 | Mac: the **Panel**'s corners are 26 and the drop's 16. The drop sits 8 inside the **Panel**, so concentric would be 18; a 16 drop is concentric only 10 inside. | **Panel** 28 (a capsule with no **Results**), drop 20 (concentric at 8, and a capsule of its 40 px height). The alternative keeps 26 and 16 and moves the drop 10 inside the **Panel**, at the cost of the 4 px grid and the capsule. Either amends ADR 0010's "about 26" and "about 16"; the owner chooses. |
| 2 | L1, L2 | Mac: typed text starts at x = 56 and the names under it at 58; the glass's centre is at 30 and the icons' at 32. | Field glyph in a 28 box at 16; row padding 8. Both columns line up (56 and 30). |
| 3 | G1 | Mac: 14 different spacings, including 6, 10, 14, 18 and 22, off the grid. Windows: 3, 6, 10 and 18. | Only `space.*`: 4, 8, 12, 16, 20, 24, 32, 40, 48, plus the 1 px hairline and 2 px nudge. |
| 4 | T1, T2 | Mac: ten type sizes (10, 11, 11.5, 12, 13, 14, 15, 20, 24, 40). A path at 11.5 and a **Key Hint** at 12 sit side by side; the **Tip**'s title is 13 while a name is 15; the action list's entries are 14. | Five sizes; paths 12, titles 15 semibold, action entries 15. |
| 5 | T3 | Windows: names and the chip at 15 and a note at 11, neither on Fluent 2's ramp. | Body 14 and Caption 12. |
| 6 | T4 | The name after a lead is bold on the Mac and semibold on Windows. | Semibold on both. |
| 7 | S4 | Windows: the drop's radius is 6 and the chip's 13, neither a Fluent token nor a capsule. | Drop 4 (`ControlCornerRadius`); chip a capsule. |
| 8 | Section 5 (one selection look) | Mac: the action list selects with the system accent and white text, while the **Results** use the Heat drop. | The same drop in both. |
| 9 | C8 | The drop's edge is Heat at 60%: 2.30:1 against a light **Panel** and 1.81:1 against its own fill, even on a solid ground, under the 3:1 a state's indicator needs. | Full Heat: 3.94 and 3.11. |
| 10 | C4 | Heat over the glass at its worst: 1.51:1 for the caret and the drop's edge in light appearance, against 3:1. The figure assumes the glass can let any wallpaper through untouched, which is not measured; Ember is under 3:1 on any ground between L\* 20.7 and 86.2. | Render the **Panel** over black, mid-grey and white wallpapers on GitHub Actions and measure what the glass lets through in light appearance, as was done for dark. If it still fails, settle it in an ADR: a darker Ember for the caret and edge in light appearance, or a stronger veil. The **Key Hint** keeps the selection readable meanwhile (C5). |
| 11 | G1 | The action list's heading is 30 tall. | 32. |
| 12 | T4 | A **Notice** is drawn in medium weight on the Mac, a third weight. | Regular, in secondary strength. |
| 13 | P10 | Heat's tints and Flick's glow are copied by hand into Swift, XAML and `flick.py`. They agree today. | Generated from the tokens (ADR 0014). |
| 14 | C5, C9 | Under Increase Contrast the Mac draws the **Completion** solid and typed text at 85%, so "ter" and "minal" read as one word; in a Windows contrast theme only grey tells them apart. | The **Completion** underlined on both; on the Mac, typed text solid and faint text at the secondary strength. |

---

## 13. What the research suggests next

Proposals from the research, not rules: each would change what Ferrolight does, so each needs the owner's decision, and an ADR where it is hard to reverse. They are ordered by how directly they serve the promise. A source given only by section and opportunity is in `launcher_ux_patterns.md`.

| # | Proposal | Why | Source |
|---|---|---|---|
| 1 | **Mark why a loose match matched.** For initials and loose **Tiers** only, underline the letters that matched (never colour them), so "vsc" visibly lands on **V**isual **S**tudio **C**ode. | Teaches initials without a **Tip**, and makes a surprising match trustworthy instead of an M. | `launcher_ux_patterns.md` §3, opportunity 6 |
| 2 | **Undo a forgotten Pick too.** Forgetting a **Pick** offers "⌘Z to undo" for a few seconds, as deleting a clipboard entry does (E12). | Undo makes trying safe; questions cost an M each time. | §5; `ux_psychology_and_laws.md` §5 |
| 3 | **Teach the next key when it would have helped.** After "visual studio code" is typed in full three times, the next **Tip** is "vsc finds Visual Studio Code"; after ↓↓↓ to the same row, "⌘4 opens it at once". The core chooses; nothing leaves the device. | Hints tied to what the person just did beat general ones. | `ux_psychology_and_laws.md` §3; `launcher_ux_patterns.md` opportunity 5 |
| 4 | **Tell look-alike Results apart.** When two share a name, show the shortest part of each folder that differs (`Work/…/Taxes`, `Personal/…/Taxes`). | Removes the M of telling them apart. | §3, opportunity 7 |
| 5 | **One quiet accessory.** "2d" at the right of a file changed in the last week, in secondary, hidden while the **Preview** is open. | Answers "is this the one I edited?" without opening it. | §3, opportunity 8 |
| 6 | **Text size.** Default, Large and Larger, scaling every token together, and following Windows' own text-size setting. | Raycast, PowerToys Run and Alfred all offer it; Ferrolight does not. | §11, opportunity 12 |
| 7 | **Every key, on request.** `?` or a `/keys` **Scope** lists every key and action, filtered as the person types, from the same core table as the **Key Hints**. | Linear and GitHub answer `?` with their keys. | §4, opportunity 17 |
| 8 | **A first run that is practice.** Setup ends by asking the person to press their hotkey, type "vsc" and press Return, on their own computer. | Superhuman: optional checklists did nothing; practising two real keys raised their use by half. | §8, opportunity 15 |
| 9 | **Show the speed, honestly.** An About line such as "Last search: 3 ms over 412,000 names", measured on the device and sent nowhere. | Makes the USP something a person can check. | §10, opportunity 13 |
| 10 | **A private empty Panel while sharing the screen.** Keep the empty **Panel** bare while the screen is shared or recorded, if each system reports that reliably. | Learned **Items** can reveal what someone works on. | §2, opportunity 9 |

---

## 14. Changing this rulebook

- A rule changes in a pull request to this file, saying why. If the change is hard to reverse, it also gets an ADR.
- A new value is a token first (section 4).
- A new rule says how it is checked. A rule nobody can check is a wish, and is written in section 2 as a principle instead.
- When research changes a rule, the note it comes from is updated too.
