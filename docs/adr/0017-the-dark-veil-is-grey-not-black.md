# The dark veil is grey, not black

In dark appearance the Mac's **Panel** looked far darker than the system's own Liquid Glass, and the person said so. The veil laid inside the glass (`opacity.veil.*`) was black at 0.55. It is there so that text reads over a bright wallpaper, but it darkened a dark wallpaper just as much, where text reads without it.

What the glass lets through was read off the person's screenshot, by comparing the wallpaper beside the **Panel** with the glass over it. Before the veil, the glass turned a near-black page (37 of 255) into about 71 and a pale sky (154) into about 120. With the black veil they became 32 and 54.

So the dark veil is now a **dark grey, `#242424`, at 0.65** (`opacity.veil.darkLevel`, `opacity.veil.dark`):

| What the glass shows before the veil | Black at 0.55 | Grey at 0.65 |
|---|---|---|
| 71, over a near-black page | 32 | 48 |
| 120, over a pale sky | 54 | 65 |
| 204, over white, the worst | 92 | 95 |

Over white the ground stays nearly the same, so every contrast rule still holds: names 5.19:1, secondary text 4.60:1, faint text 3.20:1 and Heat 3.15:1. Secondary text is drawn a little stronger for this, at 0.77 instead of 0.75, in both appearances.

## Considered Options

- **No veil, or a much weaker black one,** as the system lays: the nearest to the default glass. Over a white page it leaves a ground of up to 204, where names have 1.5:1 and Heat 1.3:1. The veil was added because text was lost over a bright sky (LegibilityTests).
- **A veil that darkens only what is bright** (a darken blend): keeps dark wallpapers as they are, but turns bright colours grey one channel at a time, and whether macOS blends it with what is behind the glass is not documented.
- **A lighter grey still** (`#303030` at 0.7): 55 over a near-black page, but a third less of the wallpaper's colour comes through than before, so it looks less like glass.

## Consequences

The dark **Panel** is lighter over dark and middling wallpapers, though still darker than bare glass, and a little less of the wallpaper's colour comes through: 35% instead of 45% of what the glass shows. Light appearance keeps its white veil (ADR 0015), and Windows lays none.

The figures come from one person's screenshot. GitHub's Macs draw the glass almost solid, so how it looks on a real Mac is for the owner to judge.
