# Image-model prompts for Ferrolight's brand marks

These prompts are for the image model Nano Banana 3. They produce the reference images for the app icon, the menu-bar glyph and the wordmark (issue #153). The finished marks are drawn as vectors in this folder from whichever results the owner picks.

**About the guidance used.** Google's own prompting guide for Nano Banana 3 could not be read from the session that wrote these prompts, because its network blocks those pages. The prompts therefore follow the guidance Google published for the earlier Nano Banana models, which should still hold:

- Describe the scene in full sentences, not lists of keywords.
- Put any text the image must show in quotation marks, and spell it out.
- Say what should be there instead of what should not. A short "Avoid" line still helps.
- Name the aspect ratio and resolution.
- Correct a result with a follow-up edit in the same conversation instead of starting again.

Use the highest resolution and the highest thinking level the tool offers.

**Paste order.** Paste the brand brief first, then one asset prompt below it, in the same message. Start a new conversation for each asset, so that one asset's look does not leak into the next. When an asset prompt asks for a reference image, attach the image the owner picked from an earlier step.

---

## 0. Brand brief (paste above every asset prompt)

```
You are designing the brand marks for Ferrolight, a keyboard-first launcher for the Mac (and later Windows and Linux). A person presses a hotkey, starts typing, and Ferrolight instantly finds their apps, files and folders, and answers calculations, unit conversions and currency conversions as they type. It is one very fast core written in Rust, with a native interface on each operating system. It is private and local: no account, no telemetry, nothing leaves the computer. It is fast: it searches a million file names in under 10 milliseconds.

The brand idea is ferrofluid and hot iron. Ferrofluid is a glossy black magnetic liquid. When a magnet is held under it, it rises into a crown of sharp, smooth, mirror-black spikes. Here, that black liquid is lit from behind by the heat of glowing iron. The feeling is precise, quick, dense, calm and quietly powerful: a small, perfect object, not a busy illustration.

Brand colours, which must be used exactly:
- Ember #D9481F, a deep red-orange (hot iron).
- Molten #F5A524, a warm golden amber (molten metal).
- Heat is the gradient from Ember #D9481F to Molten #F5A524.
- Near-black #121012 for the tile, a warm black that is not pure #000000.
- Ferrofluid black #050506, with glossy reflections.
Use no other hues: no blue, no purple, no green, no cyan, and no rainbow sheen.

Style: a modern premium macOS app icon. It is clean, centred and mostly flat in composition, with one hero object rendered in soft, high-quality 3D. The lighting is controlled and studio-like. There is no clutter, no scene, no props, no particles, no smoke, no sparks and no lens flare. It must stay legible when shrunk to 16 × 16 pixels, so it needs a strong, simple silhouette and large areas of contrast.

Never include: a magnifying glass, a search bar, a text cursor, a keyboard or keys, a lightning bolt, a rocket, a flame symbol, a crown, a gear, any letters or numbers (except in the wordmark), any imitation of the Spotlight, Raycast, Alfred, Finder or any other product's icon, any photorealistic background, or a watermark.
```

---

## 1. App icon: full composition (concept 1b, "black ferrofluid")

Use this one first. It gives the look the other prompts break into layers. Generate several and pick one.

```
Create the Ferrolight app icon as a single square image, 1:1, at 2048 × 2048 pixels.

Show a macOS 26 app icon tile: a rounded square (a squircle with continuous corners, corner radius about 22% of its width), filling about 82% of the image, centred, on a plain flat mid-grey #808080 backdrop. The tile surface is near-black #121012, smooth and matte, very slightly lighter towards its top edge. A thin Ember #D9481F rim runs all the way around the tile's edge, about 1% of the tile's width, crisp and even, like the edge of a hot iron plate catching light.

In the centre of the tile sits a small pool of glossy black ferrofluid (#050506) that rises into exactly seven sharp spikes, seen from straight in front and slightly above. The spikes are arranged in one row, symmetrical about the centre: the middle spike is the tallest, and the three spikes on each side step down in height towards the edges, so the outline forms a gentle arch. Each spike is a smooth, slightly concave cone with a needle-sharp tip, and they all flow out of one continuous rounded base, like real ferrofluid over a magnet, with smooth liquid fillets where they meet. The whole ferrofluid shape takes up about 60% of the tile's width, and its base sits slightly below the tile's centre.

The ferrofluid is lit from behind. A soft glow sits directly behind the spikes: Molten #F5A524 at its hot centre, turning to Ember #D9481F, then fading smoothly into the near-black tile. The glow is round and soft, wider than the spikes, and brightest just behind the middle spike, so the spikes stand out as a dark, crisp silhouette against it. The glossy black surface picks up thin Molten-to-Ember reflections along the edges of each spike, with one small, soft, warm-white specular highlight near the top left of the middle spike to show that it is wet and glossy. The spike faces stay deep black.

There is no text, letter, logo or symbol anywhere. The tile casts no drop shadow.

Avoid: a magnifying glass, a crown or flame shape, a hedgehog or sea urchin look, extra spikes, spikes of uneven sharpness, more than seven spikes, splashes, droplets, particles, smoke, any background scene, blue or purple tints, and any resemblance to another app's icon.
```

### Variations to try (swap in for the matching sentences above)

- **Spike arrangement B, "ring":** "…rises into exactly seven sharp spikes arranged in a ring, seen from about 35° above: six spikes evenly spaced in a circle around one taller central spike, all flowing out of one rounded black pool." (It reads more clearly as ferrofluid, but less clearly at 16 px.)
- **Spike arrangement C, "rising":** "…exactly seven spikes in one row that rise in height from left to right, the tallest at the right, like a level meter, all flowing from one rounded base." (It suggests speed and typing forward, but it is less calm.)
- **Glow, subtle:** "The glow is restrained: a small, low-intensity halo close behind the spikes, mostly Ember #D9481F with a little Molten #F5A524 at its core, so that the tile stays mostly dark."
- **Glow, strong:** "The glow is intense: a bright Molten #F5A524 core like white-hot iron behind the middle spike, spreading into Ember #D9481F across most of the tile before fading at the edges."

### Follow-up edits (in the same conversation, after a good result)

- "Keep everything exactly the same, but make sure there are exactly seven spikes: count them, and fix the count if it is wrong."
- "Keep everything the same, but make the spikes taller and sharper and the base smaller, so the silhouette reads at 16 pixels."
- "Keep everything the same, but reduce the glow's brightness by about 30%."
- "Keep everything the same, but make the Ember rim thinner and more even all the way around."

---

## 2. App icon layer: ferrofluid foreground only

For Icon Composer, which needs the foreground on its own. Attach the full composition you picked from prompt 1 as a reference image.

```
Using the attached Ferrolight icon as the exact reference for shape and lighting, create only the black ferrofluid object with its seven spikes. Leave out the tile, the rim and the glow behind it. Square image, 1:1, 2048 × 2048 pixels.

Place the ferrofluid, exactly as in the reference (same seven spikes, same proportions, same glossy black #050506 surface, same thin Molten #F5A524 and Ember #D9481F edge reflections and the one small warm-white highlight), centred on a perfectly flat, pure white #FFFFFF background with no shadow, no gradient, no floor and no reflection beneath it. The object takes up about 50% of the image's width. Its edges are crisp, so it can be cut out cleanly.

Avoid: a drop shadow, a ground plane, a grey or textured background, a glow or halo spilling onto the white, extra spikes, and any text.
```

(The white background is there so that the object can be cut out. Image models rarely produce true transparency. The vector version will be drawn on transparency in any case.)

---

## 3. App icon layer: background tile and glow, without the ferrofluid

Attach the full composition you picked from prompt 1 as a reference image.

```
Using the attached Ferrolight icon as the exact reference, create only its background: the near-black #121012 surface and the soft Molten-to-Ember glow, with the black ferrofluid removed. Square image, 1:1, 2048 × 2048 pixels. Fill the whole square edge to edge (full bleed) with no rounded corners and no rim, because the operating system applies the rounded shape itself.

The glow sits where it did in the reference, slightly below centre: Molten #F5A524 at its hot centre, turning to Ember #D9481F, then fading smoothly into the near-black #121012. It is a soft, perfectly smooth radial gradient with no banding, no texture and no noise.

Avoid: any object, spikes, text, vignette patterns, sparks and any other colour.
```

---

## 4. Menu-bar glyph

This produces a reference for a template image that macOS tints black or white. Attach the full composition you picked from prompt 1 as a reference image.

```
Using the seven-spike ferrofluid silhouette from the attached Ferrolight icon as the reference, create a menu-bar icon: a single flat, solid black #000000 silhouette on a pure white #FFFFFF background. Square image, 1:1, 1024 × 1024 pixels.

It is the exact outline of the seven spikes and their rounded base, simplified for tiny sizes: exactly seven spikes, symmetrical, with the middle one tallest and the others stepping down towards each side. The tips are sharp but not hair-thin, and the gaps between spikes are wide enough to stay open at 16 pixels. The bottom edge is a smooth, gentle curve. It is one solid filled shape in one colour, with no gradient, no shading, no highlight, no inner lines and no outline stroke. It fills about 80% of the width, centred, with even space around it.

The style matches the line weight and simplicity of Apple's SF Symbols, so that it sits comfortably next to the Wi-Fi, battery and clock icons in the macOS menu bar.

Avoid: any colour, grey, a magnifying glass, a crown look, a flame look, extra detail, text and a background shape such as a circle or a square.
```

### Variations to try

- **Outline instead of filled:** "…a single, even black outline stroke, about 7% of the image's width thick, tracing the seven spikes and the base, with a hollow inside and rounded joins." (The filled version is the safer choice at 16 px.)
- **Five-spike simplification:** only if seven spikes merge at 16 px. "…simplified to exactly five spikes…" This changes the brand mark, so the owner decides.

---

## 5. Wordmark

Image models often misspell words. This prompt spells the word out letter by letter. Use the result as a reference: the final wordmark is drawn as a vector from the system font.

```
Create the wordmark for a Mac app. It shows the single word "Ferrolight". It is spelled F, e, r, r, o, l, i, g, h, t: ten letters, with a capital F and the other nine letters lowercase. There is exactly one "i", and the word contains a double "r". No other words, letters, tagline or symbol appear. Wide image, 4:1, 4096 × 1024 pixels.

The lettering is a heavy, geometric-grotesque sans serif in the style of Apple's San Francisco (SF Pro) at its Heavy weight: compact, solid, with flat terminals and an even stroke. The letter spacing is set by hand, slightly tighter than the default, so that every gap between letters looks optically equal (watch the r-r, r-o and l-i-g pairs). The word sits centred, filling about 80% of the image's width.

The letters are filled with a smooth horizontal gradient called Heat: Ember #D9481F at the left edge of the F, moving evenly to Molten #F5A524 at the right edge of the t. The fill is flat, with no bevel, no outline, no 3D extrusion and no texture.

The dot of the "i" is replaced by a single droplet of molten metal, in solid Molten #F5A524: a smooth teardrop with its point facing upward, as if it is being drawn up by a magnet. It is slightly larger than a normal i-dot and sits in the usual dot position above the i's stem. It has one tiny soft highlight, and it is the only element with any sense of depth.

The background is a perfectly flat, pure white #FFFFFF.

Avoid: misspellings, extra or missing letters, a serif font, script or italic lettering, a lowercase f, a drop shadow, glow, any other colours, and any icon next to the word.
```

### Follow-up edits

- "Keep everything the same, but place the same wordmark on a flat near-black #121012 background, and make sure the Ember end still stands out against the dark."
- "Check the spelling letter by letter: F-e-r-r-o-l-i-g-h-t. Fix anything that differs, and change nothing else."
- "Keep everything the same, but make the droplet on the i smaller and closer to the stem."

---

## 6. Optional: Setup welcome page mood reference (#154 and #157)

This is not a deliverable of #153. It is a picture of how the marks will be used together, to judge them in context. Attach the icon and the wordmark you picked.

```
Using the attached Ferrolight icon and wordmark exactly as they are, create a mockup of a macOS 26 welcome window. Landscape, 16:10, 2560 × 1600 pixels. The window is a softly translucent Liquid Glass panel with gently rounded corners, floating over a blurred, neutral dark desktop wallpaper. The window is centred with generous space around it. In the window, the icon sits in the upper middle at about 128 points. Below it is the "Ferrolight" wordmark, spelled F-e-r-r-o-l-i-g-h-t. Below that is one short line of plain grey system text reading "Find any app, file or answer as you type." At the bottom right is a single standard blue macOS "Continue" button. Everything else is empty space. It is calm and minimal.

Avoid: extra text, extra buttons, illustrations, people, and any changes to the icon or the wordmark.
```

---

## Checklist for the picked images

- Count the spikes: there must be exactly seven.
- Shrink the icon and the glyph to 16 px and 32 px. Can you still count the spikes, or at least see a spiky ferrofluid arch?
- Check the colours with a colour picker: Ember about #D9481F, Molten about #F5A524, and the tile a warm near-black, not blue-black.
- Check the wordmark's spelling letter by letter.
- Check that nothing looks like a magnifying glass, a crown or another product's icon.

Bring back the full icon composition, plus the layer and glyph results if you made them, and a wordmark. The vector sources (`.svg`), the `.icon` for Icon Composer and the template glyph are built from them in this folder.
