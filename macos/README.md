# Ferrolight for macOS

The macOS interface: an AppKit floating panel with SwiftUI contents over the Rust
core (ADR 0003). It needs macOS 26 or later, Xcode and rustup.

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

# The real Panel on screen over its glass: over a striped backdrop, and over
# black, mid-grey and white, measuring what the glass lets through into
# /tmp/ferrolight-glass/glass-measurement.txt (rule C4, #217). Needs Screen
# Recording for the terminal, and Reduce Transparency off.
swift run FerrolightSnapshots --glass /tmp/ferrolight-glass

# Assemble macos/build/Ferrolight.app (arm64 and x86_64), signed ad hoc.
# Its version is 0.0.0 unless FERROLIGHT_VERSION is set (FERROLIGHT_VERSION=0.1.0).
cd ..
scripts/bundle-macos-app.sh
open macos/build/Ferrolight.app
```

Run `scripts/build-core-xcframework.sh` again after any change to the Rust code.

Releases are built and published by GitHub Actions from a tag: see
[`docs/RELEASING.md`](../docs/RELEASING.md).

## Running it

`open macos/build/Ferrolight.app` (or `swift run Ferrolight` from `macos/`). The
first time, a "Set Up Ferrolight" window welcomes you and asks one question to a page (see
[First-run setup](#first-run-setup)). After that the app has no Dock icon and no
window at launch: it lists the installed apps, puts its F in the
menu bar, starts indexing the home folder, `/Users/Shared` and any built-in drive
beside the one macOS starts from in the background, and waits for
Option+Space, or the keys chosen in setup. Press Option+Space, type part of the name
of an app, file or folder, move with the arrow keys and press Return to open it,
or point at it and click. Esc, or clicking anywhere else, hides the panel. The
usual text shortcuts work in the search field: Command-A, C, X, V, Z and
Shift-Command-Z. Quit from the menu-bar item.

Only one Ferrolight runs at a time: the copy just opened asks one opened before it to
quit, waits up to 10 seconds for it to end, and takes over. This goes for local builds
too, so opening one quits the installed app. Runs with `--self-check` or `--measure`
neither quit another copy nor are stopped by one. A release opened from outside
`/Applications` and `~/Applications` offers to move itself there, once per version
("Not Now" is kept in the data folder as `move-declined`). Local builds, whose version is
0.0.0, never offer.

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

Commands do something on the Mac: Lock Screen, Sleep, Restart, Shut Down,
Empty Trash and Toggle Dark Mode. Type part of the name ("lock", "dark") and
press Return; the panel hides first, so the Command acts on the app you were
in. Restart, Shut Down and Empty Trash ask first, in their own row ("Restart
now?"): Return again does it, and Esc, typing or moving to another row stops
asking. Commands are ranked and learned about like apps. The first Empty Trash
and the first Toggle Dark Mode ask once whether Ferrolight may control Finder or
System Events.

When what you type finds no app, file, folder, settings page or Command and has
no answer, the last row offers to search the web for it with Google ("Search
the web for rust tauri"). Return opens that search in your default browser.
Nothing leaves the Mac until you choose that row, and a Scope (`/file`, `/app`
and the others) never offers it.

Quicklinks are saved addresses with a short Keyword. `g rust tauri` lists
"Google  rust tauri" first, and Return searches Google for it in your default
browser. `ddg`, `yt`, `w`, `gh` and `maps` do the same for DuckDuckGo, YouTube,
Wikipedia, GitHub and Google Maps. Found by its name, before any words are typed
("goo"), Return puts `g ` in the field and keeps the panel open. `/quicklink`
lists them all. They are the `[[web.quicklinks]]` entries in `settings.toml`, each
with a `name`, a `keyword` and an `address`, where `{query}` stands for the words.
Nothing leaves the Mac until you choose the row, and the words are not remembered.

Any app, file, folder, settings page or Command can have a Keyword of its own too,
and a hotkey (ADR 0020). Command-K on it, then Set Keyword or Hotkey…, opens
Settings with it ready to change; for a Quicklink, on the Quicklink's own form.
Typing all of a Keyword puts its Item first, and its row says it: "ps ·
Applications". A hotkey works in every app and does what Return does. It hides the
app that is already in front, shows the panel with `g ` in the field for a
Quicklink that waits for words, and shows the question of a Command that asks
first, which only Return then runs. When the Item is gone, the panel says so.
General in Settings lists them all, with "Not found" for one that is gone and
"⌥⇧P is used by another app" for keys that did not register. Those are tried again
when Ferrolight next starts. macOS tells only of an app that has the keys for
itself alone: it says nothing of keys another app shares, as most do, nor of its
own shortcuts, such as Command-Space. Keys that type a character on the keyboard in use,
as Option and a letter do, can be chosen, and Settings names the character they
stop typing. They are the `[[items]]` entries in `settings.toml`.

Snippets are texts you paste again and again, such as an address or a reply
(ADR 0021). Make one in Settings, on the Clipboard tab, or from a copied text with
Command-K, Save as Snippet…. Found by its name or its Keyword, Return pastes it into
the app you were in, as it does a clipboard entry, and its hotkey pastes it from any
app without the panel. `/snippet` lists them all and looks through their texts too.
In the text, `{date}` and `{time}` become today and now as your Mac writes them,
`{isodate}` today as 2027-01-01, and `{clipboard}` the text you copied last; anything
else in braces stays as it is, `\{date}` pastes `{date}` and `\\{date}` a `\` and the
date. With no text on the
clipboard for `{clipboard}`, nothing is pasted and the panel says so. A Snippet
pasted stays on the clipboard but out of the clipboard history, and is marked for
other clipboard managers to skip. They are the `[[snippets]]` entries in
`settings.toml`, which is not encrypted: don't keep passwords there. Ferrolight never
expands what you type, as that would take watching every key you press.

Open windows are found by their titles, at most three in an ordinary search
(ADR 0022). `/window` lists them all, the one you used before the current first and
the current last, and looks through the apps' names too. A row shows the title
without the app's name, and under it the app, with "Minimized" or "On another
desktop" when it is not in sight. Return brings the window to the front, from the
Dock or another desktop. Command-K lists Switch to Window, Close Window (Command-W)
and Minimize Window. Closing asks the app, so it can offer to save: the panel stays
and the row goes once the window has, and one still open after a second comes to the
front. Nothing forces an app to quit. macOS gives the titles of other apps' windows
only with Accessibility, asked for by a row the first time `/window` opens, and lists
only the desktop in sight, so a window on another desktop is listed once Ferrolight
has seen it. Titles stay in memory until the next reading; they are never saved or
logged, and choosing a window teaches Ferrolight nothing.

Command-1 to Command-9 open the first nine rows, as a click does. Hold Command
alone to see each row's number at its right.

Command-K lists, in place of the rows, what can be done with the selected one,
each with the keys that do it at once: for an app, file or folder, Open (Return),
Reveal in Finder (Command-Return), Copy Path (Option-Command-C), Copy Name
(Shift-Command-C) and Show Preview or Hide Preview (Command-Y); for a file or folder also Open With…, which lists the apps
macOS offers for it, the default first, to open it with one. A clipboard entry
lists Paste, Paste with Formatting for formatted text, Pin or Unpin
(Command-P) and Delete (Command-Delete), and a copied text also Save as Snippet…; a
Snippet lists Paste, Copy, Edit in Settings and Show Preview or Hide Preview; an open
window lists Switch to Window, Close Window (Command-W) and Minimize Window; an app, a file, a folder, a settings
page, a Command, a Quicklink and a Snippet list Set Keyword or Hotkey…; anything else
lists what Return does.
The arrows, Return and a click work in the list; Esc goes back from the apps to
the list, and from the list to the rows, as Command-K again or typing does.
Revealing, copying and opening with another app count as choosing the thing,
as opening it does.

Command-Y shows the Preview beside the rows, or hides it, and it stays that way
after a restart (`general.show_preview` in settings.toml). It follows the
selected row: the first 16 KB of a text, code, Markdown or CSV file, with the
comments, strings, numbers and keywords of code in colours (ADR 0018); for any
other file, the still picture Quick Look makes of it, or its icon when there is
none within two seconds; the icon of an app or a folder; the whole text of a
Snippet, with the date and the time filled in; and for anything else its symbol. Under it are the name and, for an app, file or folder, its type,
size and when it last changed, and for an image its size in pixels. A file not downloaded from a cloud folder shows
its icon, and is never downloaded for the Preview. While it is on, the panel is
1,020 points wide instead of 680 (less on a narrow screen), and as tall as eight
rows whenever there are rows. Nothing in it plays or takes a click, and only a
text scrolls, with the trackpad, the wheel, or Option-Down and Option-Up.
What it reads is kept only in memory, and forgotten when the panel hides; macOS
may keep its own pictures, as it does for Finder.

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
metals are not converted. This is the only network request Ferrolight makes
itself (choosing to search the web hands the search to your browser); it
sends nothing about you (no cookies, no identifiers, a generic User-Agent), and
Frankfurter says it logs no personal data or IP addresses. Turn off "Download
exchange rates" in the menu to stop it; currencies are then converted only with
rates already saved. The rates and the calculations are kept in the same folder
as the index.

### What Ferrolight learns

Ferrolight learns from what you open, and from nothing else. Opening an app,
file or folder from the list is a Pick for what you had typed: the next time you
type the same thing, it comes first, above anything that matches better. A
longer Query that starts with one you picked for leads with that thing among the
names that match as well, and things you open often or recently lead the names
that match as well; neither ever lifts a worse match above a better one. Once
most of what you pick are files and folders, they come before apps within each
kind of match, and apps are no longer lifted above files that match better.
With nothing typed, the panel lists what you open most.

The selected row sits on a drop: a capsule faintly tinted with Ferrolight's
accent, Ember in light appearance and Molten in dark, which slides to the next
row as the selection moves (it jumps under Reduce Motion; under Increase
Contrast it is the system's selection colour). Rows show no Kind tag; the icon
says what each is, and VoiceOver reads it. Only the selected row shows its Key
Hint at its right: what Return does and, when there is more, Command-K ("↵ Open
· ⌘K Actions", "↵ Copy" on an answer).

When the selected row is there because of what Ferrolight learned (first
because you chose it for this Query, or listed with nothing typed), its Key
Hint ends with "⇧⌘⌫ Forget"; no other row's does. Shift-Command-Delete then forgets
that Pick, and the row goes back to where it matches; with nothing typed, it
forgets everything learned about that thing, so it leaves the list. "Forget
what Ferrolight learned…" in the menu-bar menu forgets everything, after
asking. What is learned is kept only on this Mac, in `learned.txt` in the same
folder as the index: at most 1,000 things and 1,000 Picks, fading out after
about 100 days unused.

### Scopes, Completion and Suggestions

Type the first three letters or more of a Scope's name to be offered it as the
first row, above every other Result: `clip` offers "Clipboard history", with
"⇥ Search in it" at its right and the rest of the name in grey after the text.
Tab enters it. Return still opens the best Result found, which stays selected;
the Scope is selected, and Return enters it, only when nothing fits better.

A Scope can be typed with a slash too: `/app`, `/file`,
`/folder`, `/doc`, `/image`, `/video`, `/audio`, `/settings`, `/quicklink`,
`/snippet`, `/window` or `/clipboard`,
or one of their aliases (`/apps`, `/files`, `/folders`, `/dir`, `/docs`,
`/documents`, `/images`, `/photos`, `/pictures`, `/videos`, `/movies`, `/music`,
`/prefs`, `/ql`, `/windows`, `/clip`, `/cb`), or a beginning of one (`/se`). A beginning several
share (`/f`) offers each of them, and a space enters the first. Letters in
order in a name (`/stgs`) offer the Scope too, but as they are only a guess, a
space does not enter it.

Once a Scope is entered, its icon takes the magnifying glass's place and the
field holds only the words after it, which filter what the Scope lists; with
nothing after it, the field says "Search files" and the Scope lists everything
in it, and with words, "Files" stands at the right of the field. Backspace at
the start of the field leaves the Scope and puts back what was typed to enter
it, before the words. Esc goes back to what was typed to enter it, and pressed
again closes the panel.
Anything else after a slash, such as `/usr/local`, is searched as typed.

`/settings` lists the pages of System Settings and the panes other apps add to
it, by the names System Settings shows, in the Mac's language. They are read at
launch from `/System/Library/ExtensionKit/Extensions`, `/Library/PreferencePanes`
and `~/Library/PreferencePanes`, are found without the Scope too, and are
learned about like apps. Return opens the page.

When the first row was chosen before and its name starts with what was typed,
the rest of its name is drawn in grey after the Query ("ter" then "minal"): the
Completion. It is drawn only after the caret: with the caret after the last
letter, nothing selected and no input method composing. Tab, or Shift-Tab, types
it, and only while it is drawn. With Increase Contrast it is underlined, as its
grey is then close to the typed text. There is none once a space ends what was typed,
and none when an Instant Answer is first.

Each Query something is chosen for (an app, file, folder or settings page
opened, or an answer copied) is kept in the Query History, `queries.txt` in the
same folder as the index, at most 500. Up to two past Queries that start with
what was typed are offered right after the first row; Return on one puts it in
the field, and Shift-Command-Delete forgets it. "Pause query history" in the
menu-bar menu keeps nothing new while it is checked, and "Clear query history"
forgets them all.

Shown again within a minute, the panel still holds the last Query, selected so
that typing replaces it; a Scope is then written out in the field instead of
shown as its icon, so typing replaces it too. Shown later, the panel starts empty.

### Settings

Choose "Settings…" (⌘,) in the menu-bar menu for the settings window. Its tabs
are General, Files, Clipboard, and Web & Privacy, also shown with ⌘1 to ⌘4. It is a
view of the settings file: every change goes through the core, is saved in the
file and applies at once, and when the core cannot use a value (a hotkey with
no modifier key, say) the window says why beside the setting. To change the
hotkey, click it and press the new keys; Esc cancels. The Clipboard tab's
"Clipboard hotkey" is chosen the same way: keys that show the clipboard history
at once from any app, and hide it when pressed again. There is none until you
choose it, "Remove" takes it away, and it cannot be the hotkey's own keys. In
the file it is `hotkey` under `[clipboard]`, `""` for none. The General tab's
"Open windows hotkey" does the same for the list of open windows, as `hotkey` under
`[windows]`, and "Show open windows in search" keeps them to `/window`. Folders are added with
"Add Folder…" and removed with the minus button; a folder in the home folder
is written from `~`, so the file works on another Mac. Lines in the file that
could not be used are listed at the top of every tab with their line numbers, and a file
that is not TOML at all can be opened or reset to the defaults from there
(the old file is kept as `settings.toml.old`).

Every setting lives in one plain-text file,
`~/Library/Application Support/io.github.dilipbk.ferrolight/settings.toml`
(ADR 0005), written with every setting's default and a comment for each the
first time Ferrolight starts. Edit it in any text editor: Ferrolight notices
the file was saved and applies the change at once, without a restart. The
hotkey (such as `"Command+Shift+K"`, or a function key alone such as `"F5"`)
is registered again, the theme (`"system"`, `"light"` or `"dark"`) changes the
panel at once, and `start_at_login` adds or removes Ferrolight's login item
(macOS may ask you to allow it in System Settings, Login Items). The folders
indexed and left out, whether built-in drives are searched, how long clipboard entries are kept, the web search
engine and the exchange-rate download are applied by the core. A value that
cannot be used gives that setting its default and leaves the rest working.

The menu-bar toggles ("Download exchange rates", "Clipboard history", "Keep
for") change the same file, keeping its comments and layout. Versions before
the settings file kept these three choices elsewhere; the first launch moves
them into the file.

In this window, setup and the update window, Tab reaches every control, whatever
"Keyboard navigation" says in System Settings. Space presses a button or switch, the
arrow keys change a choice or a menu, Return presses the blue button, and ⌘W closes the window. The ring
around the focused control is Heat, or the system accent with Increase Contrast.

### First-run setup

The first launch shows one window: a welcome page, then one question to a page, with
Back and Continue: the hotkey (Option+Space chosen; ⌘Space, or keys you press, instead,
and the page says so if another app already holds them), how to turn off
Spotlight's ⌘Space if ⌘Space was chosen (macOS lets no app do it, so the page
opens Keyboard settings and ticks itself once Spotlight's shortcut is off),
your files (Ferrolight reads file names on this Mac and sends them nowhere;
"Allow Access" starts indexing, so macOS asks for Desktop, Documents and
Downloads then, and each gets a tick, or "Open Privacy Settings" if refused),
whether to keep a clipboard history, for how long, and the keys that show it at
once if you want them, whether to start at login, and finally "Press ⌥Space to try it" with the keys chosen. Each answer
is saved in settings.toml through the core as soon as it is given. Until the
files page, nothing is indexed.

The core records that setup was finished in a file of its own,
`setup-finished`, in the data folder, not in settings.toml: folder access is
granted per Mac, so a settings.toml copied to another Mac still leads to setup
there. Quitting or closing the window midway leaves setup due, with what was
answered already chosen; "Continue setup…" in the menu-bar menu opens it again.
An install from before setup existed goes through it once, with its settings
preselected. Delete `setup-finished` to go through setup again.

### Clipboard history

First-run setup asks whether to keep a history of what you copy, and for how
long. Nothing is kept unless you choose "Keep clipboard history", and the
menu-bar item "Clipboard history" turns it on or off later.
Turning it off stops recording and keeps what is there for when it is turned
on again.

While it is on, Ferrolight looks at the clipboard's change count twice a second
(macOS sends no notice when something is copied; the count reads no content).
On each change it keeps one entry: copied files, else an image (PNG, TIFF,
JPEG or HEIC), else rich text with its plain form, else plain text, with the
app that was in front and the time. Copying the same thing again moves its
entry to the top. Copies that password managers and other apps mark as
concealed or transient (the nspasteboard.org marks, 1Password's and Peter
Maurer's) are never read, let alone kept. What Ferrolight writes itself to
paste an entry is not recorded again.

The history is one database file, `clipboard-history.sqlite`, in the same
folder as the index. Everything copied and the name of the app it came from
are encrypted (XChaCha20-Poly1305) before they are written, with a key of 32
random bytes kept in the login keychain as a generic password (service
`io.github.dilipbk.ferrolight`, account `clipboard-history-key`, shown in
Keychain Access as "Ferrolight clipboard history"). This protects the history
in backups and from other accounts on the Mac, not from software running as
you. If the history cannot be read with the key in the keychain (the item was
deleted, or the file is damaged), it is erased and started over with a new
key, and the log says so; if the keychain cannot be read at all, nothing is
erased and the menu says the history is unavailable. The app is signed ad hoc,
so a rebuilt app may make macOS ask once whether Ferrolight may use the item.

Type `clip` and Tab to list the history, or `/clipboard` and a space: pinned entries first, then the others,
newest first, at most 50. Words after a space filter it (`/clipboard invoice`);
the source app's name is searched too. You need not remember the exact name of
a Scope: `/clip` and `/cb` are aliases, any beginning of a name or alias works
(`/c`, `/cl`), and letters that appear in order in the name (`/clpbrd`) offer
it. Anything else after a slash, such as `/usr/local`, is searched as
typed. "Show clipboard history" in the menu-bar menu opens the panel with
`/clipboard ` typed. Each row shows what was copied on one line (an image as
"Image 1200 × 800"; files by their names), the app and how long ago ("Mail · 5 min ago", "Pinned · " first
when pinned) and the label "Clipboard". While the history is off or empty,
`/clipboard` shows one row saying so, which cannot be chosen.

Each entry's icon says what was copied. An image, or one image file alone, shows
its thumbnail, an app its own icon and a colour such as `#F5A524` a swatch of
itself. Anything else has a grey symbol for what the core says it is: text, a
link, an email address, code, a video, audio, a document, a folder, an archive
or another file. A picture is never asked for of a file that is not downloaded.

Return on an entry hides the panel, puts the entry on the clipboard as plain
text (an image as its image, files as files) and pastes it into the app you
were in by pressing Command-V for you; Option-Return keeps rich text's
formatting. Clicking a row acts as Return. Pressing keys for you needs the
Accessibility permission: the first time, macOS shows where to allow
Ferrolight; until it is allowed, Return only puts the entry on the clipboard.
A line where the panel was then says "Copied. Press ⌘V to paste" and where to
allow it, and the menu-bar menu says "Copied. Allow Ferrolight in Accessibility
to paste directly" (choosing that line opens the setting). Command-P pins or
unpins the selected entry and Command-Delete deletes it, without asking; for
five seconds the field's right then says "Deleted. ⌘Z to undo", and Command-Z
puts it back where it was.

The menu-bar menu also has "Pause clipboard history" (nothing is recorded
while it is checked, also after a relaunch), "Keep for" (1, 7, 30 or 90 days;
30 by default; unpinned entries older than that are forgotten) and "Clear
clipboard history", which keeps pinned entries. If reading the clipboard is turned off for Ferrolight in Privacy & Security, it
stops looking and the menu says so instead of asking again and again.

### Check for updates

"Check for Updates…" in the menu-bar menu asks GitHub whether a newer version
has been released (ADR 0006). It is the only time Ferrolight asks: never at
launch or on a timer. The request is a plain GET to GitHub's API for the latest
release of Ferrolight's repository, with no account, no token, no cookies and
generic headers; the core decides what the answer means. A small window says
"Checking for updates…", then one of:

- "Ferrolight is up to date", with the version you have;
- "Ferrolight 0.2.0 is available", with "Open Release Page", which opens the
  release on GitHub in the browser (nothing is downloaded or installed);
- "No release yet", while the repository has published none;
- "Couldn't check for updates", with the reason (offline, GitHub's limit of
  about sixty checks an hour per network, an error from GitHub, or an answer
  that could not be read) and "Try Again".

The version you have is the bundle's `CFBundleShortVersionString`. A release
takes it from its tag (see `docs/RELEASING.md`); a local build of
`scripts/bundle-macos-app.sh` is 0.0.0 unless `FERROLIGHT_VERSION` is set. A
build run with `swift run` has no bundle, so it reports the core's version
instead, the workspace version in `Cargo.toml`, which is also 0.0.0.

`swift run Ferrolight --self-check` builds everything without showing it, lists
this Mac's apps, checks that "saf" finds Safari first and "term" finds Terminal
first, checks that "120 + 15%" has the answer 138 first, hands a saved response
of exchange rates to the core through the same calls the app downloads with (no
network) and checks "100 usd to eur", "100 usd to npr" and "100 usd to nrs"
(and that gold is not converted), reads "100 rs to usd" in Nepalese rupees
with the region set to Nepal, records a calculation, recalls it with "=", clears
it and checks that "=" then says "No calculations yet" (all in a temporary
folder, never the app's own), opens a clipboard history in a temporary folder
with a key held in memory and has the clipboard watcher read a clipboard held
in memory (never this Mac's clipboard or keychain): plain text, rich text, an
image and a file are kept and a concealed and a transient copy refused,
`/clipboard` lists the four newest first, `/c invoice` filters them, pinning
lists an entry first, deleting removes one, none of the copied words can be
read in the files on disk, and opening with another key erases the history and
starts over; it reads a settings file edited as a person would in a temporary
folder (the hotkey Command-Shift-K, the dark theme, Kagi) and changes the theme
through the core, keeping the rest of the file, then has the settings window's
model record a hotkey the core refuses (K alone) and one it takes (⌃⌥K); it
lists this Mac's settings pages, prints their names, and checks
that `/settings keyboard` enters "Settings pages" with the Keyboard page first
and that Backspace leaves "keyboard", and that `clip` offers the clipboard
history, Tab enters it and Esc goes back to `clip`; then it indexes a small
temporary folder tree (never the home folder) and checks what is found in it,
and saves that index; with what is learned kept in a temporary folder, it opens
Terminal for "term" and checks that "ter" is completed "minal", that Tab types
"terminal", and that "te" suggests "term" until the query history is cleared;
it hands saved answers from GitHub to the core through the same checker
the app uses (no network) and checks a newer release, the same release, a
pre-release, no release yet, nothing answering and this build's own version;
last, it reports whether Option+Space could be registered. Set `FERROLIGHT_TIMING=1` to
print the milliseconds from each hotkey press to the panel being ordered front.

## Measuring speed, memory and idle

`scripts/measure-macos.sh` measures the published targets on this Mac with one
command: the search core's speed, hotkey to window visible, keystroke to Results,
memory with a 500,000-file index, and processor use while hidden. It indexes a
temporary folder tree, never the home folder, needs no permission, and writes a
Markdown table to paste into [docs/PERFORMANCE.md](../docs/PERFORMANCE.md), which
explains each number. `scripts/measure-macos.sh --quick` checks that it works in
a couple of minutes.

## Check on a real Mac

GitHub Actions builds, tests, self-checks and screenshots the app, but cannot
press a global hotkey or watch a window come and go. A person checks that:

- Option+Space shows the panel, and pressing it again hides it.
- With an older version running from Applications, opening a newer one from Downloads
  quits the older one and offers to move. Move to Applications leaves one copy there, the
  older one and the download in the Trash, and Ferrolight running from Applications.
- After "Not Now", opening the same version again does not ask.
- Typing filters the list as each character is typed; the field shows the Query.
- The up and down arrows move the selection, and the list scrolls to keep it in view.
- The drop slides to the next row with a slight spring and stretch, and no row
  moves while typing. With Reduce Motion on (System Settings, Accessibility,
  Display), it jumps instead.
- Return opens the selected app and hides the panel.
- Esc hides the panel, and so does clicking another window or app.
- Showing the panel again within a minute selects the previous Query, so typing
  replaces it; after more than a minute the panel starts empty.
- The panel appears over a full-screen app, and on the screen the pointer is on.
- Apps show their own icons and the names Finder shows, in the system language.
- Installing or removing an app changes the list within a few seconds.
- There is no Dock icon and no app switcher entry.
- The menu-bar item shows "Show Ferrolight", "Show calculation history",
  "Show clipboard history", the hotkey line, the clipboard hotkey's and the open
  windows hotkey's lines if they are chosen, the file index line, "Download
  exchange rates", "Clear calculation history", "Pause query history", "Clear
  query history", "Forget what Ferrolight learned…", "Clipboard history",
  "Pause clipboard history", "Keep for", "Clear clipboard history" and "Quit
  Ferrolight", and each works.
- Learning: type "no", choose something other than the first row with the
  arrows and Return; show the panel again, type "no": it is first, and its Key
  Hint ends with "⇧⌘⌫ Forget" while selected (other rows show none). Shift-Command-Delete puts it
  back where it matches. With nothing typed, the things just opened are listed;
  Shift-Command-Delete on one takes it off the list. After quitting and
  reopening, all of this is still there; "Forget what Ferrolight learned…"
  asks, then the order is as on the first day.
- Commands: Lock Screen locks at once, Sleep sleeps, Toggle Dark Mode switches
  the appearance; Restart, Shut Down and Empty Trash each ask "… now?" in their
  row, Esc stops asking, and Return again does it. The first Empty Trash and
  Toggle Dark Mode ask once to control Finder and System Events.
- A Query that finds nothing ("rust tauri") ends with "Search the web for rust
  tauri", "Google" under it; Return opens Google's results for it in the
  default browser. `/file rust tauri` offers no such row.
- Holding Command shows ⌘1 to ⌘9 at the right of the first nine rows, and
  letting go hides them; Command-3 opens the third row.
- Command-Y widens the panel about its middle and shows the Preview; typing goes
  on in the field, and a click on the Preview changes nothing. Holding the down
  arrow through many files never stutters, and the Preview ends on the file
  selected. The glass looks the same behind it. Quit and reopen Ferrolight: it
  is still on.
- With the Preview on, select an iCloud Drive file that Finder shows with a
  cloud: the Preview shows its icon, and Finder still shows the cloud after it.
- With the Preview on, a long text file scrolls the same way and ends in "…" when
  it is longer than 16 KB; a photo taken upright says its height last.
- With the Preview on in the clipboard history, a long copied text fades out at
  the bottom beside "⌥↓ Scroll"; Option-Down, Option-Up and the trackpad scroll
  it, the arrows alone move the selection, and at its end the hint goes. A color
  shows its swatch over HEX, RGB, HSL and OKLCH, and Command-K copies each. A
  screenshot is sharp. Holding the down arrow never stutters, and a copied file
  since moved says "File no longer there".
- With VoiceOver on, the Preview is one element, read as "Preview of", the name,
  and the details; the arrow keys still read the rows.
- Command-K on a file lists Open, Reveal in Finder, Copy Path, Copy Name, Open
  With… and Show Preview, each with its keys; Open With… lists the apps Finder's Open With
  menu lists, the default first and tagged, and Return opens the file with the
  one selected. Esc goes back, then back to the rows. Command-Return reveals the
  selected file in Finder; Option-Command-C and Shift-Command-C copy its full
  path and its name (paste them into TextEdit).
- With another app already holding Option+Space (quit Ferrolight, give the shortcut
  to another launcher, reopen Ferrolight), an alert says so once and the menu-bar
  line reads "⌥Space is used by another app"; the app keeps running. During
  first-run setup the hotkey page says so instead, with no alert.
- Settings file: with Ferrolight running, set `hotkey = "Command+Shift+K"` in
  settings.toml and save; ⇧⌘K now shows the panel, Option+Space no longer
  does, and the menu-bar line reads "Hotkey: ⇧⌘K". Set `theme = "dark"` while
  macOS is light: the panel is dark at once; `"system"` follows macOS again.
  Set `start_at_login = true`: Ferrolight appears in System Settings, General,
  Login Items, and starts after logging out and in; `false` removes it. Turning
  "Download exchange rates" off in the menu writes
  `download_exchange_rates = false` in the file, keeping its comments.
- Settings window: "Settings…" in the menu (or ⌘, while the menu is open)
  opens it in front; ⌘W closes it, and ⌘1 to ⌘4 show its tabs. With nothing but Tab,
  Space and the arrow keys, every setting can be changed. Click the hotkey, press ⇧⌘K: the button
  shows ⇧⌘K, the menu line follows, and ⇧⌘K opens the panel (Option+Space
  no longer does). Click it and press K alone: the reason appears in red and
  it keeps listening; Esc stops. While it listens, the current hotkey does
  not open the panel. Each other control changes settings.toml at once (open
  it to see), and editing the file while the window is open updates the
  window. "Add Folder…" shows a folder picker over the window.
- Clipboard hotkey: in Settings, Clipboard, press "Choose Keys…" and Option-Space:
  it says those keys already show Ferrolight and keeps listening. Press ⌥⌘V: the
  button shows it, "Remove" appears, and the menu has "Clipboard hotkey: ⌥⌘V". In
  another app, ⌥⌘V shows the panel in the clipboard history with the caret in the
  field; ⌥⌘V again hides it. With the panel showing other results, ⌥⌘V turns it to
  the clipboard history, and ⌥Space still only shows and hides it. "Remove" gives
  ⌥⌘V back to other apps.
- Upgrading from a build before the settings file, with exchange rates turned
  off and a clipboard history kept for 7 days: after the upgrade the menu shows
  the same, and settings.toml holds them.

First-run setup (start as a first launch: quit Ferrolight, delete
`~/Library/Application Support/io.github.dilipbk.ferrolight/` and run `tccutil
reset All io.github.dilipbk.ferrolight`):

- Launching shows the welcome page, its icon on glass and Continue focused, in front of every other window, even
  when another app is active; no macOS folder prompt appears yet, and the
  menu-bar index line does not count files.
- Hotkey page: ⌥Space is chosen. With another launcher holding Option+Space,
  the page says "Another app already uses ⌥Space. Choose other keys." and
  Continue is dimmed until other keys are chosen. "Other keys", then ⌃⌥K:
  ⌃⌥K opens the panel at once.
- Choosing ⌘Space adds the Spotlight page. "Open Keyboard Settings" opens
  System Settings at Keyboard; following the three steps there (Keyboard
  Shortcuts…, Spotlight, turn off Show Spotlight search) ticks the page
  within a second or two, and ⌘Space then opens Ferrolight, not Spotlight.
  Turning the switch back on un-ticks it. Check this reads the right switch:
  `defaults read com.apple.symbolichotkeys AppleSymbolicHotKeys` shows entry
  64 with `enabled = 0` once it is off. "Skip for Now" goes on without it.
- Files page: "Allow Access" brings macOS's prompts for Desktop, Documents and
  Downloads (only then), and each row ticks as you answer. Refuse Downloads:
  its row says "Not allowed" and "Open Privacy Settings" opens Privacy &
  Security, Files and Folders; turning Ferrolight's Downloads on there ticks
  the row without leaving the page. Files are found by name afterwards.
- Clipboard page: Continue is dimmed until one choice is made; "Keep
  clipboard history" shows "Keep entries for", 30 days chosen, and "Choose Keys…"
  for the clipboard hotkey, which can be left alone.
- Start at login: "Start at login" adds Ferrolight to System Settings,
  General, Login Items.
- The last page says "Press ⌥Space to try it." with the keys chosen; Done
  closes the window and the keys open the panel. The next launch shows no
  setup, and settings.toml holds each answer.
- Quit from the menu-bar item halfway through: the next launch shows setup
  again, with what was answered already chosen. Closing the window halfway
  instead: "Continue setup…" in the menu-bar menu opens it again.
- Copy settings.toml from a Mac that finished setup into a fresh data folder:
  setup appears, with those answers chosen.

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
  by itself. "Copied 138" shows for a second where the panel was. Clicking between the Query and "=" places the caret instead.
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

Scopes, Completion and Suggestions:

- `clip` lists "Clipboard history" first, with "⇥ Search in it" at its right,
  and "board" in grey after the text. Tab puts its icon in the magnifying
  glass's place, takes the row out of the list and leaves an empty field that
  says "Search clipboard history"; nothing else in the field moves. Typing
  shows "Clipboard history" at the field's right.
- Backspace in that empty field brings back `clip` and its row. With `inv`
  typed after Tab, Backspace with the caret before it (Command-Left Arrow)
  leaves `clip inv`, and Esc leaves `clip`; Esc again closes the panel.
- With an app whose name starts with "app" (App Store), `app` lists "Apps"
  first and App Store selected under it: Return opens App Store, Tab enters
  Apps.
- `/app`, `/file`, `/folder`, `/doc`, `/image`, `/video`, `/audio`, `/settings`
  and `/clipboard`, each with a space, show their own icons; `/dir ` and `/se `
  too. `/stgs` offers Settings pages, which Tab enters and a space does not. `/f` offers Files and Folders as rows; Return on one enters it
  and keeps the panel open. `/usr/local` offers no Scope.
- With VoiceOver, the row reads "Clipboard history, Command", and the field,
  once entered, "Search clipboard history".
- `g rust tauri` lists Google with the words after it and `google.com` under it;
  Return opens Google's results for them in the default browser. `goo` and Return
  puts `g ` in the field and keeps the panel. `/ql ` lists the six Quicklinks.
- Add a Snippet "Address" of two lines with the Keyword `addr` in Settings, on the
  Clipboard tab. In TextEdit, show the panel, type `addr` and press Return: both lines
  are pasted. `/clipboard ` does not list them, nor does another clipboard manager,
  and Command-V pastes them again. Give it Option-Shift-A: pressed in TextEdit, it
  pastes them without the panel, with the keys still held down too.
- A Snippet of `{date} {time} {clipboard}` pastes the date and the time as the menu
  bar's clock and Finder write them, and the text copied last. After copying a picture
  in Preview, its hotkey shows the panel with "No text on the clipboard" and pastes
  nothing.
- In the Snippet's form, Return starts a new line in the text, Tab and Shift-Tab leave
  it, Escape cancels, and Command-V, Command-A and Command-Z work in it. Removing a
  Snippet leaves "Removed" and Undo in its place, which closing Settings takes away.
- `/window ` without Accessibility shows one row, "Let Ferrolight list your windows";
  Return has macOS ask, or opens the right place in System Settings if it asked before. Once it is given, `/window ` lists
  the windows, the one used before the current first, and Return goes back to it. One
  minimized, one in full screen and one on another desktop, visited since Ferrolight
  started, say so, and Return brings each to the front. Ferrolight's own Settings is
  not listed. A browser window is one row, named after the tab in front.
- Command-W on a row closes that window and keeps the panel; again and again it closes
  the next ones. On a TextEdit document with unsaved text that asks to be saved, the
  panel hides after a second and TextEdit shows its question. On two such documents, both
  questions come forward, the first closed in front. VoiceOver says "Closed" and the
  title, then the row selected next. Command-W on an app that hides its window, such as
  Messages, takes the row away too, and it stays away.
- "Open windows hotkey" in Settings, on the General tab: with Option-Shift-W chosen, it
  lists the windows from any app, Return at once goes to the one before, and the keys
  again hide the panel. With "Show open windows in search" off, part of a title lists
  no window, and `/window ` still does.
- `/settings ` lists the pages System Settings shows, in the Mac's language
  (compare with System Settings' sidebar, and note any missing or extra);
  Return on one, such as Keyboard or Displays, opens System Settings at that
  page. Typing "displays" without the Scope also finds it. A pane another app
  installed (in `/Library/PreferencePanes`), if there is one, is listed and
  opens.
- Open Terminal with "term", then show the panel and type "ter": "minal" is
  drawn in grey after it, lined up with the typed text, and Tab types it (the
  caret moves to the end). Tab with no grey text does nothing, and focus stays
  in the field.
- With "ter" typed and "minal" in grey: moving the caret back (Left Arrow) hides
  the grey text, and Tab then does nothing, focus staying in the field; moving
  it to the end (Right Arrow) shows it again. Selecting text (Shift-Left Arrow,
  or Command-A) hides it too, and Tab does nothing.
- With an input method that composes (Japanese Romaji, or Pinyin), type "ter":
  no grey text is drawn while letters are underlined as being composed; once
  they are committed and the caret ends the text, it is drawn if there is one.
- After that, typing "te" shows "term" as a row right after the first; Return
  on it puts "term" in the field. Shift-Command-Delete on it forgets it. "Pause
  query history" shows a checkmark, and Queries chosen while it is checked are
  not offered; "Clear query history" removes every such row.
- With `/file notes` typed, hide the panel and show it again within a minute:
  the whole Query, `/file notes`, is in the field, selected, with no icon of its own;
  typing replaces all of it. Hide it for more than a minute: the panel starts
  empty.

Files and folders (start with no saved index: quit Ferrolight and delete
`~/Library/Application Support/io.github.dilipbk.ferrolight/` first). macOS keys
its folder permissions to the app's signature, and the bundle script signs ad
hoc, so a rebuilt app may be asked again; `tccutil reset All
io.github.dilipbk.ferrolight` clears earlier answers.

- The first launch shows no folder prompt until "Allow Access" on setup's
  files page; then macOS's prompts for Desktop, Documents and Downloads, each
  with Ferrolight's own sentence, and no prompt about accessing data from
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
- An external drive is not indexed. A file in `/Users/Shared` is found, and no
  longer once "Also search built-in drives" is turned off in Settings, Files.
- With Xcode installed, Instruments, Accessibility Inspector and Simulator are
  found by their names, as apps, and open.
- Quitting and reopening finds files at once, before the menu says the index has
  caught up.
- Note the memory Activity Monitor shows for Ferrolight once indexing is done,
  with the number of files indexed. (`scripts/measure-macos.sh` measures the
  memory with a 500,000-file tree; see
  [Measuring speed, memory and idle](#measuring-speed-memory-and-idle).)

Clipboard history (start as a first launch: quit Ferrolight, run `defaults
delete io.github.dilipbk.ferrolight`, delete
`~/Library/Application Support/io.github.dilipbk.ferrolight/clipboard-history.sqlite`
and the "Ferrolight clipboard history" item in Keychain Access, and `tccutil
reset Accessibility io.github.dilipbk.ferrolight`):

- First-run setup asks "Keep a history of what you copy?"; no separate
  pop-up appears. "Don't keep a history" keeps nothing (copy something, then
  `/clipboard ` says "Clipboard history is off"). "Clipboard history" in the
  menu turns it on; it then shows a checkmark.
- With it on, Keychain Access shows "Ferrolight clipboard history" (where:
  `io.github.dilipbk.ferrolight`, account `clipboard-history-key`), and the
  data folder holds `clipboard-history.sqlite`. Opening that file in a text
  editor or `strings` shows none of what you copied.
- Copy a sentence in TextEdit, a paragraph with bold text from Safari or Pages,
  an image (Preview: Edit, Copy; or a screenshot to the clipboard with
  Control-Shift-Command-4) and two files in Finder. `/clipboard ` lists them
  newest first, each with its app and "just now" or "1 min ago": the files by
  their names with the symbol of what they are, or of a plain file if they
  differ, the image as "Image" and its size with a thumbnail. `/c`, `/cl`, `/clip` and `/cb`, each with a space, list the same;
  `/clipboard` followed by a word of one entry, or `/c finder`, lists only the
  entries that match; `/usr/local` is still an ordinary search.
- In TextEdit, with the caret in a document, open Ferrolight, type `clip`, Tab and
  press Return on the sentence: the panel hides and the sentence is pasted
  where the caret was. The first time, macOS asks to allow Ferrolight in
  Accessibility instead; if it is not allowed, nothing is pasted, the sentence
  is on the clipboard (Command-V pastes it), and the menu shows "Copied. Allow
  Ferrolight in Accessibility to paste directly", which opens the setting.
  After allowing it, Return pastes directly, and the menu line goes away.
- Return on the rich paragraph pastes plain text into a rich TextEdit
  document; Option-Return pastes it bold, as it was. Return on the image pastes
  the image; on the files in a Finder window, copies of the files. A click on a
  row pastes as Return does. Pasting does not add the entry again: it stays
  where it was in the list.
- Copy a password from a password manager that marks it (1Password, Bitwarden,
  KeePassXC, the Passwords app) and a one-time code: neither is listed.
- "Pause clipboard history": a checkmark, and nothing copied meanwhile is
  listed, also after quitting and reopening; unchecking it records again (what
  was copied while paused is not added).
- Command-P on an entry pins it ("Pinned · " in its line, listed first);
  Command-P again unpins it. Command-Delete deletes the selected entry at once,
  and the next one is selected. With an app selected, Command-Delete deletes
  the Query back to its start instead.
- "Keep for" shows 1 day, 7 days, 30 days (checked at first) and 90 days;
  choosing 1 day forgets unpinned entries copied more than a day ago at once.
- "Clear clipboard history" leaves only the pinned entries.
- Turning "Clipboard history" off: `/clipboard ` says it is off and nothing is
  recorded; turning it on again shows what was there.
- Quitting and reopening keeps the history, its pins and the pause.
- Turn off clipboard access for Ferrolight in System Settings, Privacy &
  Security, Paste from Other Apps, and copy something: nothing is recorded and the menu says reading
  the clipboard is not allowed, with no repeated prompts.

Check for updates (the one check CI cannot make: a real request to GitHub):

- After launching, nothing is asked of GitHub until "Check for Updates…" is
  chosen (watch with Little Snitch or LuLu, or `nettop -p Ferrolight`: no
  connection to api.github.com until then).
- "Check for Updates…" shows the window in front. While no release is
  published, it says "No release yet" and names the version you have; once one
  is, a build older than it says "Ferrolight … is available", and "Open Release
  Page" opens that release on github.com in the default browser and closes the
  window; a build of the same version says "Ferrolight is up to date".
- With Wi-Fi off, it says "Couldn't check for updates" with "Ferrolight
  couldn't reach GitHub…"; turning Wi-Fi on and pressing "Try Again" checks
  again.
- Choosing it many times within an hour (over sixty) eventually says GitHub has
  had too many checks from your network.
- Esc closes the window, and Return presses the blue button.
- After the repository is renamed to `ferrolight`, a build made before the
  rename still finds the latest release (GitHub redirects the old address).
