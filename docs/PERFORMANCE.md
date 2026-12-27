# Ferrolight performance

Ferrolight publishes its speed, memory and idle targets, and the numbers it gets on real Macs and Windows PCs, with a way to get the same numbers yourself. The targets come from [FEATURES.md](FEATURES.md#trust-and-performance). Terms in **bold** are defined in [`CONTEXT.md`](../CONTEXT.md).

## Targets

| What | Target | Checked |
| --- | --- | --- |
| Search core: a **Query** over one million file names | under 10 ms | on every change, by CI; a change that breaks it cannot be merged |
| Hotkey to window visible | within 50 ms | on real Macs and PCs, published below; a merge gate once it can be automated reliably |
| Keystroke to **Results** updated | within one screen frame (16 ms) | on real Macs and PCs, published below; a merge gate once it can be automated reliably |
| Keystroke to **Results** updated, with the **Preview** on | within one screen frame (16 ms) | on real Macs, published below |
| Memory with a 500,000-file index | under 150 MB | on real Macs and PCs, published below; not blocking |
| Processor use while hidden | none | on real Macs and PCs, published below; not blocking |

## Measuring on your Mac

You need a Mac with macOS 26 or later, Xcode and rustup, and a clone of this repository. From the repository root:

```sh
scripts/measure-macos.sh
```

It takes about 15 minutes. Leave the Mac alone while it runs, unlocked: a click elsewhere hides Ferrolight's panel, and the run stops and says so. The script keeps the display and the Mac awake until it ends (`caffeinate`). Quit any other copy of Ferrolight first, so that it does not use the processor during the idle readings. Close other busy apps too.

While the app is measured it prints each step as it starts: every fifth time the panel is shown, then each of the two idle readings with the time it ends. During an idle reading nothing else is printed for three minutes; that is expected.

If the app is still running well past that (`scripts/run-with-watchdog.sh` allows twice the idle readings, 15 seconds for each time the panel is shown, and about 7 minutes more: about 28 minutes on a full run), the script takes it to be stuck. It records where the app was stuck with macOS's `sample` tool into `macos/build/performance/ferrolight-hang-<date>.txt`, stops the app and exits. The file holds the app's call stacks and the libraries it loaded, with the home folder's path replaced by `~`; send it in an issue.

When it ends it prints the path of its report, `macos/build/performance/ferrolight-performance-<date>.md`: a Markdown table of each number beside its target, headed with the Mac's model, chip, memory and macOS version, and the Ferrolight commit measured. Paste it under [Published results on macOS](#published-results-on-macos). It names nothing personal: no serial number, Mac name or user name.

What the script does, in order:

1. Builds the core and the app in release mode (`scripts/build-core-xcframework.sh`, then `scripts/bundle-macos-app.sh`), as they are shipped.
2. Runs the search core's speed gate (`crates/ferrolight-core/tests/speed_gate.rs`) and crawl measurement (`crates/ferrolight-core/tests/crawl.rs`) on this Mac.
3. Writes a tree of 500,000 empty files in 50,000 folders under the temporary folder, inside a folder Spotlight skips (`*.noindex`), with names like a person's ("quarterly report 18342.pdf").
4. Runs the app with `--measure` over that tree, which indexes it from scratch, shows the panel and types into it, and reads its memory and its processor use while hidden (below).
5. Removes the tree and everything else it wrote, however it ends, except the report.

It needs no permission and asks for none. Apart from what building downloads (Rust crates, the toolchain), it makes no network request. It never reads or writes your home folder's index, your settings, your clipboard history, the keychain or what is on the clipboard: the app is given a data folder of its own inside the temporary folder, and its settings there name the tree as the only folder to index (`files.indexed_folders`).

Options:

| Option | What it does |
| --- | --- |
| `--quick` | A check that the measurement works: 20,000 files, 10 runs, 20-second idle readings, no crawl measurement. Not for publishing. |
| `--no-build` | Uses the core and the app already built. |
| `--no-core` | Skips the search core's speed gate and crawl measurement. |
| `--files N` | Files in the tree (default 500,000). The memory target is judged only with 500,000 or more. |
| `--runs N` | Times the panel is shown with the **Preview** off, each time with a **Query** typed into it, and again with it on (default 30). |
| `--idle S` | Seconds of each idle reading (default 180). |
| `--output DIR` | Where the report goes (default `macos/build/performance`). |

## Measuring on your PC

You need Windows 11 (x64 or ARM64) and, as [`windows/README.md`](../windows/README.md#build-and-test-on-a-windows-pc) lists: rustup, Visual Studio 2022 or later (or its Build Tools) with "Desktop development with C++", the .NET 11 SDK, PowerShell 7.4 or later (`pwsh`), Git, and a clone of this repository. From the repository root, in `pwsh`:

```powershell
scripts/measure-windows.ps1
```

It takes about 30 to 45 minutes, longer the first time, while it builds. Leave the PC alone while it runs, unlocked and plugged in: a click elsewhere hides Ferrolight's panel, and the run stops and says so. While the app measures, it keeps the display and the PC awake, for itself only; no power setting is changed. Quit any other copy of Ferrolight first (right-click its icon in the notification area, then "Quit Ferrolight"), so that it does not use the processor during the idle readings. Close other busy apps too.

It prints each step as it starts, in the Mac's words: every fifth time the panel is shown, then each of the two idle readings with the time it ends. During an idle reading nothing else is printed for three minutes; that is expected.

If the app is still running well past that (`scripts/run-with-watchdog.ps1` allows twice the idle readings, 15 seconds for each time the panel is shown, and 7 minutes more: about 21 minutes on a full run), the script takes it to be stuck. It writes what the app's threads were doing into `windows/build/performance/ferrolight-hang-<date>.txt`, stops the app and exits. Windows has no tool like the Mac's `sample` that records call stacks without an administrator, and a memory dump would hold what the app had in memory, so the file holds none: the last line the app printed, each thread's name, state, what it was waiting for and its processor time, and the libraries it loaded, with the user folder's path written as `~`. Send it in an issue.

When it ends it prints the path of its report, `windows/build/performance/ferrolight-performance-<date>.md`: a Markdown table of each number beside its target, headed with the PC's maker and model, processor, memory, Windows version and architecture, and the Ferrolight commit measured. Paste it under [Published results on Windows](#published-results-on-windows). It names nothing personal: no PC name, user name, domain or serial number.

What the script does, in order:

1. Removes any tree an earlier run left behind because it could not clean up (the window was closed, or the PC lost power).
2. Builds the core and the app in release mode (`scripts/build-core-windows.ps1`, then `dotnet publish`), compiled ahead of time as they ship, into `windows/build/measure-app`.
3. Runs the search core's speed gate (`crates/ferrolight-core/tests/speed_gate.rs`) and crawl measurement (`crates/ferrolight-core/tests/crawl.rs`) on this PC.
4. Writes the Mac's tree, name for name, of 500,000 empty files in 50,000 folders, in a new folder under the temporary folder, marked for Windows Search to leave alone. Microsoft Defender looks at each file as it is made, which can slow this step, but not what is measured after it; nothing about Defender is changed.
5. Runs the app with `--measure` over that tree, which indexes it from scratch, shows the panel and types into it, and reads its memory and its processor use while hidden (below).
6. Removes the tree and everything else it wrote, however it ends, except the report.

It needs no administrator and asks for nothing. Apart from what building downloads (Rust crates, the toolchain, NuGet packages), it makes no network request, and the report says how many network connections the app had open at the end: none. It never reads or writes your Ferrolight's index, settings or clipboard history, what is on the clipboard, the per-user `Run` key or your hotkey: the app is given a data folder of its own inside the temporary folder, and its settings there name the tree as the only folder to index (`files.indexed_folders`) and turn the exchange-rate download off. It adds no icon to the notification area and registers no hotkey, so a Ferrolight already running keeps its own.

Options:

| Option | What it does |
| --- | --- |
| `-Quick` | A check that the measurement works: 20,000 files, 10 runs, 20-second idle readings, no crawl measurement. Not for publishing. |
| `-NoBuild` | Uses the app already built in `windows/build/measure-app`. |
| `-NoCore` | Skips the search core's speed gate and crawl measurement. |
| `-Files N` | Files in the tree (default 500,000). The memory target is judged only with 500,000 or more. |
| `-Runs N` | Times the panel is shown, each time with a **Query** typed into it (default 30). |
| `-Idle S` | Seconds of each idle reading (default 180). |
| `-Output DIR` | Where the report goes (default `windows/build/performance`). |

There is no profile of the typing on Windows: the Mac's comes from `sample`, and Windows' own profiler needs an administrator.

## What each number means

`Ferrolight --measure` (on Windows, `Ferrolight.exe --measure`) runs inside the real app: the same panel, search model, core and icons a person uses, built in release mode. It is entered only with that argument; a normal launch never measures anything. It leaves out what a normal launch starts that does not bear on these numbers: the menu-bar item, the hotkey's registration, the watchers of the app folders and the settings file (which wait on the file system and use nothing until something changes), the clipboard history (except as described under idle) and the hourly exchange-rate check.

A person's key presses arrive through the window server, and posting key presses from a script would need the Accessibility permission. So `--measure` does what the hotkey's handler does, and hands key presses to the panel as the window server would. Each time therefore starts in the app, after the window server has delivered the hotkey or the key, which is typically well under a millisecond.

- **Search core.** The speed gate's own numbers on this Mac: one million file names in 100,000 folders and 200 apps, every **Query** in its tables, with and without as much learned as is ever kept, and after a third of the files changed. The target is met when the slowest **Query**'s median is under 10 ms, as the merge gate judges it. The slowest single run is shown beside it.
- **Hotkey to window visible.** From the moment the hotkey's handler runs until the display refreshes with the panel on it: the panel is shown, the frame with it is handed to macOS (timed after Core Animation commits it), and the time is taken at the next display refresh after that, read from a display link. Shown 30 times by default, each time after the panel was hidden. The report also gives the time to the first frame being ready, and to macOS reporting the panel visible, as cross-checks.
- **Keystroke to Results updated.** From handing a key press to the panel until the frame with the new **Results** is ready and handed to macOS: the search field takes the key, the core searches the whole index, the list is updated and drawn. This is what the 16 ms target is about: a frame ready within one frame's time is shown at the very next refresh. The time until that refresh is shown in its own row for context; it adds the wait for the display, up to one refresh (16.7 ms at 60 Hz, 8.3 ms at 120 Hz). Each run types one of eight **Queries** into the index a key at a time, such as "report", "budget plan" and "saf"; each run's first key replaces the **Query** left from the run before, as it does when a person reopens Ferrolight.
- **Keystroke to Results updated, Preview on.** The same, with the **Preview** beside the **Results**. In the same run each **Query** is typed twice in a row, with the **Preview** off and on, and which comes first alternates, so that neither gains from what the other left in memory. The top files found are first given something to show, text or a large image, as the tree's files are empty. A line under the table sets the two 95th percentiles side by side. A keystroke's frame is ready before the file has been read, so it has the name in the **Preview** but not yet what the file holds; a second line says how long drawing that takes when it arrives, on the main thread, until its own frame is ready. Types the script has no contents for, such as Office files, show only their icon and are not counted in it. Every other number is with the **Preview** off. Before 15 December 2026 each **Query** was typed once, so the numbers before and after are not exactly alike.
- **Where a keystroke's time went**, five lines under the table. The first splits each timed keystroke into four parts: the core's search for the **Query** typed, timed again with the same **Query** once the frame is on screen; the icons the list asked for as it drew its rows, timed as each was fetched (Finder's icon for the path, as a normal launch shows); resizing the window to fit its rows, timed around the resize itself less any icons fetched during it, with the share of keys that resized it; and the rest, updating and drawing the list. It gives the median of each part, and their average over the slowest 1 in 20 keys, the ones a missed 95th percentile is about. The second splits the same time at the moment the panel had handled the key (the search field took it, the core searched, the **Results** changed and the window was resized if its height changed): the time handling it, and the time after that until its frame was ready. The third compares the keys that resized the window with those that did not, from the key to its frame being ready. The last two, with the **Preview** off and on, name the slowest 1 in 20 keys themselves, slowest first: the **Query** once the key was typed, which time the panel was shown, and the key's parts, so that what the slow keys have in common can be seen.
- **Where the app's time went while typing**, a file beside the report named `ferrolight-keystroke-profile-…txt`. After the timed runs, the panel is shown and typed into for 20 s more, untimed, while macOS's `sample` tool records every thread of the app each millisecond; its call graph shows which code the keystrokes' time went to, down to the functions in SwiftUI and AppKit. It comes after the timed runs, so sampling's own cost is in none of the numbers. Paths in the home folder are written from `~`. It is not published with the report; send it along when a keystroke target is missed.
- **Latency targets** are met when 95 in 100 of the times are within the target. The median and the worst are shown too.
- **Memory.** What Activity Monitor shows in its Memory column (the physical footprint, which counts memory the app owns whether in RAM, compressed or swapped), taken once the index of the 500,000-file tree is built, the panel has been shown and searched, and again after the idle readings; the larger is reported. The report also gives the resident memory.
- **Processor use while hidden.** The processor time the whole app used, every thread, while it sat hidden for three minutes after the panel was last used, and the times it woke a processor. "None" is taken as under 0.1% of one core, which leaves room for the measurement's own timer and for the kernel's accounting. It is read twice: as the app is by default, and while watching the pasteboard as it does when a clipboard history is kept. macOS sends no notice when something is copied, so the clipboard history looks at the pasteboard's change count twice a second; the second reading shows what that costs. The measurement reads only the change count, never what is on the clipboard.
- **Processor time while hidden, by thread**, two lines under the table, one for each idle reading. Each of the app's threads is read when the reading starts and when it ends, and the line gives what each used in between, most first, to a tenth of a millisecond: by the name the thread gave itself (the core's indexer is `ferrolight-index`, the file watcher it starts is `notify-rs fsevents loop`), the main thread, unnamed threads together, and what threads that ended during the reading used. It says whose time a missed target was.

On Windows, `Ferrolight.exe --measure` takes the same numbers the same way where Windows allows, so the two platforms' results compare; where they differ is said here.

- **What runs.** The same panel, search model, core and icons a person uses, published as it ships. It leaves out the notification-area icon, the hotkey's registration, watching Start's app list (it is read once) and the settings file, the clipboard history (except as described under idle), first-run setup, start at login and the exchange-rate download. It runs beside a Ferrolight already running, with its own core and data folder.
- **Hotkey to window visible.** From the moment the hotkey's handler would run (the panel's toggle, as the hotkey's message calls it) until the desktop is next composed after the panel's first frame: the panel is shown, WinUI renders the frame with it and hands it to Windows, and the time is taken when the Desktop Window Manager next composes the screen (`DwmFlush`). As on the Mac, the time Windows takes to deliver the hotkey is not in it. The report also gives the time to the first frame ready, and to Windows reporting the window visible, as cross-checks. Before each time, outside it, the measurement moves the pointer by nothing: input from Ferrolight that no app acts on, after which Windows lets it bring its panel to the front, as it lets the app that received the hotkey.
- **Keystroke to Results updated.** From pressing the key until the frame with the new **Results** is ready, WinUI having rendered it. Unlike the Mac, the key goes through Windows' own input queue (`SendInput`), as a person's does, needing no permission, so the time includes Windows handing it to the panel; that is well under a millisecond, so Windows' times are if anything slightly stricter. Keys are sent only while the panel is in front, so none can reach another app. The time until the desktop is next composed is shown in its own row for context. The same eight **Queries** are typed, over the same tree; "saf", which finds Safari on a Mac, finds whatever the PC has.
- **Where a keystroke's time went.** As on the Mac, except there is no icons part: on Windows the icons are fetched on a thread of their own, so no key waits for one.
- **Memory.** What Task Manager's Details tab shows as "Commit size": the private memory the app has committed, whether in RAM or paged out, as the Mac's footprint counts memory wherever it is (`GetProcessMemoryInfo`). It can also count memory committed but never touched, so it reads a little higher. The private working set (Task Manager's Memory column) and the working set (shared pages included, the counterpart of the Mac's resident memory) are given under the table. GPU memory for drawing the panel is in neither platform's number.
- **Processor use while hidden.** The processor time the whole app used, every thread, over each three-minute reading, as on the Mac. Windows counts processor time in ticks of about 15.6 ms, which is fine-grained enough: 0.1% of 180 s is 180 ms, more than eleven ticks. Windows keeps no count of wakeups that can be read without an administrator, so they are not given. The second reading listens to the clipboard as the clipboard history does on Windows (`AddClipboardFormatListener`): Windows tells a listening window of each copy, so nothing looks at the clipboard meanwhile, and nothing on it is read. Each thread's share is given as on the Mac; the core's threads carry the names they were given.

## In CI

GitHub Actions runs `scripts/measure-macos.sh --quick --no-build` on its macOS runner on every change, so that the measurement cannot stop working unnoticed, and keeps the report as the `macos-performance` artifact of each run. On its Windows runners it runs `scripts/test-measure-windows.ps1`, then `scripts/measure-windows.ps1 -Quick -NoCore` on the app it published, and keeps the report as `windows-performance-x64` and `windows-performance-arm64`; on ARM64 the quick run is tried but does not fail the job, as key presses there are unreliable ([#121](https://github.com/dilipbk/searchx/issues/121)). The runners are shared virtual machines, so their numbers are not published, and a missed target there fails nothing; only a measurement that stops working does. Only the search core's speed gate is a merge gate.

## Published results on Windows

Each run on a real PC, newest first. To add one, run `scripts/measure-windows.ps1` on a clean checkout of `main` and paste the report here.

No run on a real PC yet. The first will be the project owner's x64 Windows 11 PC ([#57](https://github.com/dilipbk/searchx/issues/57)).

## Published results on macOS

Each run on a real Mac, newest first. To add one, run `scripts/measure-macos.sh` on a clean checkout of `main` and paste the report here.

### MacBook Pro, 2026-12-07

- Mac: MacBook Pro (Mac16,8), Apple M4 Pro, 24 GB, macOS 27.2 (26B5112a)
- Ferrolight: commit 3cbc3c49a899
- Measured with `scripts/measure-macos.sh`: the panel shown 30 times, 180 s for each idle reading

| What | Target | Result | Met |
| --- | --- | --- | --- |
| Search core: a Query over 1,000,000 file names | under 10 ms | slowest Query's median 1.86 ms, slowest single run 2.08 ms | yes |
| Hotkey to window visible | within 50 ms | median 41.0 ms, 95% 49.4 ms, worst 75.3 ms (30 times) | yes |
| Keystroke to Results updated (frame ready) | within 16 ms | median 15.4 ms, 95% 32.4 ms, worst 49.4 ms (199 times) | **no** |
| Keystroke to Results on screen (at the next refresh) | none; shown for context | median 27.4 ms, 95% 52.2 ms, worst 69.8 ms (199 times) | — |
| Memory with a 500,000-file index | under 150 MB | 86.2 MB with 500,000 files | yes |
| Processor use while hidden | none (under 0.1% of one core) | 0.114% of one core (205 ms in 180 s), 2.08 wakeups a second | **no** |
| Processor use while hidden, clipboard history on | none (under 0.1% of one core) | 0.076% of one core (137 ms in 180 s), 3.90 wakeups a second | yes |

- Index: 500,000 files and 50,000 folders read from scratch in 2.6 s.
- Memory in RAM (resident, shared pages included): 201.9 MB.
- Hotkey to window's first frame ready: median 30.1 ms; to macOS reporting the window visible: median 52.4 ms.
- Where a keystroke's time went, median of each part: search 2.9 ms, icons 0.0 ms (0 asked for), resizing the window 0.0 ms (on 10% of keys), the rest 12.1 ms; on average over the slowest 1 in 20 keys (10): search 2.2 ms, icons 3.3 ms (8 asked for), resizing the window 2.7 ms (on 50% of keys), the rest 29.2 ms.
- Before and after the panel handled a key, median: 8.1 ms handling it, 6.9 ms more until its frame was ready; on average over the slowest 1 in 20 keys: 13.3 ms and 24.0 ms.
- Keys that resized the window (19 of 199): median 29.3 ms, 95th percentile 49.4 ms to the frame ready; the others: median 14.9 ms, 95th percentile 30.7 ms.
- Display refresh: 120 Hz.
- Typing: as key events handed to the panel.
- Reading a real tree of 200,000 files (crawl test): 0.6 s from scratch, 0.5 s again with the tree cached, 0.06 s to load the saved index; 103 bytes a file.
- Search core's index (speed gate): 124 bytes a file.

Keystroke to **Results** still misses at the 95th percentile, 32.4 ms against 16 ms. The profile taken with this run puts about three fifths of the main thread's work for each key in SwiftUI updating, laying out and drawing the list, spread across its machinery rather than in any one place. The search is about a fifth of it, and the search field about a sixth ([#45](https://github.com/dilipbk/searchx/issues/45)). Processor use while hidden swapped which reading missed: 0.114% by default and 0.076% with clipboard history on, against 0.081% and 0.112% in the run before. So the readings vary by about 0.04% of one core from run to run, and the 0.1% line sits inside that range.

### MacBook Pro, 2026-12-07

- Mac: MacBook Pro (Mac16,8), Apple M4 Pro, 24 GB, macOS 27.2 (26B5112a)
- Ferrolight: commit ecf40edd8686
- Measured with `scripts/measure-macos.sh`: the panel shown 30 times, 180 s for each idle reading

| What | Target | Result | Met |
| --- | --- | --- | --- |
| Search core: a Query over 1,000,000 file names | under 10 ms | slowest Query's median 1.72 ms, slowest single run 1.96 ms | yes |
| Hotkey to window visible | within 50 ms | median 42.3 ms, 95% 47.0 ms, worst 83.8 ms (30 times) | yes |
| Keystroke to Results updated (frame ready) | within 16 ms | median 16.0 ms, 95% 31.8 ms, worst 61.3 ms (199 times) | **no** |
| Keystroke to Results on screen (at the next refresh) | none; shown for context | median 27.7 ms, 95% 51.2 ms, worst 83.2 ms (199 times) | — |
| Memory with a 500,000-file index | under 150 MB | 85.5 MB with 500,000 files | yes |
| Processor use while hidden | none (under 0.1% of one core) | 0.081% of one core (145 ms in 180 s), 2.08 wakeups a second | yes |
| Processor use while hidden, clipboard history on | none (under 0.1% of one core) | 0.112% of one core (202 ms in 180 s), 4.04 wakeups a second | **no** |

- Index: 500,000 files and 50,000 folders read from scratch in 2.6 s.
- Memory in RAM (resident, shared pages included): 203.5 MB.
- Hotkey to window's first frame ready: median 30.5 ms; to macOS reporting the window visible: median 56.1 ms.
- Where a keystroke's time went, median of each part: search 2.9 ms, icons 0.0 ms (0 asked for), resizing the window 0.0 ms (on 10% of keys), the rest 12.2 ms; on average over the slowest 1 in 20 keys (10): search 2.0 ms, icons 5.6 ms (8 asked for), resizing the window 1.6 ms (on 30% of keys), the rest 29.9 ms.
- Before and after the panel handled a key, median: 7.3 ms handling it, 7.3 ms more until its frame was ready; on average over the slowest 1 in 20 keys: 11.8 ms and 27.3 ms.
- Keys that resized the window (19 of 199): median 23.6 ms, 95th percentile 48.4 ms to the frame ready; the others: median 14.4 ms, 95th percentile 30.6 ms.
- Display refresh: 120 Hz.
- Typing: as key events handed to the panel.
- Reading a real tree of 200,000 files (crawl test): 0.6 s from scratch, 0.5 s again with the tree cached, 0.06 s to load the saved index; 103 bytes a file.
- Search core's index (speed gate): 124 bytes a file.

Keystroke to **Results** still misses at the 95th percentile, 31.8 ms against 16 ms. Resizing the window is not the main cause: it happens on 1 key in 10, takes 1.6 ms on average on the slowest keys, and the keys that never resized it still reach 30.6 ms at the 95th percentile. On the slowest keys, 27.3 ms comes after the key was handled, in updating and drawing the list ([#45](https://github.com/dilipbk/searchx/issues/45)). Processor use while hidden with clipboard history on missed narrowly, at 0.112%: the reading without it rose from 0.035% to 0.081% with the same 2 wakeups a second, though nothing that runs while hidden changed between the two commits.

### MacBook Pro, 2026-12-04

- Mac: MacBook Pro (Mac16,8), Apple M4 Pro, 24 GB, macOS 27.2 (26B5112a)
- Ferrolight: commit b1a5d319f5f1
- Measured with `scripts/measure-macos.sh`: the panel shown 30 times, 180 s for each idle reading

| What | Target | Result | Met |
| --- | --- | --- | --- |
| Search core: a Query over 1,000,000 file names | under 10 ms | slowest Query's median 1.95 ms, slowest single run 4.08 ms | yes |
| Hotkey to window visible | within 50 ms | median 39.6 ms, 95% 45.0 ms, worst 87.9 ms (30 times) | yes |
| Keystroke to Results updated (frame ready) | within 16 ms | median 16.1 ms, 95% 34.9 ms, worst 69.4 ms (199 times) | **no** |
| Keystroke to Results on screen (at the next refresh) | none; shown for context | median 27.9 ms, 95% 53.1 ms, worst 89.5 ms (199 times) | — |
| Memory with a 500,000-file index | under 150 MB | 86.9 MB with 500,000 files | yes |
| Processor use while hidden | none (under 0.1% of one core) | 0.035% of one core (64 ms in 180 s), 2.04 wakeups a second | yes |
| Processor use while hidden, clipboard history on | none (under 0.1% of one core) | 0.072% of one core (130 ms in 180 s), 3.92 wakeups a second | yes |

- Index: 500,000 files and 50,000 folders read from scratch in 2.6 s.
- Memory in RAM (resident, shared pages included): 206.8 MB.
- Hotkey to window's first frame ready: median 28.1 ms; to macOS reporting the window visible: median 50.0 ms.
- Where a keystroke's time went, median of each part: search 2.6 ms, icons 0.0 ms (0 asked for), the rest 13.0 ms; on average over the slowest 1 in 20 keys (10): search 1.6 ms, icons 6.9 ms (8 asked for), the rest 35.0 ms.
- Display refresh: 120 Hz.
- Typing: as key events handed to the panel.
- Reading a real tree of 200,000 files (crawl test): 0.6 s from scratch, 0.5 s again with the tree cached, 0.06 s to load the saved index; 103 bytes a file.
- Search core's index (speed gate): 124 bytes a file.

Processor use while hidden now meets its target: the index is saved as soon as it is built, so its first save no longer lands in the idle reading ([#44](https://github.com/dilipbk/searchx/issues/44)). Keystroke to **Results** still misses at the 95th percentile, 34.9 ms against 16 ms. On the slowest keys most of the time is in updating and drawing the list (35.0 ms), not the search (1.6 ms) or the icons (6.9 ms) ([#45](https://github.com/dilipbk/searchx/issues/45)).

### MacBook Pro, 2026-12-04

- Mac: MacBook Pro (Mac16,8), Apple M4 Pro, 24 GB, macOS 27.2 (26B5112a)
- Ferrolight: commit 1b7896c94578
- Measured with `scripts/measure-macos.sh`: the panel shown 30 times, 180 s for each idle reading

| What | Target | Result | Met |
| --- | --- | --- | --- |
| Search core: a Query over 1,000,000 file names | under 10 ms | slowest Query's median 1.70 ms, slowest single run 1.77 ms | yes |
| Hotkey to window visible | within 50 ms | median 29.1 ms, 95% 42.5 ms, worst 79.0 ms (30 times) | yes |
| Keystroke to Results updated (frame ready) | within 16 ms | median 11.3 ms, 95% 22.3 ms, worst 31.1 ms (199 times) | **no** |
| Keystroke to Results on screen (at the next refresh) | none; shown for context | median 22.3 ms, 95% 41.2 ms, worst 49.9 ms (199 times) | — |
| Memory with a 500,000-file index | under 150 MB | 126.4 MB with 500,000 files | yes |
| Processor use while hidden | none (under 0.1% of one core) | 0.117% of one core (211 ms in 180 s), 2.06 wakeups a second | **no** |
| Processor use while hidden, clipboard history on | none (under 0.1% of one core) | 0.073% of one core (132 ms in 180 s), 3.86 wakeups a second | yes |

- Index: 500,000 files and 50,000 folders read from scratch in 2.5 s.
- Memory in RAM (resident, shared pages included): 246.8 MB.
- Hotkey to window's first frame ready: median 18.5 ms; to macOS reporting the window visible: median 41.2 ms.
- Display refresh: 120 Hz.
- Typing: as key events handed to the panel.
- Reading a real tree of 200,000 files (crawl test): 0.6 s from scratch, 0.4 s again with the tree cached, 0.06 s to load the saved index; 103 bytes a file.
- Search core's index (speed gate): 124 bytes a file.

Two targets were missed on this run, each followed in its own issue:

- Keystroke to **Results**: 95 in 100 within 22.3 ms, not 16 ms. The search itself takes under 2 ms; the rest is updating and drawing the list ([#45](https://github.com/dilipbk/searchx/issues/45)).
- Processor use while hidden: 0.117% of one core in the first reading, which most likely caught the index's first save after it was built; the second reading, with the clipboard watched as well, was 0.073% ([#44](https://github.com/dilipbk/searchx/issues/44)).
