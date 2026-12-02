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
magnifying glass in the menu bar and waits for Option+Space. Press Option+Space,
type part of an app's name, move with the arrow keys and press Return to open it.
Esc, or clicking anywhere else, hides the panel. Quit from the menu-bar item.

`swift run Ferrolight --self-check` builds everything without showing it, lists
this Mac's apps, checks that "saf" finds Safari first and "term" finds Terminal
first, and reports whether Option+Space could be registered. Set
`FERROLIGHT_TIMING=1` to print the milliseconds from each hotkey press to the
panel being ordered front.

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
- The menu-bar item shows "Show Ferrolight", the hotkey line and "Quit Ferrolight", and each works.
- With another app already holding Option+Space (quit Ferrolight, give the shortcut
  to another launcher, reopen Ferrolight), an alert says so once and the menu-bar
  line reads "⌥Space is used by another app"; the app keeps running.
