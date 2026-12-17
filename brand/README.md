# Brand sources

Ferrolight's brand marks start here: the app icon, the menu-bar and tray glyph, and the wordmark (ADR 0010, issue #153). The macOS `.icon` and the Windows `.ico` and tray glyph (#156) are built from these sources, and so is the Setup welcome page (#154, #157). A designer polishes the icon before 2.0.

- `tools/draw.py` draws every file below from one geometry, the F mark's. Run it from the repository root after changing it: `python3 brand/tools/draw.py`. The wordmark needs `fontTools` and Inter Display Black (SIL Open Font Licence). Its letters are turned into paths, so the SVG needs no font.
- `icon/Ferrolight.icon` is the Icon Composer document for macOS 26. It holds two layers, the F and the Molten parallelogram, each on transparency, with the tile's fill and the F's Heat gradient set for each appearance. It opens in Icon Composer, and `scripts/bundle-macos-app.sh` compiles it with `actool`.
- `icon/ferrolight-icon-dark.svg` and `icon/ferrolight-icon-light.svg` are the whole icon on its tile, in dark and light appearance. They are previews, and the starting point for the Windows `.ico`.
- `glyph/menu-bar-glyph.svg` is the menu-bar and tray glyph, in one colour on transparency. The Mac draws the same shape from `macos/Sources/FerrolightKit/MenuBarGlyph.swift`, which `draw.py` writes.
- `wordmark/ferrolight-wordmark.svg` is the wordmark: "Ferrolight" filled with Heat, with a Molten droplet as the dot of its i. The Mac draws it from `macos/Sources/FerrolightKit/Wordmark.swift`, which `draw.py` writes.
- `prompts/nano-banana-3.md` is the brief given to an image model for the reference images the owner chose from.

Colours: Ember `#D9481F`, Molten `#F5A524`, Heat (the gradient from Ember to Molten), near-black `#121012`, near-white `#F7F5F2`.
