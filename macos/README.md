# Ferrolight for macOS

The macOS interface: an AppKit floating panel with SwiftUI contents over the Rust
core (ADR 0003). It needs macOS 14 or later, Xcode and rustup.

## Building the macOS app

From the repository root:

```sh
# Build the core for Apple silicon and Intel as macos/Frameworks/FerrolightCore.xcframework.
scripts/build-core-xcframework.sh

cd macos
swift build
swift test
swift run Ferrolight --self-check

# Render each screen state, light and dark, to PNG files.
swift run FerrolightSnapshots /tmp/ferrolight-screens

# Assemble macos/build/Ferrolight.app (arm64 and x86_64), signed ad hoc.
cd ..
scripts/bundle-macos-app.sh
open macos/build/Ferrolight.app
```

Run `scripts/build-core-xcframework.sh` again after any change to the Rust code.

## Running it

`open macos/build/Ferrolight.app` (or `swift run Ferrolight` from `macos/`). The app
has no Dock icon and no window at launch: it lists the installed apps, puts a
magnifying glass in the menu bar, starts indexing the home folder in the
background and waits for Option+Space. Press Option+Space, type part of the name
of an app, file or folder, move with the arrow keys and press Return to open it.
Esc, or clicking anywhere else, hides the panel. Quit from the menu-bar item.

Apps are found at once. The first time, files and folders are found as the
home folder is read, folder by folder; on a large home folder the whole reading
can take a few minutes, and the menu-bar item counts the files found so far.
The index is saved in `~/Library/Application Support/io.github.dilipbk.ferrolight/`,
so later launches find files at once and only catch up with what changed. Delete
that folder to start the index from scratch.

`swift run Ferrolight --self-check` builds everything without showing it, lists
this Mac's apps, checks that "saf" finds Safari first and "term" finds Terminal
first, indexes a small temporary folder tree (never the home folder) and checks
what is found in it, saves that index, and reports whether Option+Space could
be registered. Set `FERROLIGHT_TIMING=1` to print the milliseconds from each
hotkey press to the panel being ordered front.

## Check on a real Mac

GitHub Actions builds, tests, self-checks and screenshots the app, but cannot
press a global hotkey or watch a window come and go. A person checks that:

- Option+Space shows the panel, and pressing it again hides it.
- Typing filters the list as each character is typed; the field shows the Query.
- The up and down arrows move the selection, and the list scrolls to keep it in view.
- Return opens the selected app and hides the panel.
- Esc hides the panel, and so does clicking another window or app.
- Showing the panel again selects the previous Query, so typing replaces it.
- The panel appears over a full-screen app, and on the screen the pointer is on.
- Apps show their own icons and the names Finder shows, in the system language.
- Installing or removing an app changes the list within a few seconds.
- There is no Dock icon and no app switcher entry.
- The menu-bar item shows "Show Ferrolight", the hotkey line, the file index line and
  "Quit Ferrolight", and each works.
- With another app already holding Option+Space (quit Ferrolight, give the shortcut
  to another launcher, reopen Ferrolight), an alert says so once and the menu-bar
  line reads "⌥Space is used by another app"; the app keeps running.

Files and folders (start with no saved index: quit Ferrolight and delete
`~/Library/Application Support/io.github.dilipbk.ferrolight/` first). macOS keys
its folder permissions to the app's signature, and the bundle script signs ad
hoc, so a rebuilt app may be asked again; `tccutil reset All
io.github.dilipbk.ferrolight` clears earlier answers.

- The first launch shows macOS's prompts for Desktop, Documents and Downloads,
  each with Ferrolight's own sentence, and no prompt about accessing data from
  other apps. Note any other prompt (for example about iCloud Drive or other
  cloud storage).
- While the home folder is first read, the menu-bar item counts up as it goes
  ("Indexing… 120,431 files", updated each second while the menu is open), and
  files already read are found by name before the count stops; then it shows
  the total, such as "312,904 files indexed". After a later launch it shows the
  saved count at once ("Indexing… 312,904 files") while it catches up.
- The Kind label on each row says App, File or Folder; a file or folder shows the
  folder it is in under its name, with the home folder written as `~`.
- Files from Desktop, Documents, Downloads and iCloud Drive are found by name.
- Return opens a file in its default app and a folder in Finder.
- A file created, renamed or deleted in Finder shows up correctly within a few
  seconds; so do changes made while Ferrolight was not running, after it starts.
- iCloud files that are not downloaded are found, and are not downloaded by being
  indexed (their cloud icon stays in Finder).
- An external drive is not indexed.
- Quitting and reopening finds files at once, before the menu says the index has
  caught up.
- Note the memory Activity Monitor shows for Ferrolight once indexing is done,
  with the number of files indexed.
