# The Preview is a still picture or the first lines, beside the Results

A person looking for a file often sees several with similar names. The **Preview** shows what the **Selected Result** holds, beside the **Results**, so they can tell which one they want before pressing Enter. It is for picking the right file, not for reading it: Enter opens it for that. So it is a still picture or the first lines of text, and it follows the selection as the arrow keys move it. The search field keeps the keyboard throughout.

## What it shows

The core decides which of three things a **Result** gets, and reads the text. The interface asks the operating system for the picture, and draws (ADR 0004).

| Selected Result | Preview |
|---|---|
| Text, code, Markdown, CSV and TSV | The first 16 KB, as written, scrolled in place as a copied text is ([ADR 0016](0016-a-copied-thing-is-previewed-whole.md)): Markdown is not rendered. Code is drawn in four colours ([ADR 0018](0018-code-in-the-preview-has-four-colours.md)) |
| Any other file, such as an image, PDF, video, audio or Office file | A still picture from the operating system: the image, the first page, a frame, the artwork. A large icon if it has none |
| Folder or app | A large icon |
| A file that is not downloaded from a cloud folder | A large icon. Nothing is ever downloaded for a **Preview** |
| A link | A large icon. It is not followed, as it could lead to another computer |
| On Windows, a file on a share or a network drive, a shortcut, and a file that is neither text nor a known image, video, audio or document type | A large icon. It is on, or could name an icon on, another computer, and Windows would send the person's credentials there only because the file was selected (#75, ADR 0006) |
| A clipboard entry | All that was copied ([ADR 0016](0016-a-copied-thing-is-previewed-whole.md)) |
| Any other **Result** | Its icon or symbol, and its name |

- Text is in one small fixed-width font, whatever the file, and a line too long for the **Preview** goes on in the next. Code and tables stay aligned, and a paragraph written as one long line can be read.
- Under it are the name and, for a file, its type, size and the date it last changed; for an image also its size in pixels, as it is turned to be seen, which the operating system reads from its header. A folder has no size, nor has a package that macOS shows as one file, as its size would mean reading everything in it.
- Whether a file is text is told from what it holds: its first 16 KB are UTF-8 with no zero bytes, or UTF-16 with a byte order mark. No more than that is read, and a longer file's text ends in "…", so that its end is not taken for the file's. An image, video, audio or document file is never taken for text (an SVG or RTF file gets a picture), except plain text, Markdown, CSV and TSV.
- If the operating system has no picture, or takes over 2 seconds, the icon stays.
- Ferrolight never writes to disk, logs or sends what it reads for a **Preview**, and forgets it when the **Panel** hides. The operating system may keep its pictures in its own cache, as it does for Finder and File Explorer.
- Reading text is a part of the core of its own. The index still never opens a file. A file counts as not downloaded when macOS marks it dataless, or Windows marks it offline or to be recalled when opened or read.

## How it behaves

- **Turning it on:** `⌘Y` on macOS, Finder's key for Quick Look; `Alt+P` on Windows, File Explorer's key for its preview pane, as `Ctrl+Y` is Redo there. The action list (`⌘K`, `Ctrl+K`) has "Show Preview" or "Hide Preview" for an app, file, folder or clipboard entry. It is not a **Key Hint**. It is off at first.
- **Staying on:** it stays on or off until changed, and after a restart. The core keeps it in the settings file as `general.show_preview`. If that file cannot be written, the key still works and the core keeps the choice until Ferrolight quits. The Settings window has no control for it.
- **Size:** while it is on, the **Panel** is 1,020 wide instead of 680, always, so that it never changes width while someone types. The **Results** keep their 680 and the **Preview** takes 340 at their right, under the search field, which spans both. With any **Result** listed as a row, the **Panel** is as tall as eight rows. With none, there is no **Preview** and the height is what it is today: the field alone, also when an **Instant Answer** is drawn in it, or the field and "No matches". Turned on or off while the **Panel** shows, it widens or narrows about its middle, so that it stays centred. On a screen too narrow for that, the **Preview** shrinks first, down to 220, then the **Results**.
- **Loading:** the **Results** are drawn first, and nothing about the **Preview** runs on the main thread except drawing it. The name changes with the selection, and the details follow as soon as they are read. The picture's place is empty for up to 100 ms, so that a quick picture does not flash an icon first; then the icon shows until the picture is ready. Moving on cancels what was loading, or discards it when it arrives where the operating system cannot cancel, as on Windows.
- **Action list:** while it is open, the **Preview** stays on the **Result** the list is about.
- **Mouse:** the **Preview** does not scroll and takes no clicks, except that a text scrolls ([ADR 0016](0016-a-copied-thing-is-previewed-whole.md)).
- **Look:** native, with one system separator between it and the **Results**. No Heat (ADR 0010) and no animation. While no **Result** is selected, it shows a **Tip** with Flick instead, which has both (ADR 0013).
- **Screen readers:** one element, "Preview of" and the name, with the details. It is never in the way of the arrow keys.

## Considered Options

- **A large preview over the Results,** with scrolling and playback: better for reading, but it hides the list, so comparing files is slower. The person chose the side preview.
- **Apple's Quick Look view inside the Panel** (`QLPreviewView`): covers the most types, with scrolling and playback. It is heavier on each arrow key, might take the keyboard from the search field, which hides the **Panel**, and Windows has nothing equal, so the two would differ.
- **Our own viewer for each type:** full control, and by far the most code, written once for each operating system.
- **Pictures from the operating system for text too:** tried on 2026-12-15 on a Mac with macOS 27, with up to eight files of each type from a real home folder. It made no picture of a Markdown file or of any Rust file tried, and took up to 853 ms for the text files it could draw. Reading 16 KB took under 2 ms.

In the same trial the median time to a picture was 10 ms for images, 15 ms for audio, 30 ms for video, 32 ms for PDFs and 265 ms for Office files; the slowest was 417 ms.

## Consequences

At first only as many lines as fit were drawn, and nothing scrolled. Once a copied text scrolled, a file's that did not felt broken beside it, so since #240 both do.

Audio and video do not play in the **Preview**, which the feature list first suggested. Clipboard entries first showed no more than their row does; since [ADR 0016](0016-a-copied-thing-is-previewed-whole.md) they show all that was copied. The keystroke target of 16 ms must hold with the **Preview** on, so `--measure` gains a run with it on. When this was built, the target was already missed without it (32.7 ms at the 95th percentile on 7 December 2026), so until that is fixed the **Preview** may add at most 2 ms to the 95th percentile measured in the same run. The Windows pictures come from `IShellItemImageFactory`, which Ferrolight already uses for icons; its speed, and whether it ever downloads a cloud file, are checked when that piece is built.
