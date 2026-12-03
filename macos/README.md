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
of an app, file or folder, move with the arrow keys and press Return to open it,
or point at it and click. Esc, or clicking anywhere else, hides the panel. The
usual text shortcuts work in the search field: Command-A, C, X, V, Z and
Shift-Command-Z. Quit from the menu-bar item.

Apps are found at once. The first time, files and folders are found as the
home folder is read, folder by folder; on a large home folder the whole reading
can take a few minutes, and the menu-bar item counts the files found so far.
The index is saved in `~/Library/Application Support/io.github.dilipbk.ferrolight/`,
so later launches find files at once and only catch up with what changed. Delete
that folder to start the index from scratch.

Type a calculation, a conversion, a time in another place or a count of days
("120 + 15%", "5 km to miles", "100 usd to eur", "3pm PST in Kathmandu", "days
until 25 dec") and its answer appears in grey after what you typed, in the
search field itself ("120 + 15%  = 138"), with its note small at the right of
the field when there is room. An answer too long to fit there, or one whose note
warns that an exchange rate is old, is the first row instead. Answers show at
most two decimal places, without trailing zeros ("1/3" is 0.33, "100 f to c" is
37.78 °C); a number too small for that keeps its significant digits
("0.000123"), and money is always to the cent. What is copied is what is shown,
without the thousands separators. Return, or a click on the answer, copies it as
plain text and hides the panel, and keeps the calculation.

Type `=` alone, or choose "Show calculation history" in the menu-bar menu, to
see the calculations whose answers you copied, newest first (at most 100);
Return copies one again. With none kept yet, `=` shows a single row, "No
calculations yet", saying how to keep one; Return and a click on it do nothing.
"Clear calculation history" in the menu-bar menu forgets them.

Currencies are understood however people write them, before or after the
amount and after "to" or "in": the ISO code ("npr"), a symbol ("$", "€", "₹",
"रु"), a common abbreviation ("nrs", "rs", "Rs.100", "us$"), the name in the
singular or plural, with or without the country ("rupees", "nepali rupees",
"us dollars", "pounds sterling"), or the country or its people alone ("in
nepal", "in japanese"). The names come from the Unicode CLDR; see
`crates/ferrolight-answers/tools/currency_names.py`. A name several currencies
share ("rupees", "rs", "dollars", "$", "pesos", "¥") means the currency of the
region the Mac is set to in System Settings when that region uses one of them,
so a Mac set to Nepal reads "100 rs to usd" in Nepalese rupees and one set to
India in Indian rupees; otherwise it means a fixed default (US dollars, Indian
rupees, Mexican pesos, the yen, Swiss francs, and the rest listed in
`crates/ferrolight-answers/src/currency_names.rs`). The answer always shows the
ISO code, so the reading is visible. "Pounds" alone is a mass unless the other
side is money; "£" and "pounds sterling" are always sterling.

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
network) and checks "100 usd to eur", "100 usd to npr" and "100 usd to nrs"
(and that gold is not converted), reads "100 rs to usd" in Nepalese rupees
with the region set to Nepal, records a calculation, recalls it with "=", clears
it and checks that "=" then says "No calculations yet" (all in a temporary
folder, never the app's own), indexes a small temporary folder tree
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
- The menu-bar item shows "Show Ferrolight", "Show calculation history", the
  hotkey line, the file index line, "Download exchange rates", "Clear
  calculation history" and "Quit Ferrolight", and each works.
- With another app already holding Option+Space (quit Ferrolight, give the shortcut
  to another launcher, reopen Ferrolight), an alert says so once and the menu-bar
  line reads "⌥Space is used by another app"; the app keeps running.

Text shortcuts in the search field, with the panel open over another app that
has its own Edit menu (nothing should reach that app instead):

- Command-A selects the whole Query; typing then replaces it.
- Command-C copies the selected part of the Query (paste it into TextEdit), not
  the selected Result; Command-X cuts it.
- Command-V pastes plain text from the clipboard into the Query, and the list
  follows the pasted Query.
- Command-Z undoes the last typing, cut or paste, and Shift-Command-Z redoes it;
  the list follows each time.

The mouse:

- Moving the pointer over a row selects it. With the pointer resting over the
  list, typing does not move the selection to the row under the pointer, and
  neither does scrolling the list.
- A single click on a row opens its app, file or folder, or copies an Instant
  Answer row or a recalled calculation, exactly as Return does, and hides the
  panel. Pressing on a row and releasing outside it opens nothing.
- The scroll wheel and two fingers on the trackpad scroll a list longer than
  eight rows; no scroller appears.
- Clicking in the Query places the caret there; typing still goes to the field
  after clicking anywhere in the panel.
- The pointer over the rows works as soon as the panel appears, without first
  clicking it, while the app you were in stays active.

Instant Answers:

- Typing a calculation ("120 + 15%") shows its answer in the search field,
  after the Query: the field reads "120 + 15%  = 138", with "= 138" in grey,
  not part of the Query (the caret stays after "15%", and Backspace deletes
  the "%"). No row shows the answer; any app, file or folder is listed below.
  The answer moves along as each character is typed and never covers the caret
  or reaches the field's right edge.
- While the answer is selected, as it is when it appears, "= 138" is in the
  accent colour and no row is highlighted. Down selects the first row (the
  answer turns grey), and Up from there selects the answer again.
- Return on the answer, or a click on "= 138", puts it on the clipboard as plain
  text (paste it into TextEdit to check) and hides the panel; nothing is pasted
  by itself. Clicking between the Query and "=" places the caret instead.
  Return on any other row still opens it.
- An answer too long to fit after the Query ("5 kilometres per hour to metres
  per second") is the first row instead, large and bold, with the Kind label
  "Answer", as before.
- "3pm PST in Kathmandu" shows the time there after the Query; its note, the
  time zone, is left out when it does not fit at the right of the field.
- A currency conversion ("100 usd to eur", "100 usd to npr") shows its answer
  after the Query and, small at the right of the field, the date of the
  exchange rates and "· Frankfurter". When one of the two rates is more than a
  week older than the other, the answer is the first row instead, with its note
  ("Rate for NPR from …, older than the others") under it. On the first launch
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
- Answers show at most two decimal places: "1/3" reads "= 0.33", "100 f to c"
  "= 37.78 °C", "5 m to ft" "= 16.4 ft"; "0.000123 * 1" keeps "= 0.000123".
  Pasting a copied answer gives exactly what was shown, without thousands
  separators.
- Currencies by name: "100 usd to nrs", "100 usd in nepalese rupees", "100 usd
  to nepal", "€50 in nrs" and "Rs.100 to usd" are answered, each naming its
  currency by its ISO code. With the Mac's region (System Settings, General,
  Language & Region) set to Nepal, "100 rs to usd" is converted from NPR; set
  to India, from INR, and after changing the region the next Query follows it
  without relaunching. "5 pounds to kg" is still a mass, and "100 apples to
  oranges" has no answer.
- After copying a few answers, typing `=` lists them newest first, each as
  "Query =" in grey and its answer in bold, at the size of any other row, never
  in the search field; Return on one, or a click, copies its answer again and
  moves it to the top. A click on an answer in the search field keeps its
  calculation just as Return does. "Show calculation history" in the menu-bar
  menu opens the panel with `=` in the search field and the list below it.
  "Clear calculation history" in the menu empties the list, also after a
  relaunch; `=` then shows one row, "No calculations yet", with "Press Return
  on an answer to keep it here" under it, which is never highlighted, and
  Return or a click on it does nothing.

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
