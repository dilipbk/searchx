# A stronger light veil keeps Heat visible over the glass

The caret and the drop's edge are Heat at full strength, and as a state's indicator they need 3:1 against what is behind them (WCAG 1.4.11, rule C4). On the Mac the **Panel** is glass with a veil laid inside it (`opacity.veil.*`), so what is behind them depends on the wallpaper.

Until now the light glass was modelled as letting any grey through, which put Ember at 1.51:1 over a mid-grey wallpaper. It was then measured on a Mac with `FerrolightSnapshots --glass` (#217): the **Panel** shown over black, mid-grey and white wallpapers. In light appearance, with the veil at 0.6, the glass showed 213 over black, 233 over mid-grey and 255 over white. The glass itself whitens what is behind it: before the veil, a black wallpaper comes through as 150, not 0. The worst wallpaper is therefore black, and Ember (`#D9481F`) reached 2.92:1 on its 213 ground, just under 3:1.

So the light veil is now **0.67**. Over a black wallpaper the ground becomes 220, and Ember reaches 3.14:1. `tokens.py` models the light glass as letting through greys from 150 to 255, as does the Mac's `LegibilityTests`, and C4 is now a must-pass check in both.

## Considered Options

- **A darker Ember for the caret and the edge in light appearance** (`#D5471E` reaches 3.03:1). This would make Heat two colours in one appearance, where ADR 0010 gives it one, for a margin of only 0.03.
- **Accept 2.92:1**, with the **Key Hint** still showing the selection (C5). This falls short of WCAG 1.4.11 for the caret, which has no second sign.
- **A stronger veil**, as chosen. It keeps one Ember. The cost is a light **Panel** that shows a little less of the wallpaper.

## Consequences

The light **Panel** is slightly milkier. Its text gains contrast: primary text now reaches 11.77:1, secondary 8.70:1 and faint 4.39:1 over the worst wallpaper. The figures are medians from one Mac's display, and the glass varies a little across the **Panel**, so the margin over 3:1 is small. A later measurement that shows a darker floor than 150 changes `GLASS` in `tokens.py` and `through` in `LegibilityTests`, and may need a stronger veil.

Dark appearance is unchanged. Its model keeps up to 80% of white coming through, from the earlier screenshot over a beach photo, although this measurement suggests less. Windows lays no veil, so this decision does not touch it. What its acrylic lets through is still to measure.
