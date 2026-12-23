# Flick shows a Tip in the Preview while no Result is selected

While the **Preview** is on and nothing is selected, as when the **Panel** opens with nothing typed, its place used to stay empty (#184). The person found that a waste of the space, and chose to fill it with a **Tip**: one short line about something Ferrolight can do, shown with Flick, Ferrolight's character. Flick is a small flame in Heat with a face. For each **Tip** it holds up a sign, such as a `/` for **Scopes** or a `Tab` key for **Completion**. A new **Tip** follows every 7 seconds. This amends ADR 0010, which keeps Heat to a few signature moments, and ADR 0012, which keeps the **Preview** still. Flick is one more signature moment. The **Preview** of a **Selected Result** stays as ADR 0012 decided: still, and without Heat.

## When a Tip shows

- Only while the **Preview** is on, a **Result** is listed as a row and none is selected. With the **Preview** off, the **Panel** stays 680 wide and shows no **Tip**.
- As soon as a **Result** is selected, by the arrow keys, by typing or by the pointer, its **Preview** replaces the **Tip** at once, with no fade. When nothing is selected again, a **Tip** returns.
- It takes no clicks and never takes the keyboard from the search field, as ADR 0012 says of the **Preview**.

## The Tips

The core holds the **Tips**, their order, and the keys each names on each operating system (ADR 0004). Each **Tip** has a title, one or two sentences, and the sign Flick holds.

| Sign | Title | Text on macOS (keys on Windows) |
|---|---|---|
| `/` | Narrow with / | Type / to see what you can search alone, then press Tab. Typing clip, app or file works too. |
| `=` | Sums you did before | Type = to bring back past calculations, newest first. Enter copies the answer again. |
| `%` | Answers in the field | Type 120 + 15% and 138 appears in the field as you type. Enter copies it. |
| `$` | Money and measures | Try 100 usd in npr or 5 km in mi. Exchange rates refresh once a day. |
| A clock | Time zones and dates | Ask 3pm PST in Kathmandu or days until 25 dec. |
| `vsc` | Type the initials | vsc finds Visual Studio Code. Initials work for apps, files and settings. |
| A menu | More than open | ⌘K (Ctrl+K) lists what else you can do: reveal in Finder (File Explorer), copy the path, open with another app. |
| `1` | Open by number | Hold ⌘ (Ctrl) to see row numbers. ⌘1 to ⌘9 (Ctrl+1 to Ctrl+9) opens that row at once. |
| A clipboard | What you copied earlier | Type clip, then Tab, to search what you copied. Enter pastes it into the app you were in; ⌥↩ (Alt+Enter) keeps formatting. |
| None: Flick sleeps | Your Mac (PC) on command | Type lock, sleep or dark mode. **Commands** run from the same field. |
| A star, and Flick beams | It learns your picks | Choose a **Result** once and it comes first the next time you type the same thing. |
| `Tab` | Tab finishes the word | Grey text after what you typed is your earlier choice. Tab accepts it. |
| An eye | Hide this pane | ⌘Y (Alt+P) hides or shows the **Preview**, for a narrower **Panel**. |

- The order is fixed. Each time the **Panel** opens, the **Tips** go on from the one after the last shown, so each is seen in turn. The core remembers which was last only while Ferrolight runs; it is not saved.
- The core leaves out a **Tip** about something switched off: the clipboard **Tip** while clipboard history is off, and the money **Tip** while exchange rates are not downloaded.
- A sign is part of the picture. What it means is always in the words below it, which are never in Heat (ADR 0010).

## Flick

- **Shape:** a teardrop flame with a curled tip, filled with Heat from Molten at the top to Ember at the bottom, with a pale highlight. White eyes with near-black pupils, soft cheeks, a small smile and two short arms. It has a soft shadow below it, and stands in a soft glow of Heat at the top of the **Preview**, about 276 by 196 at its default size: Molten at about a quarter strength behind Flick, fading to nothing with no edge, like light from the flame. There is no box behind it. The title and text are under it.
- **Poses:** at rest, holding up a sign in its right hand, waving, beaming (eyes closed in a smile) and asleep (eyes closed, with drifting z's). The **Tips** use holding, sleeping and beaming.
- **One drawing for both systems:** Flick's shapes and its signs are drawn once, as vector paths, by a script in `brand/tools/`, the way the icon and wordmark are. It writes them as SVG files under `brand/flick/`, as Swift for the Mac, and as path data for Windows, which XAML reads in the same notation as SVG. Each interface draws and animates them natively: Core Animation on the Mac, the Composition layer on Windows. Neither ships a player for animation files.

## Motion

Each movement is slow and small, and none is needed to read the **Tip**:

| Movement | Size and timing |
|---|---|
| Breathing | Flick rises 5 px and settles, every 3.2 s |
| Flicker | The flame stretches 4% upward and narrows 2% from its base, every 1.7 s |
| Blink | Both eyes close for about 0.2 s, every 4.6 s |
| Its sign's own motion | The clock's hand turns once every 6 s; the z's drift up and fade every 2.6 s |
| Watching | While the pointer is over the **Panel**, the pupils turn up to 4 px towards it. Otherwise they look ahead. No pointer position is read while the pointer is elsewhere |
| Changing **Tip** | Every 7 s, Flick lowers its arm and the old sign over 0.24 s, the sign fading as it drops. The title and text cross-fade. Flick raises its arm with the new sign over 0.38 s, overshooting a little. Flick itself never fades or slides, and keeps breathing. For the Commands **Tip** it lowers its arm and falls asleep; from that **Tip** it raises its arm at once |

- Nothing moves while the **Panel** is hidden, so Ferrolight still uses no processor then.
- **Reduce Motion** on macOS, or animations turned off in Windows: Flick is still, its eyes look ahead, and the **Tip** does not change while the **Panel** shows. The next one shows the next time the **Panel** opens, with no fade.
- **Increase Contrast** on macOS, or a contrast theme on Windows: Flick and its glow are left out, and the **Tip** is text alone in the system's colours.

## Screen readers

Flick is decoration, hidden from VoiceOver and Narrator. The **Preview** reads as one element, "Tip:", the title and the text. A **Tip** changing is not announced, as one every 7 seconds would interrupt.

## Considered Options

- **A different picture for each Tip,** in Heat with a small motion of its own (a search field, two clocks, three keys): tried in a prototype on 2026-12-17. The person found it impersonal; a character is more engaging.
- **Ferro, a horseshoe magnet that pulls the right thing to the top,** and **Glim, a firefly whose lamp glows:** drawn beside Flick in the same prototype, with every **Tip** for each in light and dark. The person liked Glim and Flick, and chose Flick. It is made of Heat itself, so it belongs to the brand most.
- **A plain line, "Select a Result to preview":** says what the space is for, and teaches nothing.
- **A pale Heat tint behind Flick, and each Tip fading in, rising 8 px:** built first, in #196 and #197. Seen on the Mac on 2026-12-17, the person found the solid tint a muddy box on the glass, and the fade made the whole Tip look swapped out rather than shown by Flick. A prototype compared the tint, a soft glow and a drop shadow, with Flick lowering and raising its sign; the person chose the glow and the arm.
- **An animation file played by a library,** such as Lottie or Rive: one file for both systems, with richer motion, but a player to ship and keep up to date in each app, and its licence to check. The motion here is a few simple movements that each system already does well.
- **Tips in a random order:** some would repeat and others not show for a long while. A fixed order shows each in turn.
- **A setting to turn Tips off:** not now. The **Preview** can be hidden with ⌘Y or Alt+P, which takes the **Tip** away with it. If people find the **Tips** in the way, a setting can be added.

## Consequences

The core gains the **Tips** and says which comes next; the interfaces draw Flick, run the 7-second timer and ask the core for the next **Tip**. Each interface's screenshots gain the **Tip** in light, dark and high-contrast appearance, and with Reduce Motion. The Windows **Tip** is built after the Mac's, in the Windows **Preview** (#174). New **Tips** can be added to the core's list as features arrive, each with a sign drawn by the script. Flick may appear elsewhere later, such as on the Setup welcome page, but each such use is its own decision.
