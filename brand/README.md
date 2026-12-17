# Brand sources

Ferrolight's brand marks start here: the app icon, the menu-bar and tray glyph, and the wordmark (ADR 0010, issue #153). The macOS `.icon` and the Windows `.ico` and tray glyph (#156) are built from these sources, and so is the Setup welcome page (#154, #157). A designer polishes the icon before 2.0.

- `tools/draw.py` draws every file below from one geometry, the F mark's. Run it from the repository root after changing it: `python3 brand/tools/draw.py`. The wordmark needs `fontTools` and Inter Display Black (SIL Open Font Licence). Its letters are turned into paths, so the SVG needs no font.
- `icon/Ferrolight.icon` is the Icon Composer document for macOS 26. It holds two layers, the F and the Molten parallelogram, each on transparency, with the tile's fill and the F's Heat gradient set for each appearance. It opens in Icon Composer, and `scripts/bundle-macos-app.sh` compiles it with `actool`.
- `icon/ferrolight-icon-dark.svg` and `icon/ferrolight-icon-light.svg` are the whole icon on its tile, in dark and light appearance. They are previews, and the starting point for the Windows `.ico`.
- `glyph/menu-bar-glyph.svg` is the menu-bar and tray glyph, in one colour on transparency. The Mac draws the same shape from `macos/Sources/FerrolightKit/MenuBarGlyph.swift`, which `draw.py` writes.
- `wordmark/ferrolight-wordmark.svg` is the wordmark: "Ferrolight" filled with Heat, with a Molten droplet as the dot of its i. The Mac draws it from `macos/Sources/FerrolightKit/Wordmark.swift`, which `draw.py` writes.
- `tools/flick.py` draws Flick, Ferrolight's character (ADR 0013, issue #194): a small flame in Heat with a face, who holds up a sign for each Tip. Run it from the repository root after changing it: `python3 brand/tools/flick.py`. It needs `fontTools` and Inter Bold (SIL Open Font Licence), from which the text on the signs and the z's are turned into paths, so neither app needs a font. Its tests run with `python3 -m unittest discover -s brand/tools -p "test_*.py"`, and CI checks that what it writes is current. Every part is a path in a 200 × 200 box, y down, in absolute M, L, C and Z, which SVG, Core Graphics and XAML read alike. Each part that moves (the body, each eye, the pupils and their glints, the right arm, the clock's hand, the z's) is a path of its own, and the files give the point each turns or scales about and ADR 0013's motion. It writes:
  - `flick/flick-*.svg`: Flick at rest, waving, beaming, asleep, and holding up each sign, each part a path named by its `id`; `flick/flick-all-light.svg` and `flick/flick-all-dark.svg` show them all on the Tip's tint, as the Preview will.
  - `macos/Sources/FerrolightKit/FlickDrawing.swift`: the parts as `CGPath`s, for the Mac (#196).
  - `windows/src/Ferrolight.Shell/FlickDrawing.cs`: the parts as XAML path data, for Windows (#197).
- `prompts/nano-banana-3.md` is the brief given to an image model for the reference images the owner chose from.

Colours: Ember `#D9481F`, Molten `#F5A524`, Heat (the gradient from Ember to Molten), near-black `#121012`, near-white `#F7F5F2`.
