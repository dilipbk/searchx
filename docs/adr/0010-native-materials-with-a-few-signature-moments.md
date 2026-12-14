# Native materials, with a few signature moments in Heat

Ferrolight's look starts from each operating system's own design system, Liquid Glass on macOS 26 and Fluent 2 on Windows 11, and adds a brand in only a few places. The brand idea is ferrofluid and hot iron. Before this decision Ferrolight had almost no identity: no app icon, stock search symbols and the system accent. The redesign covers every surface: the **Panel** first, then Setup, Settings, the update window, the menu-bar and tray glyph, and the app icon. Usability fixes found along the way are part of it.

## Heat

The accent is a pair of colours called Heat: Ember `#D9481F` in light appearance and Molten `#F5A524` in dark. Each passes 3:1 against its background for non-text use. Heat is used only for the signature moments: the **Selected Result**'s drop, the caret, the **Scope** chip and keyboard focus. It is never used for text. Ordinary controls in Settings and Setup keep the system accent. Under Increase Contrast on macOS, or a contrast theme on Windows, the system colours are used. There is no setting to change Heat. The fixed brand marks (the app icon, the wordmark and the website) use the whole range from Ember to Molten.

## The Panel

- **macOS:** an `NSGlassEffectView` in the regular style, untinted, so the person's own clear or tinted choice in macOS 27 applies. About 680 px wide, with corners of about 26 px.
- **Windows:** the **Panel** keeps `DesktopAcrylicBackdrop` and 8 px corners. Settings, Setup and the update window move from a solid background to Mica.
- **The Selected Result** is a "liquid-metal drop": a capsule with a faint Heat tint and a Heat edge, about 16 px radius on the Mac and 6 px on Windows. It slides to the next **Result** with a spring and stretches slightly between rows. The row's text keeps its normal colour. Under Reduce Motion, or with animations off in Windows, it jumps without motion.
- **Summon:** the **Panel** is at full size on its first frame and takes keys at once. An optional settling of the material lasts under 150 ms, never delays typing, and is left out under Reduce Motion.
- **While typing,** **Result** rows never animate. The drop is the only thing that moves.
- **Rows** lose their kind chips. VoiceOver and Narrator still read the kind.
- **Key Hints** are shown only on the **Selected Result**: `↵ Open · ⌘K Actions` on the Mac, `Enter Open · Ctrl+K Actions` on Windows, and Copy on an **Instant Answer**.
- **Paths on Windows:** a folder inside the user folder is shown without `C:\Users\name\`, as `Documents\Taxes`. Outside it, the full path is shown. The Mac already writes the home folder as `~`.
- **The empty Panel** stays a bare field, or the learned **Items**. The brand shows there only in the Heat caret and the placeholder "Apps, files, answers…".

## Brand marks

- **Fonts:** the interface uses only the system fonts, SF Pro and Segoe UI Variable. The wordmark is set in the system font's heavy weight, spaced by hand and filled with the Heat gradient. The dot of its i is a Molten droplet.
- **App icon:** a glossy black seven-spike ferrofluid on a near-black tile, lit from behind by a Molten-to-Ember glow, with a thin Ember rim. Its seven-spike outline, in one colour, is the menu-bar and tray glyph. The agent draws it and builds every size and format: an `.icon` made with Icon Composer for macOS 26, and an `.ico` for Windows. A designer polishes it before 1.0.
- **Setup** opens with a welcome page: the icon on glass, the wordmark, one sentence and Continue.

## Considered Options

- **Fully custom chrome**, with Ferrolight's own window shapes, materials and controls: the loudest brand, but it would look foreign on both systems and would have to be redrawn whenever they change.
- **Native only, with the system accent:** what Ferrolight had. It is correct but anonymous; nothing says it is Ferrolight.
- **An accent the person can choose:** a setting to build, test and screenshot in every colour, for a brand that should stay the same.
- **Heat on every control in Settings and Setup:** fights the system's own controls and wears the accent out. It is kept for the moments that matter.
- **Kind chips on every row:** they repeat what the icon already says, and make each row busier. Screen readers keep the kind.
- **Key Hints on every row:** the same keys repeated down the list. On the **Selected Result** they say what Enter will do to the row that Enter acts on.
- **A custom typeface:** a download and a licence to check, and worse text rendering than the system fonts on each platform.

## Consequences

The macOS look needs Liquid Glass, so the Mac minimum rises to macOS 26 (ADR 0011). Heat, the drop and the **Key Hints** are drawn by each interface, but what a **Key Hint** offers comes from the core's actions for the **Result** (ADR 0004). Each interface's screenshots now cover light, dark and high-contrast appearances. The redesign is built before the File preview design session, macOS first and then Windows, in the order in `docs/FEATURES.md`.
