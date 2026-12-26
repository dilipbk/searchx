# A clipboard entry's Preview shows all that was copied

ADR 0012 left clipboard entries for later: their **Preview** showed a symbol and the row's own words. But a clipboard entry has nowhere else to be read. Enter opens a file, and pastes an entry, so whoever wants to know which of two long texts is the right one had to paste both. So the **Preview** of a clipboard entry shows all of what was copied.

## What it shows

| Copied | Preview |
|---|---|
| Text, a link or an email address | The whole text in the system font, with its line breaks, scrolled in place |
| Code | The same, in the fixed-width font and in four colours ([ADR 0018](0018-code-in-the-preview-has-four-colours.md)) |
| A color | A swatch as large as there is room for, and under it the color as HEX, RGB, HSL and OKLCH |
| An image | The image as large as there is room for, never enlarged; its row's small picture until that is ready |
| One file, folder or app | What ADR 0012 shows of it, or "File no longer there" |
| Several files | Their names, one on each line, scrolled in place |

- Under it is what it is, in a line: "Text · 1,284 characters", "Color", "Image · 2560 × 1440 · 3.1 MB", "3 items", or a file's name. Then where it was copied from, if known, and when: "Copied from Notes · 1 min ago".
- A link is never followed: no picture or title of the page. That would tell its server what was copied (ADR 0006).
- What is read is decrypted by the core for this alone, and forgotten when the selection moves on or the **Panel** hides. It is never logged and never written to disk.

## How it behaves

- **Scrolling:** with the wheel or the trackpad over the **Preview**, or `⌥↓` and `⌥↑` on macOS and `Alt+↓` and `Alt+↑` on Windows, by what is seen less a line. The arrows alone still move the selection, and the search field keeps the keyboard. While there is more below, the text fades out at the bottom (`panel.previewFade`) and "⌥↓ Scroll" stands at the right of what it is. A contrast theme on Windows has no fade.
- **Copying a color:** the action list of a color has "Copy as HEX", "Copy as RGB", "Copy as HSL" and "Copy as OKLCH". The core writes each one, so both systems copy the same words. Half-transparent colors keep their transparency.
- **Turning it on:** the action list of a clipboard entry now has "Show Preview" or "Hide Preview" too.
- **Staying fast:** an entry is read off the main thread, on a queue apart from files, so a copied file on a disk that does not answer holds up no text. A long text is laid out 2,000 characters at a time, the next piece as it is scrolled to, so a megabyte costs no more to show than a page. An image is decoded off the main thread at the size it is drawn. The **Preview** may still add at most 2 ms to a key press, now also measured on the Mac over long texts, colors and large photos. On the Mac it is drawn after the frame of the key that moved the selection, so it follows the selection one frame later: drawn with the key, it added about 3 ms for a text or a photo and 8 ms for a color.

## Considered Options

- **A separate window for the whole text:** more room, but another thing to open and close, and it hides the list. The person asked for either a window or scrolling; scrolling needs no extra step, and it is kept only while it meets the speed rule above.
- **The first lines only, as for a file:** cheaper, but a file can be opened to read the rest, and an entry cannot.
- **Plain arrows, or Page Down, to scroll:** the arrows move the selection everywhere in Ferrolight, and many Mac keyboards have no Page Down key.
- **Selecting part of the text to copy it:** it would take the keyboard from the search field. Paste the whole and cut it there.

## Consequences

ADR 0012's rule that the **Preview** does not scroll and takes no clicks still holds for everything but a text; there it takes the wheel and nothing else. A file's text now scrolls the same way (ADR 0012). Text written as `oklch(…)` is not yet recognised as a color when it is copied.
