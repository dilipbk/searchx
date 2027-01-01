# Ferrolight feature backlog

Every feature discussed for Ferrolight, grouped by when it is planned. This is a living list: features move between groups as decisions are made in the design sessions. Terms in **bold** are defined in [`CONTEXT.md`](../CONTEXT.md).

- **v1** is the "instant and exact" core: it must be fast and trustworthy before anything else is added.
- **Next** follows v1 closely.
- **Later** is wanted but not scheduled.
- Items marked *(added)* were proposed during design, beyond the original brief.

Platforms: macOS first, then Windows, then Linux. Each has its own native interface over one shared Rust core (see [ADR 0003](adr/0003-native-interface-per-os-over-shared-rust-core.md)).

## Build order for v1 on macOS

Each piece is usable when it lands.

1. Hotkey, window, and finding and opening apps, ranked by **Tier**.
2. File and folder index for the home folder.
3. **Picks**, **Frecency**, **Affinity**, and forgetting what was learned.
4. **Instant Answers**.
5. **Scopes**, **Completion** and **Suggestion**.
6. Clipboard history.
7. **Commands**, secondary actions, the web fallback row.
8. Settings and first-run setup, then an unsigned preview release. The signed release follows once the Apple developer account is in place.

## Build order for v1 on Windows

Planned to start once the Mac's keystroke target is met ([#45](https://github.com/dilipbk/searchx/issues/45)) and 0.2.0 is out. Windows 11 22H2 or later, on x64 and ARM64, unpackaged and unsigned at first ([ADR 0007](adr/0007-windows-interface-unpackaged-and-unsigned-at-first.md)). The same features as on macOS, in the same order; each piece is usable when it lands.

1. Hotkey, window, and finding and opening apps ([#50](https://github.com/dilipbk/searchx/issues/50)).
2. File and folder index for the user folder ([#51](https://github.com/dilipbk/searchx/issues/51)).
3. **Picks**, **Frecency**, **Affinity**, and forgetting what was learned ([#52](https://github.com/dilipbk/searchx/issues/52)).
4. **Instant Answers** ([#53](https://github.com/dilipbk/searchx/issues/53)).
5. **Scopes**, **Completion** and **Suggestion** ([#54](https://github.com/dilipbk/searchx/issues/54)).
6. Clipboard history ([#55](https://github.com/dilipbk/searchx/issues/55)).
7. **Commands**, secondary actions, the web fallback row ([#56](https://github.com/dilipbk/searchx/issues/56)).
8. Settings and first-run setup, the Windows builds in the releases, and measured numbers ([#57](https://github.com/dilipbk/searchx/issues/57)).

## Build order for Correction

The first Next feature, designed in [ADR 0009](adr/0009-correction-replaces-the-list-never-the-field.md). The core comes first; each interface then draws one line.

1. The core searches for a **Correction** ([#139](https://github.com/dilipbk/searchx/issues/139)).
2. macOS shows "Showing results for" ([#140](https://github.com/dilipbk/searchx/issues/140)).
3. Windows shows "Showing results for" ([#141](https://github.com/dilipbk/searchx/issues/141)).

## Build order for the redesign

The look designed in [ADR 0010](adr/0010-native-materials-with-a-few-signature-moments.md), on macOS 26 and later ([ADR 0011](adr/0011-macos-26-is-the-mac-minimum.md)). It is built macOS first, then Windows. The File preview was designed while pieces 5 to 8 were still open. Every piece is checked with screenshots rendered on GitHub Actions.

1. macOS 26 is the Mac minimum ([#158](https://github.com/dilipbk/searchx/issues/158)).
2. The macOS **Panel** in Liquid Glass, with Heat ([#151](https://github.com/dilipbk/searchx/issues/151)).
3. The macOS **Selected Result** drop, **Key Hints**, and rows without kind chips ([#152](https://github.com/dilipbk/searchx/issues/152)).
4. The app icon, menu-bar glyph and wordmark ([#153](https://github.com/dilipbk/searchx/issues/153)).
5. The macOS Setup welcome page, Settings and the update window ([#154](https://github.com/dilipbk/searchx/issues/154)).
6. The Windows **Panel**: Heat, the drop, **Key Hints** and shorter paths ([#155](https://github.com/dilipbk/searchx/issues/155)).
7. The Windows app icon and tray glyph ([#156](https://github.com/dilipbk/searchx/issues/156)).
8. The Windows Setup welcome page, and Mica for Setup, Settings and the update window ([#157](https://github.com/dilipbk/searchx/issues/157)).

## Build order for File preview

The second Next feature, designed in [ADR 0012](adr/0012-preview-is-a-picture-or-the-first-lines.md).

1. The core says what a **Preview** shows, reads its text, and keeps whether it is on ([#172](https://github.com/dilipbk/searchx/issues/172)).
2. The macOS **Preview** ([#173](https://github.com/dilipbk/searchx/issues/173)). It does not wait for the rest of the redesign.
3. The Windows **Preview** ([#174](https://github.com/dilipbk/searchx/issues/174)), after the Windows **Panel** of the redesign ([#155](https://github.com/dilipbk/searchx/issues/155)), which changes the same window.
4. Clipboard entries on both ([#238](https://github.com/dilipbk/searchx/issues/238)), designed in [ADR 0016](adr/0016-a-copied-thing-is-previewed-whole.md).
5. A file's text scrolls, and an image says its size in pixels ([#240](https://github.com/dilipbk/searchx/issues/240)).

## Build order for Quicklinks

The third Next feature, designed in [ADR 0019](adr/0019-a-quicklink-is-an-item-found-by-its-keyword.md).

1. The core reads and changes **Quicklinks** in the settings file, finds and ranks them, fills in their words, and lists them in the `/quicklink` **Scope** ([#258](https://github.com/dilipbk/searchx/issues/258)).
2. macOS: their rows, actions and **Preview**, the list in Settings, and the **Tip** with its sign ([#259](https://github.com/dilipbk/searchx/issues/259)).
3. Windows: the same ([#260](https://github.com/dilipbk/searchx/issues/260)).

## Build order for Keywords and hotkeys

The fourth Next feature, designed in [ADR 0020](adr/0020-any-item-can-have-a-keyword-and-a-hotkey.md).

1. The core reads and changes the **Keyword** and hotkey of any **Item** in the settings file, finds and ranks an **Item** by its **Keyword**, and says what its hotkey does ([#265](https://github.com/dilipbk/searchx/issues/265)).
2. macOS: the hotkeys, the action, the list in Settings, and the **Tip** with its sign ([#266](https://github.com/dilipbk/searchx/issues/266)).
3. Windows: the same, and a running app is brought to the front ([#267](https://github.com/dilipbk/searchx/issues/267)).

## Build order for Snippets

The fifth Next feature, designed in [ADR 0021](adr/0021-a-snippet-is-pasted-never-typed-in-as-you-type.md). Its decision record, the core, macOS and Windows are one pull request.

1. The core reads and changes **Snippets** in the settings file, finds and ranks them, looks through their texts in the `/snippet` **Scope**, and fills in their placeholders.
2. macOS and Windows: pasting one from the **Panel** or by its hotkey, its row, actions and **Preview**, "Save as Snippet…" in the clipboard history, the list in Settings with Undo, and the **Tip** with its sign.

## Build order for the window switcher

The sixth Next feature, designed in [ADR 0022](adr/0022-an-open-window-is-found-but-never-remembered.md). Its decision record, the core, macOS and Windows are one pull request.

1. The core holds the open **Windows** apart from its index, orders them by last use, finds them in the `/window` **Scope** and in an ordinary search, and keeps the two settings.
2. macOS and Windows: reading the windows each time the **Panel** opens, bringing one forward, closing and minimizing it, its row and actions, the setting and the hotkey, and the **Tip** with its sign; on macOS, the row that asks for permission.

## Build order for Tips

Designed in [ADR 0013](adr/0013-flick-shows-a-tip-in-the-empty-preview.md).

1. Flick drawn once by a script in `brand/tools/`, as SVG, Swift and Windows path data, with every sign ([#194](https://github.com/dilipbk/searchx/issues/194)).
2. The core holds the **Tips**, their keys on each operating system and their order, and says which comes next ([#195](https://github.com/dilipbk/searchx/issues/195)).
3. The macOS **Tip**: Flick, its motion, Reduce Motion and Increase Contrast ([#196](https://github.com/dilipbk/searchx/issues/196)).
4. The Windows **Tip**, in the Windows **Preview** ([#197](https://github.com/dilipbk/searchx/issues/197)).

## Build order for the design rulebook

The rules and tokens of [ADR 0014](adr/0014-design-rules-in-a-rulebook-values-in-one-token-file.md), in [`design/RULEBOOK.md`](design/RULEBOOK.md). Each piece is checked with screenshots rendered on GitHub Actions.

1. The rulebook, the token file and its checks.
2. `brand/tools/tokens.py` writes the tokens as Swift for the Mac and as C# and XAML resources for Windows ([#214](https://github.com/dilipbk/searchx/issues/214)).
3. The macOS **Panel** takes its values from the tokens and fixes the drift the rulebook's audit lists: concentric corners, one text column, five type sizes, one selection look ([#215](https://github.com/dilipbk/searchx/issues/215)).
4. The Windows **Panel** does the same, on Fluent 2's type ramp and corners ([#216](https://github.com/dilipbk/searchx/issues/216)).
5. Heat's contrast over the glass in light appearance is measured, and settled (rule C4, [#217](https://github.com/dilipbk/searchx/issues/217)).

## v1: instant and exact

### Summoning
- Ferrolight lives in the menu bar with no Dock icon; on Windows, in the notification area, with no taskbar button and no Alt+Tab entry. First run asks whether to start at login.
- Only one Ferrolight runs at a time. On macOS the copy just opened asks the other to quit and takes over, as after an update it is the new one; on Windows the one already running shows its **Panel** ([#186](https://github.com/dilipbk/searchx/issues/186)).
- Opened from outside Applications on macOS, such as from Downloads, it offers to move itself there, putting an older copy in the Trash, so an update never leaves two copies. "Not Now" is remembered until the next version.
- With nothing typed, it shows your top **Items** by **Frecency**, none of them selected, so a **Panel** opened only to look has nothing chosen: Enter does nothing until the down arrow selects the first row, or the pointer the row it moves onto. While the **Preview** is on, it shows a **Tip** until then, with Flick, Ferrolight's character ([ADR 0013](adr/0013-flick-shows-a-tip-in-the-empty-preview.md)). Reopened within a minute, the last **Query** is still there, selected so that typing replaces it.
- Global hotkey opens Ferrolight on the screen you are working on; Esc or clicking away hides it.
- Default hotkey is Option+Space on macOS and Alt+Space on Windows. First run detects a clash with another app and asks you to choose, and offers a guided step for taking over Cmd+Space from Spotlight.
- On Windows, Alt+Space is often already taken, by Copilot or PowerToys Run. First run then says so and offers Win+Alt+Space, or failing that Alt+Shift+Space, or keys you press. The hotkey is always registered with the operating system, never caught with a keyboard hook, so Ferrolight never takes keys another app holds, nor the Windows key ([ADR 0008](adr/0008-hotkey-registered-never-hooked.md)).
- The window is kept ready in the background so it appears without a visible delay.
- Fully keyboard-driven: arrows to move, Enter to open, Tab to enter a **Scope** offered or accept a **Completion**, a modifier plus a number to open the nth **Result**. *(added)*
- The usual text shortcuts work in the search field: select all, copy, cut, paste, undo and redo.
- The mouse works too: moving the pointer over a **Result** selects it, clicking opens it, and the list scrolls.

### Finding apps
- Every installed app is findable by name, by initials ("vsc" for Visual Studio Code) and by well-known alternate names.
- System settings pages are findable, and listed on their own with the `/settings` **Scope**. They rank, and are learned about, like apps.
- On macOS, only the pages System Settings shows on this Mac are listed, under the name its sidebar gives them: no Trackpad page on a Mac without a trackpad, and Energy in place of Battery on a Mac without one. Each page says when it is hidden, by what the Mac has, and Ferrolight reads that. A page that cannot be opened by its link is left out.
- On macOS, apps are looked for in the Applications folders, up to three folders down, and in the folders where an app keeps apps of its own that a person opens, as Xcode does with Instruments and Simulator. Helpers an app runs in the background are not listed.
- On Windows, apps are the ones Start shows, desktop and Store apps alike, and settings pages are Windows Settings pages.

### Finding files and folders
- Ferrolight keeps its own index of file and folder names, so results do not depend on the operating system's search.
- Default coverage is the home folder and the computer's built-in drives, with no administrator prompt ([ADR 0001](adr/0001-home-folder-index-by-default.md)). On Windows the home folder is the user folder (`C:\Users\<name>`), and Desktop, Documents, Downloads, Music, Pictures and Videos wherever the person has moved them, such as to another drive. The contents of the user folder's `AppData` are skipped, as a dot-folder's are, and so are those of its `Links`, `Favorites`, `Searches` and `Contacts`, where Windows makes shortcuts the person never made (a folder of one of those names deeper in, such as a project's own `AppData`, is read). Files and folders Windows marks Hidden or System (`NTUSER.DAT`, `desktop.ini`) are left out, as Explorer hides them, except `AppData` itself and dot-folders, which are found, and a dotfile marked Hidden alone (Git for Windows can mark `.gitignore` so), which is found like any dotfile. Cloud files (OneDrive and other sync apps) are indexed by name without downloading anything, and Ferrolight never asks a sync app for anything. When the sync app keeps every file and folder name on the computer, as Microsoft's own sample sync app does, the files in its cloud folders are all found. When it fetches a folder's listing only once the folder is first opened, that folder is found, and the files in it are found as soon as something else, such as File Explorer, has opened it.
- The index stays current as files are created, renamed, moved and deleted.
- The contents of dependency, build and cache folders (`node_modules`, `target`, `.git`, `Library/Caches`) are skipped by default.
- Dotfiles such as `.zshrc` are indexed but shown only when the **Query** starts with a dot. A folder whose name starts with a dot (`.config`, `.cache`) is indexed the same way, but its contents are skipped by default.
- Packages that macOS shows as a single file (an app, a Photos library, an Xcode project) are indexed as one **Item**; Ferrolight does not look inside them.
- Links are indexed as themselves and never followed.
- Cloud-synced folders inside the home folder (iCloud Drive, Dropbox, OneDrive) are indexed by name without downloading anything.
- On the built-in drives, what you keep outside the home folder is found: on Windows a folder such as `D:\Photos`, on macOS `/Users/Shared` and any built-in drive beside the one macOS starts from. The contents of Windows' own folders, `Program Files`, `ProgramData`, game libraries (Steam, Xbox, Epic) and other people's user folders are skipped. This can be turned off. USB and network drives are indexed only if you add them.
- Folders to include or exclude are configurable. An included folder is found by its own name as well as by what is in it, once however many places list it, while it can be reached; the home folder itself is not listed. *(added)*

### Ranking
- **Results** are one ranked list with a small **Kind** label on each row and no group headings. An **Instant Answer** is always first when the **Query** is calculable.
- Matching works on names in any script (Devanagari, accented Latin, Chinese and so on) and ignores case and accents. The interface itself is English-only in v1.
- Every match falls into a **Tier**: exact name, then name prefix, then word prefix, then initials, then looser matches. A better **Tier** always comes first.
- Loose matches are shown only when nothing better matched. They catch abbreviations and dropped letters ("qrtrly" finds Quarterly Taxes, "offste mtg" finds Meeting Notes - Offsite) without adding noise under good **Results**. Each word of the **Query**, in any order, starts where a word of the name starts, and each next letter comes at most three letters after the one before it or starts a later word. Letters scattered across a long name are not a match, so a sentence typed to search the web finds nothing and the web search row appears.
- Apps come before files and folders: an app that matches by its name, a prefix, the start of a word or its initials ranks above every file and folder, whatever **Tier** they match with ("vsc" finds Visual Studio Code first even when many files start with "vsc"). An app that matches only loosely or inside a word ranks with the files by **Tier**.
- Apps also come before settings pages and **Commands** in the same way: an app that matches by its name, a prefix, the start of a word or its initials ranks above every settings page and **Command**, even one whose whole name is the **Query** ("vpn" finds NordVPN above the VPN settings page; [#125](https://github.com/dilipbk/searchx/issues/125)). Settings pages and **Commands** that match so come next, above every file and folder. A settings page wanted first for a **Query** can be picked for it.
- Until anything is learned, the order within a **Tier** is: apps first, then settings pages and **Commands**, then files and folders by how recently they changed, then shorter names, then alphabetical.
- The fixed rule: what Ferrolight learns may reorder **Results** only within a **Tier**; it never lifts a worse match above a better one. The single exception is a **Pick** for the exact **Query** typed.
- One **Pick** is enough: the thing you chose for a **Query** comes first the next time you type it. When several things have been chosen for the same **Query**, the one chosen last comes first, then the others, most recently chosen first.
- A longer **Query** that starts with a picked one inherits the **Pick** at lower strength: the picked thing leads the **Results** in its own **Tier**, but is never lifted above a better match. The longest picked beginning counts most.
- **Frecency** breaks ties within a **Tier**: among **Results** that match equally well, the things you have opened before come first, the more often and the more recently the higher. It halves every 30 days without use. Opening something with nothing typed counts toward its **Frecency**, but is not a **Pick**.
- **Affinity** adapts to your style: if most of your **Picks** are files and folders, files and folders move ahead of apps within a **Tier**. It starts neutral, with apps slightly ahead: apps keep their lead until recent file and folder **Picks** outweigh recent app **Picks** by more than two.
- Once **Affinity** favours files and folders, the apps-first rules above no longer apply for you: everything ranks by **Tier**, with files and folders first within each. An app you want first for a **Query** can still be picked for it.
- With no history for a **Query**, ranking falls back to match quality and how recently a file changed, so past habits never distort an unfamiliar search.
- Where learning visibly put a **Result** (first because of a **Pick** for this **Query**, or listed with nothing typed), the selected **Result** shows how to forget it, and nothing else does. Forgetting a **Pick** puts the **Result** back where it matches and leaves the **Frecency** it added; forgetting an **Item** listed with nothing typed forgets everything learned about it, so it leaves that list. Everything learned can be reset. The interface does not explain the ranking: what is learned should feel like the right thing coming first, and the only thing a person needs about it is a way to undo it.
- What is learned is kept only on the device, in a plain-text file in Ferrolight's data folder, and survives a restart. It is bounded: at most 1,000 things and 1,000 **Picks**; past that the least used are forgotten first, and something unused for about 100 days fades out by itself.

### Help while typing
- **Completion** of the **Query** from your own history: greyed text finishing the **Query** as the top **Result**'s name, when that **Result** was chosen before and its name starts with what was typed. None once a space ends what was typed, since the next word is still to come, and none when an **Instant Answer** is first.
- **Suggestion** rows from **Query History**: up to two past **Queries** that start with what was typed, right after the top **Result**, the most used first, then the most recent. With nothing else found they are the only rows.
- **Query History** records each **Query** a **Result** was chosen for: an app, file, folder or settings page opened, or an answer copied. Each is kept once however it was written, as last typed, and fades like **Frecency**; at most 500 are kept.

### Scopes
- `/file` (also `/files`), `/folder` (`/folders`, `/dir`), `/app` (`/apps`), `/settings` (`/prefs`). `/file` never lists folders.
- File-type **Scopes**: `/video` (`/videos`, `/movies`), `/image` (`/images`, `/photos`, `/pictures`), `/audio` (`/music`), `/doc` (`/docs`, `/documents`), told by the file's extension in any case. *(image, audio, doc added)*
- `/clipboard` for clipboard history, also written `/clip` or `/cb`. *(added)*
- No alias is a folder at the root of a Mac or Linux disk (`/users`, `/applications`, `/library`, `/home`), so typing such a path is never taken for a **Scope**.
- Within a **Scope**, **Results** are ranked as without one, among the **Scope**'s **Items** alone; nothing learned brings an **Item** into a **Scope** it is not in. With nothing typed after it, a **Scope** lists its **Items**: the ones opened most first, then apps and settings pages alphabetically, files and folders the most recently changed first.
- Nobody has to remember a **Scope**'s exact name. Each has a name and short aliases, and a **Scope** is found by its name, an alias, or any beginning of either (`/c` is the clipboard). Failing that, letters that appear in order in its name offer it (`/clpbrd`), but a space after them does not enter it, as they are only a guess. `/` alone offers every **Scope**.
- **Offered while typing:** nobody has to type `/`. From the third letter of a single word that begins a **Scope**'s name or an alias (`clip`, `app`, `file`), that **Scope** is offered as the first row, above every other **Result**, and stays out of the field. After a `/`, every **Scope** the letters fit is offered from the first letter (`/f` for Files and Folders). The best real **Result** stays selected, so Return opens it as before; the **Scope** is selected only when nothing fits better. *(added)*
- **Entered:** Tab enters the **Scope** offered, or the one selected; so do Return or a click on its row, and a space after `/` and its letters, which takes the first one that fits. Its row leaves the list, its icon takes the magnifying glass's place, and only what it lists is searched. The empty field says so ("Search clipboard history"); once something is typed, its word stands at the right of the field. *(added)*
- **Left:** Backspace at the start of the field puts back what was typed to enter it, before the words typed since. Esc goes back to what was typed to enter it, and closes the **Panel** from there. Typing a real path such as `/usr/local` still works as a path. *(added)*

### Instant Answers
- Arithmetic from basic to complex, shown as you type and only when the **Query** is actually calculable.
- Percentages ("15% of 80", "120 + 15%"), unit conversion, currency conversion, number bases. *(added)*
- Currencies are understood however people write them: ISO codes, symbols, common abbreviations, names in the singular or plural, and country names or demonyms ("npr", "nrs", "rs", "रु", "nepal", "nepalese rupees"). A name several currencies share ("rupees", "dollars", "pesos") means the currency of the Mac's region when that region uses one of them, and otherwise the most widely used one; the answer always shows the ISO code, so the reading is visible.
- Answers show at most two decimal places ("1/3" gives 0.33, "100 f to c" gives 37.78 °C), dropping trailing zeros; a number too small for two decimals keeps its significant digits ("0.000123"). Number bases, exact integers and money are unaffected. What is copied is what is shown.
- Time zones and date maths ("3pm PST in Kathmandu", "days until 25 dec"). *(added)*
- An **Instant Answer** that fits is shown in the search field itself, in grey after the **Query** ("120 + 15%  = 138"), instead of as a row; its note, if any, sits small at the right of the field when there is room. Enter copies it; the Down arrow moves into the **Results** below, and Up from the first **Result** returns to it. A longer answer, or one whose note warns that an exchange rate is old, is shown as the first row instead.
- Enter copies the answer, and "Copied 138" shows for about a second where the **Panel** was; past calculations can be recalled. *(added)*
- The **Calculation History** is reached by typing `=`, or from "Show calculation history" in the menu-bar menu; with nothing in it, `=` says how it fills up.

### Clipboard history
- Each entry's icon says what was copied: text, a link, an email address, a colour (a swatch of it), code, an image (its thumbnail), a video, audio, a document, a folder, an archive, an app (its own icon) or another file. Several files show what they all are, or a plain file when they differ. Whether text is code is a guess from the text and the app it came from; what is in doubt is text. *(added)*
- First run asks whether to keep clipboard history; it is never silently on. History is kept for 30 days by default.
- A hotkey of its own, the clipboard hotkey, shows the **Panel** in the clipboard history from any app, and hides it when pressed there again. There is none until the person chooses the keys: setup offers it to someone who keeps a history, and Settings sets, changes and removes it. It cannot be the same as the hotkey that shows Ferrolight, and keys another app holds are said in setup, in settings and in the menu ([ADR 0008](adr/0008-hotkey-registered-never-hooked.md)). *(added)*
- Text, images and copied files are kept and searchable.
- Entries marked as sensitive by password managers are never stored. *(added)*
- Choosing an entry pastes it straight into the app you were in. Enter pastes plain text; a modifier keeps the original formatting. On macOS this asks for the Accessibility permission the first time; if you decline, the entry is copied for you to paste, and a line says so and where to allow pasting. Windows asks nothing, but does not let other apps type into an app running as administrator; there the entry is copied for you to paste. *(added)*
- Pin entries, pause recording, and choose how long history is kept. *(added)*
- Deleting an entry asks nothing: for a few seconds the field says "Deleted. ⌘Z to undo" (Ctrl+Z on Windows), which puts the entry back where it was. The entry leaves the disk at once; until the offer ends it is held only in memory, still encrypted. *(added)*
- History is encrypted on disk, with the key kept by the operating system: in the Keychain on macOS, protected with DPAPI on Windows. This protects it in backups and from other accounts on the machine, not from malware running as you. *(added)*
- The **Preview** shows all that was copied ([ADR 0016](adr/0016-a-copied-thing-is-previewed-whole.md)): a whole text, scrolled with the wheel or `⌥↓` (`Alt+↓` on Windows), and code in colours; an image, large; a color with its HEX, RGB, HSL and OKLCH, each of which `⌘K` (`Ctrl+K`) can copy; a copied file as in any search. A link is never followed.

### Acting on a Result *(added)*
- Every **Result** has secondary actions: reveal in folder, copy path, copy name, open with another app. Copying a path or a name says so, as copying an answer does.
- Run as administrator on Windows (Ctrl+Shift+Enter).

### Commands *(added)*
- System **Commands**: lock, sleep, restart, shut down, empty trash, toggle dark mode.
- What fails says so on the row that failed, with why or what to do: the Panel stays, or comes back when a **Command** fails after it hid, and the **Query** is kept.
- Restart, shut down and empty trash ask for confirmation; the others run immediately.

### When nothing local matches *(added)*
- A "search the web for ..." row opens the **Query** in the default browser, using Google unless another search engine is chosen in settings. Nothing is sent until that row is chosen.

### Trust and performance *(added)*
- No account and no telemetry; everything stays on the device.
- There are only two network requests: a daily download of public exchange rates for currency conversion, which can be switched off, and "check for updates", which asks GitHub Releases for the newest version only when you choose it. Neither sends anything about you.
- Published speed targets with a repeatable benchmark, in [PERFORMANCE.md](PERFORMANCE.md) with the numbers measured on real Macs and how to get them yourself:
  - The search core answers a **Query** over one million file names in under 10 ms. A change that breaks this cannot be merged.
  - The window is visible within 50 ms of the hotkey, and **Results** update within one screen frame (16 ms) of a keystroke. These are measured on real machines first and become merge gates once they can be automated reliably.
- Memory and idle targets, measured and published with the speed numbers but not blocking a merge at first: under 150 MB of memory with a 500,000-file index, and no processor use while hidden.
- No automatic update check in v1: "check for updates" is an action you run yourself, against GitHub Releases.
- macOS releases are published on GitHub Releases. Previews (every release before 2.0) are ad hoc signed, not signed by Apple: macOS warns the first time each is opened, and the release notes explain how to open it. The first release signed and notarised under the project's Apple developer account is 2.0, and it opens without a warning ([#39](https://github.com/dilipbk/searchx/issues/39)). See [`RELEASING.md`](RELEASING.md).
- Windows builds join the same releases, as zips for x64 and ARM64, once the Windows interface has every v1 feature. They are unsigned at first: SmartScreen warns until you choose "Run anyway", and Smart App Control blocks them ([ADR 0007](adr/0007-windows-interface-unpackaged-and-unsigned-at-first.md)).
- Settings for the hotkey, the clipboard hotkey, indexed folders, exclusions, light and dark theme, and privacy. All settings live in one plain-text file you can read, edit and copy to another machine; the settings window edits that file. Setup, Settings and the update window can be used from the keyboard alone.
- You can delete any single entry from **Query History**, **Picks** or clipboard history, clear all of it, and pause remembering. All of it is kept only on the device.

## Next

- **File preview** before opening (ADR 0012): beside the **Results**, a still picture of an image, PDF, video, audio or Office file, with an image's size in pixels, or the first 16 KB of text, code and Markdown, with the comments, strings, numbers and keywords of code in colours of their own ([ADR 0018](adr/0018-code-in-the-preview-has-four-colours.md)). Turned on and off with `⌘Y` on macOS and `Alt+P` on Windows. Nothing plays in it, only a text scrolls, and a cloud file is never downloaded for it.
- **AI Answers** for open questions such as "How can I maintain weight", shown with sources, using your own API key or a local model; follow-up questions. *(follow-ups added)*
  - Ferrolight decides on the device whether a **Query** is an open question. There is no separate "Ask AI" button and nothing is sent per keystroke.
  - If nothing local matches strongly, the **AI Answer** starts by itself after about half a second without typing. If a strong local match exists, it stays first and the **AI Answer** waits below until selected.
  - A setting turns automatic starting off.
- **Correction** for typos, from the names of apps, settings pages, Commands and learned **Items**, and past **Queries** (ADR 0009); from file names later, if it fits the speed gate.
- Whole-disk indexing as an opt-in, using a small privileged helper.
- Opt-in automatic update check. *(added)*
- Search inside file contents. *(added)*
- **A Keyword and a hotkey for any Item** (ADR 0020): "ps" puts Photoshop first, and a hotkey opens it from any app, or puts it away when it is in front. An app, file, folder, settings page, **Command** or **Quicklink** can have either or both, set from ⌘K (Ctrl+K) and kept in the settings file. *(added)*
- **Quicklinks** (ADR 0019): a saved address opened by its name or its **Keyword**, with the words typed after the **Keyword** filled in ("g rust tauri" searches Google). Google, DuckDuckGo, YouTube, Wikipedia, GitHub and Google Maps come with Ferrolight; people add, change and remove them in Settings. Nothing is sent until the row is chosen, and the words are never remembered. *(added)*
- Emoji and symbol picker. *(added)*
- **Snippets** (ADR 0021): a text such as an address, saved once and pasted into the app you were in by its name, its **Keyword** or its hotkey, with the date, the time or the copied text filled in. A text in the clipboard history can be saved as one. It is never expanded as you type, as that needs watching every key. *(added)*
- **Window switcher** (ADR 0022): `/window` lists the windows that are open, the one before the current first, and an ordinary search finds them by their titles. Enter brings one to the front from wherever it is, and ⌘K (Ctrl+K) closes or minimizes it. Nothing about a **Window** is ever saved. *(added)*
- Browser tabs, bookmarks and history. *(added)*
- Kill a running process. *(added)*
- Developer utilities: UUID, hashes, base64, timestamps, colour conversion. *(added)*
- Dictionary definitions and translation. *(added)*
- Browse folders inside Ferrolight; select several files and act on them together; drag a **Result** out into another app. *(added)*
- Recent documents for an app. *(added)*
- Linux support: X11 and Wayland (KDE, Hyprland, Sway, COSMIC, and GNOME with a companion extension).

## Later

- Extensions written by other people, each running separately with declared permissions. *(added)*
- Natural-language file search ("the PDF I downloaded last week about taxes"). *(added)*
- Search by meaning, not only by words. *(added)*
- Window management: snap and tile windows from the keyboard. *(added)*
- Calendar (join the next meeting), contacts, music control. *(added)*
- Quick notes and to-do capture. *(added)*
- Settings kept in plain files that sync through any folder-sync tool; themes. *(added)*
- Import of settings and habits from Alfred, Raycast and PowerToys. *(added)*
- Picker mode for scripts: pipe a list in, get the chosen line out. *(added)*
- Find text in screenshots and images. *(added)*
- Colour picker, password-manager integration, SSH and terminal shortcuts. *(added)*
- Toggles for Wi-Fi, Bluetooth and do-not-disturb. *(added)*
