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

Type a calculation, a conversion, a time in another place or a count of days
("120 + 15%", "5 km to miles", "100 usd to eur", "3pm PST in Kathmandu", "days
until 25 dec") and its answer is the first row; Return copies it as plain text
and hides the panel. Type `=` alone to see the calculations whose answers you
copied, newest first (at most 100); Return copies one again. "Clear calculation
history" in the menu-bar menu forgets them.

Currency conversion uses every currency's rate against the euro from central
banks and other official sources, blended by Frankfurter (frankfurter.dev),
which the app downloads from `api.frankfurter.dev` at launch when the ones it
has are more than a day old, checking again about once an hour. Each currency
keeps its own date; the note under an answer names the older of the two rates
it used and credits Frankfurter ("Exchange rates from 3 Dec 2026 · Frankfurter"),
and names a rate more than a week older than the newest ("Rate for NPR from 25
Nov 2026, older than the others · Frankfurter"). Crypto assets and precious
metals are not converted. This is the only network request Ferrolight makes; it
sends nothing about you (no cookies, no identifiers, a generic User-Agent), and
Frankfurter says it logs no personal data or IP addresses. Turn off "Download
exchange rates" in the menu to stop it; currencies are then converted only with
rates already saved. The rates and the calculations are kept in the same folder
as the index.

`swift run Ferrolight --self-check` builds everything without showing it, lists
this Mac's apps, checks that "saf" finds Safari first and "term" finds Terminal
first, checks that "120 + 15%" has the answer 138 first, hands a saved response
of exchange rates to the core through the same calls the app downloads with (no
network) and checks "100 usd to eur" and "100 usd to npr" (and that gold is not
converted), records a calculation, recalls it with "=" and clears it (all in a
temporary folder, never the app's own), indexes a small temporary folder tree
(never the home folder) and checks what is found in it, saves that index, and
reports whether Option+Space could be registered. Set `FERROLIGHT_TIMING=1` to
print the milliseconds from each hotkey press to the panel being ordered front.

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
- The menu-bar item shows "Show Ferrolight", the hotkey line, the file index line,
  "Download exchange rates", "Clear calculation history" and "Quit Ferrolight",
  and each works.
- With another app already holding Option+Space (quit Ferrolight, give the shortcut
  to another launcher, reopen Ferrolight), an alert says so once and the menu-bar
  line reads "⌥Space is used by another app"; the app keeps running.

Instant Answers:

- Typing a calculation ("120 + 15%") shows its answer (138) as the first row,
  large and bold, with the Kind label "Answer", above any app, file or folder;
  it updates as each character is typed.
- Return on the answer puts it on the clipboard as plain text (paste it into
  TextEdit to check) and hides the panel; nothing is pasted by itself. Return on
  any other row still opens it.
- "3pm PST in Kathmandu" shows the time there with the time zone under it.
- A currency conversion ("100 usd to eur", "100 usd to npr") shows the date of
  the exchange rates and "· Frankfurter" under the answer. On the first launch
  with a network, it is answered within a few seconds;
  `~/Library/Application Support/io.github.dilipbk.ferrolight/` then holds
  `exchange-rates.txt`. "1 btc to usd" and "1 xau to usd" have no answer.
- The menu-bar menu shows "Download exchange rates" with a checkmark. With a
  network monitor such as Little Snitch, if you have one: Ferrolight connects to
  `api.frankfurter.dev` at launch only when the saved rates are more than a day
  old (delete `exchange-rates.txt` and relaunch to see it), and to nothing else.
  Unchecking the item (it stays unchecked after a relaunch) stops every request;
  currency Queries are still answered from rates already saved, and not at all
  once `exchange-rates.txt` is deleted. Checking it again downloads at once if
  the rates are due.
- After copying a few answers, typing `=` lists them newest first, each as
  "Query =" in grey and its answer in bold, at the size of any other row;
  Return on one copies its answer again and moves it to the top. "Clear
  calculation history" in the menu empties the list, also after a relaunch.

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
