# Making the Ferrolight download smaller: findings and plan

**Decided on 2026-12-28:** the owner approved step 1, debug symbols attached to every release, and the smaller Windows download without waiting for signing. All are in [dilipbk/searchx#251](https://github.com/dilipbk/searchx/pull/251), as a `.7z` beside the zip; the sizes it reached are under [Result](#result). The rest of this document is the analysis as it stood before.

Measured on 2026-12-28 against release v1.7.0. Sizes are decimal MB (1 MB = 1,000,000 bytes). "Download" is the published zip, "installed" the unzipped files.

## Result

Built whole by the Release workflow's dry run ([52289061602](https://github.com/dilipbk/searchx/actions/runs/52289061602)):

| | 1.7.0 | Now | Saving | Limit in CI |
|---|---|---|---|---|
| macOS, download | 8.8 MB | **6.4 MB** | −27% | 6.7 MB (6.8 MB since [#272](https://github.com/dilipbk/searchx/pull/272), Snippets, which took it from 6.64 to 6.74 MB, and 6.9 MB since [#273](https://github.com/dilipbk/searchx/pull/273), open windows, to 6.86 MB) |
| macOS, installed | 21.0 MB | **12.5 MB** | −40% | 13 MB (13.2 MB since [#266](https://github.com/dilipbk/searchx/issues/266), which took it from 12.96 to 13.06 MB, and 13.4 MB since [#272](https://github.com/dilipbk/searchx/pull/272), to 13.29 MB, and 13.7 MB since [#273](https://github.com/dilipbk/searchx/pull/273), to 13.59 MB) |
| Windows x64, download, `.7z` | 70.3 MB (zip) | **17.9 MB** | −74% | 19.5 MB |
| Windows x64, download, zip | 70.3 MB | **30.2 MB** | −57% | 32 MB |
| Windows x64, installed | 199.7 MB | **78.5 MB** | −61% | 82 MB |
| Windows arm64, download, `.7z` | 68.9 MB (zip) | **18.1 MB** | −74% | 19.5 MB |
| Windows arm64, download, zip | 68.9 MB | **29.8 MB** | −57% | 32 MB |
| Windows arm64, installed | 208.0 MB | **86.3 MB** | −59% | 90 MB |

Nothing a person can see or do is lost, no platform loses support and no technology changes.

The `.7z` is made without 7-Zip's ARM64 filter, which an older File Explorer may not know (2.2 MB larger on arm64), and with its plain x86 filter in place of the better BCJ2 (0.4 MB larger on x64). CI extracts it with the `tar.exe` Windows comes with, and compares it with the zip file for file.

The three findings that matter most:

1. **ADR 0007 is out of date.** It says the Windows App SDK's machine-learning files "cannot be trimmed today". They can. The SDK is now a list of component packages, and an app that references only `Microsoft.WindowsAppSDK.WinUI` never gets them.
2. **The Mac app has never been link-time optimised.** `Cargo.toml` asks for `lto = "thin"`, but Cargo applies it only when every crate type supports it, and `ferrolight-ffi` builds a `lib` beside its `staticlib`. `cargo build -v` shows no `-C lto` for the Mac's build. (Windows builds a `cdylib` alone, so it is optimised.) Turning it on changes little, though: at best 0.06 MB of the download, and no measurable speed.
3. **SQLite is the largest single part of the Mac's binary,** 1.7 MB of each slice, most of it features Ferrolight never uses. macOS has an SQLite of its own, but two of the clipboard history's tests fail on it.

## How it was measured

- Each variant was built on GitHub Actions (`macos-26`, `windows-2025`, `windows-11-arm`) by a temporary workflow, `.github/workflows/size-lab.yml`, in this branch's history from commit `064ab79` on; runs [52275241868](https://github.com/dilipbk/searchx/actions/runs/52275241868), [52277341835](https://github.com/dilipbk/searchx/actions/runs/52277341835), [52278383224](https://github.com/dilipbk/searchx/actions/runs/52278383224), [52280369364](https://github.com/dilipbk/searchx/actions/runs/52280369364) and [52282280201](https://github.com/dilipbk/searchx/actions/runs/52282280201). The workflow is removed again.
- Zips were made as the release makes them (`ditto`; .NET's `ZipFile`), unless said otherwise.
- Windows variants ran the app's own `--self-check` (258 checks) and its light screenshots (157), and the screenshots were compared pixel by pixel with those of today's build. Mac variants ran `--self-check`.
- Speed was measured with the repository's speed tests on one 4-core Linux machine with nothing else running. Its timings vary by about 20% between runs, so differences below that are noise. It is slower than the machine behind the 3.6 ms in the brief, so compare only within the table below.
- "Not measured" and "estimated" are said where they apply.

## Where the size is

### macOS (arm64 slice; x86_64 is alike)

| Part | MB |
|---|---|
| Symbol table and its strings, not needed to run | 2.96 |
| Rust and C code and data | 4.55 |
| – of which SQLite | 1.68 |
| – `ferrolight_answers` 0.60, `ferrolight_core` 0.40, `jiff_tzdb` (time zones) 0.24, `std` 0.23, `fend_core` 0.21, `jiff` 0.19, `ferrolight_clipboard` 0.14, `unicode_normalization` 0.12, `ferrolight_ffi` 0.11, `toml_edit` 0.11, others below 0.1 each | |
| Swift code and data | 1.66 |
| – the measuring code (`MeasurementRun`, `Measurement`) 0.19, `SearchView` 0.09, `AppController` 0.09, `SetupView` 0.08, `Core` 0.08, `SearchModel` 0.07 | |

From the linker's map, so by object file: generic code counts for the crate that uses it. Outside the binary there is only `Assets.car`, 1.51 MB, which a zip cannot compress.

**Why the zip grew from 6.5 MB (1.2.2) to 8.1 MB (1.3.0):** the new app icon. `Assets.car` did not exist in 1.2.2 and is 1.46 of the 1.66 MB added; the binary added 0.16 MB. Of its 1.51 MB, 1.24 MB is one 1,024-pixel picture stored twice (as 512 pt @2x and as 1,024 pt), drawn by `actool` from the vector icon as a fallback.

### Windows x64

| Part | Download | Installed |
|---|---|---|
| Debug files (`.pdb`) | 12.3 | 55.6 |
| AI, machine learning, search, widgets and DWrite components | 26.2 | 64.4 |
| Rest of the Windows App SDK (WinUI, input, composition) | 23.2 | 58.6 |
| Ours: `Ferrolight.exe` 13.1, `ferrolight_ffi.dll` 5.6, `Ferrolight.pri` 2.4 | 8.6 | 21.1 |

`Ferrolight.exe` by the compiler's own map: .NET's core library 3.1 MB, WinUI's C# projection 1.3, our code 1.7, .NET networking 0.8, the WinRT runtime 0.7, metadata 0.7, Windows SDK projection 0.5.

## Every option, ranked

Savings are against today's build, each on its own, so they overlap where noted. "Loses" is what a person would lose.

### Windows (x64)

| # | Option | Download | Installed | Risk | Effort | Loses |
|---|---|---|---|---|---|---|
| 1 | Reference `Microsoft.WindowsAppSDK.WinUI`, not the whole SDK | **−26.2** | **−64.4** | Low. A documented package. All 258 checks passed, screenshots the same | Two lines | Nothing |
| 2 | `.pdb` files out of the zip, kept as a CI and release artifact | **−12.3** | **−55.6** | None for the app | Small | Nothing |
| 3 | `.7z`, or an installer with the same compression (after 1 and 2: 31.9 to 17.9) | **−14.0** | 0 | Medium: a new way to install, more antivirus false alarms if unsigned | Medium (installer) | See [Compression](#compression) |
| 4 | Framework-dependent Windows App SDK (after 1 and 2: zip 8.2, installed 20.0) | −22.5 | −59.6 | High | Medium | Unzip-and-run: a new user must first run Microsoft's 125.5 MB runtime installer, so the first download is larger in all |
| 5 | WinUI's own texts in English only (170 `.mui` files) | −1.8 | −3.5 | Low | Small | Text-field menus and Narrator's names for controls in the person's language |
| 6 | Strongest zip level (`SmallestSize`) | −1.2 | 0 | None | One word | Nothing |
| 7 | Core: SQLite without unused features, rarely-run crates built for size | −0.6 | −1.2 | Low, see [speed](#speed) | Small | Nothing |
| 8 | Leave out `.winmd`, WebView2 and background-service files | −1.4 | −3.9 | Medium: checks passed, but Microsoft does not say they are optional | Small | Nothing found |
| 9 | `UseSystemResourceKeys` and no stack-trace names | −0.4 | −1.0 | Low | Small | Readable error text in logs |
| 10 | `OptimizationPreference=Size` | −0.2 | −2.1 | Low; key-press speed not measured | One line | Perhaps some speed |
| 11 | `InvariantGlobalization` | −0.1 | −0.3 | High | One line | Dates and numbers in the person's format |
| 12 | Leave out every file not loaded in the test runs | −3.6 | −10.1 | **Rejected: the app crashes at start** (0xC000027B) | | |

### macOS

| # | Option | Download | Installed | Risk | Effort | Loses |
|---|---|---|---|---|---|---|
| 1 | Strip symbols (`strip -rSTx`) before signing | **−0.92** | **−5.60** | Low | Small | Nothing. Names in crash reports need the kept symbols |
| 2 | macOS's own SQLite in place of the bundled one | −1.89 (−0.81 after 3) | −3.60 (−1.43 after 3) | **Medium: two clipboard tests fail**, see [below](#macoss-own-sqlite) | Medium | Nothing seen, but Apple chooses the version |
| 3 | Core: bundled SQLite without unused features, and rarely-run crates built for size | **about −1.1** | **about −2.0** | Low, see [speed](#speed) | Small | Nothing |
| 4 | Separate downloads for Apple silicon and Intel (after 1, 3, 6 and 7: 6.39 to 3.73 and 3.95) | −2.4 to −2.7 | −5.4 to −5.8 | Medium | Medium | One download that suits every Mac; "Check for updates" and the notes must say which |
| 5 | A disk image with LZMA (stripped: 7.86 to 6.42) | −1.4 | 0 | Low | Medium | Double-click to unzip: a disk image is mounted, dragged from and ejected |
| 6 | `-no_exported_symbols` (stripped: 7.86 to 7.65) | −0.20 | −0.65 | Low; an app needs no exports | One line | Nothing |
| 7 | Icon compiled with `--optimization space` | −0.19 | −0.19 | Low: the icon pictures CI draws, 16 to 512 px in light appearance, were identical | One line | Nothing |
| 8 | Swift `-Osize` (stripped: 7.86 to 7.68) | −0.17 | −0.54 | Medium: key presses already miss their target ([#180](https://github.com/dilipbk/searchx/issues/180)) | One line | Perhaps some speed |
| 9 | Real link-time optimisation, fat | −0.06 | −0.28 | Low | One line | Nothing. Longer builds. Thin makes the app 0.06 MB larger |
| 10 | Whole core at `opt-level = "s"` | −0.49 | +0.27 | Slower, see [speed](#speed) | One line | Speed |

Option 3 is worked out: the combined build less the savings of 1, 6 and 7, each measured alone.

No supported way was found to leave out the icon's duplicate pictures: `--standalone-icon-behavior none` and the undocumented `--enable-icon-stack-fallback-generation=disabled` changed nothing with the runner's Xcode, and [others found no way either](https://developer.apple.com/forums/thread/840968).

## The questions in the brief

### 1. macOS

- **Stripping** saves 5.6 MB installed and 0.9 MB of the download. It must come **before** `codesign`: after it, `codesign --verify` failed until the app was signed again. The stripped app passes its self-check.
- `strip -x`, which keeps Swift's symbols, saves 0.12 MB less of the download. There is no reason to prefer it.
- Shares by crate and module are in the table above: 73% Rust and C, 27% Swift.

### 2. Windows

- **Debug files** are used only to read a crash, so they belong beside the release and not in it. A plain CI artifact expires (90 days by default), so the release workflow should keep them for as long as the release: attach `Ferrolight-<version>-Windows-<arch>-symbols.zip`, or accept the limit. The same goes for the Mac's symbols.
- **The AI files:** the package [`Microsoft.WindowsAppSDK`](https://www.nuget.org/packages/Microsoft.WindowsAppSDK/2.7.0) 2.7.0 is only a list of ten components. `Microsoft.WindowsAppSDK.WinUI` depends on Base, Foundation, InteractiveExperiences and WebView2, and on none of AI, ML, Search, Widgets or DWrite. The self-contained build copies files per referenced component (`Microsoft.WindowsAppSDK.SelfContained.targets`). No DLL left in the app imports any of those removed. The app loaded the same files in both builds. Another project reports a similar saving, [about 157 to 100 MB](https://github.com/stavrosgiannis/Wireless-Battery-Monitor-Widget/pull/53).
- **Framework-dependent:** see option 4. Microsoft's own [comparison](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/deploy-overview) lists extra installation steps and the risk that another app's uninstall removes the runtime.
- **.NET size options** save little (options 9 to 11), as the code is already trimmed.

### 3. Rust core

Linux `cdylib`, stripped, as the quickest like-for-like comparison:

| Setting | MB | Gzipped |
|---|---|---|
| Today | 6.02 | 2.68 |
| Fat LTO | 5.78 | 2.61 |
| `panic = "abort"` | 5.64 | 2.51 |
| SQLite without unused features | 5.33 | 2.32 |
| – and SQLite at `s` | 4.74 | 2.03 |
| – **and rarely-run crates at `s`** (recommended) | **4.52** | **1.95** |
| – and answers and `fend` at `s` | 4.26 | 1.83 |
| Everything at `s` | 4.47 | 1.94 |
| Everything at `z` | 4.43 | 1.89 |

The Windows DLL with the recommended settings: x64 5.63 to 4.47 MB, arm64 to 4.07 MB, and the clipboard history's tests pass on both, on macOS and on Linux.

- **`panic = "abort"` is rejected.** Every exported function runs inside `guard`, which catches a panic and returns an empty answer (`crates/ferrolight-ffi/src/lib.rs`). With `abort` a bug that now gives no **Results** for one **Query** would close the app.
- **Unused SQLite features:** full-text search 3 and 5, R-tree, JSON, extended statistics and loadable extensions. `libsqlite3-sys` turns most of them on, the clipboard history uses none, and `LIBSQLITE3_FLAGS` turns them off.
- **Data tables are small:** time zones 0.24 MB a slice, currency names under 0.04 MB of source.
- **Rarely-run crates** are `libsqlite3-sys`, `notify`, `jiff`, `jiff-core`, `toml_edit`, `toml_parser` and our settings, updates and JSON crates.

#### Speed

Slowest median **Query** in the speed gate (limit 10 ms), each number one run:

| Setting | ms |
|---|---|
| Today | 5.1, 5.8, 5.1, 4.8, 5.9 |
| **Recommended** | 5.4, 5.1, 6.1 |
| Recommended with fat LTO | 5.5, 5.4, 5.0 |
| Everything at `s` | 6.1, 6.1 |
| No LTO, thin, fat (separate session) | 4.3–4.8, 4.2–4.8, 4.0–4.9 |

The recommended settings are within the noise for search, **Instant Answers** and the clipboard history. Everything at `s` is not: the largest image takes 69 ms to read in place of 40 (limit 100), the largest text 3.0 ms in place of 1.4, and the slowest **Instant Answer** about 28% longer. So encryption, answers and search keep full optimisation.

#### macOS's own SQLite

It would make the Mac download 5.58 MB and the app 11.1 MB installed, and that build passed its self-check. But 2 of the 6 tests in `crates/ferrolight-clipboard/tests/encryption.rs` failed on it: opening with the wrong key, or a damaged history, must change nothing on disk, and macOS's SQLite rewrites the `-shm` and `-wal` files beside the database. The database file itself was not changed. The likely cause is that Apple's build keeps those files after closing, where the bundled one deletes them; that was not looked into further. For 0.8 MB it is not worth a second SQLite whose behaviour changes with the macOS version.

### 4. Compression

| Format | macOS (stripped only) | Windows (options 1 and 2) |
|---|---|---|
| Zip as today | 7.86 | 31.9 |
| Zip, strongest | 7.83 | 30.7 (.NET), 29.8 (7-Zip) |
| LZMA: disk image, `.7z` | 6.42 | 17.9 |

- **macOS:** the gain is 1.4 MB, for a clumsier install. Not worth it alone; a disk image fits better with the signed 2.0.
- **Windows:** the gain is large. File Explorer on Windows 11 22H2 and later [can open `.7z`](https://www.techspot.com/news/100663-windows-11-extends-support-archive-formats-thanks-open.html) once updated (KB5031455 brought it), but it is less familiar than a zip. An installer gives the same size (estimated, not built), a Start menu entry and an uninstaller. ADR 0007 left one for later, with signing.

### 5. Other launchers

| App | Download | Installed | Source |
|---|---|---|---|
| Everything 1.4.1 (Windows, x64) | 1.9 | 3.3 | Measured, vendor's zip |
| Alfred 6.0.6 (macOS) | 5.2 | not measured | Measured, vendor's disk image |
| **Ferrolight macOS, recommended** | **6.4** | **12.5** | Measured |
| Ferrolight macOS 1.7.0 | 8.8 | 21.0 | Measured |
| Listary (Windows) | 12.9 | not measured | Measured, vendor's installer |
| LaunchBar 6.24 (macOS) | 15.0 | not measured | Measured, vendor's disk image |
| **Ferrolight Windows, recommended** | **about 30** | **about 78.5** | Added up |
| PowerToys Command Palette 0.93 (Windows, WinUI 3, ahead of time) | not published alone | 53.6 | [Microsoft](https://devblogs.microsoft.com/commandline/powertoys-0-93-is-here-faster-command-palette-new-dashboard-ux-and-more/) |
| Ferrolight Windows 1.7.0 | 70.3 | 199.7 | Measured |
| Flow Launcher (Windows) | 97.1 (installer) | 196.5 (portable zip) | [Vendor's site](https://www.flowlauncher.com/) |
| Raycast 2.18.1 (macOS, Apple silicon) | 170.3 | 292.4 | Measured, vendor's disk image |

Flow Launcher's second number is its portable zip, not an unzipped size. Command Palette is the fairest comparison for Windows, as it is built the same way.

## Recommendation

**Step 1, now, in one pull request.** No loss, no change of technology.

- Windows: options 1, 2, 6 and 7.
- macOS: options 1, 3, 6 and 7.
- Correct ADR 0007's line about files that "cannot be trimmed today", and its "about 75 MB".
- A size limit in CI: the build fails when a zip or the unzipped app passes the limits at the top, so growth is a decision and not a surprise. Raising a limit is a one-line change that a reviewer sees.

**Step 2, with signing ([#39](https://github.com/dilipbk/searchx/issues/39)).** A Windows installer with LZMA (about 18 MB) and, if wanted, a Mac disk image. This needs an ADR.

**Not recommended:** framework-dependent Windows App SDK, `panic = "abort"`, `InvariantGlobalization`, size optimisation of the whole core, Swift `-Osize` while [#180](https://github.com/dilipbk/searchx/issues/180) is open, macOS's own SQLite, separate Mac downloads (2.7 MB is not worth a choice people can get wrong), and removing undocumented Windows App SDK files.

## Decisions by the owner

1. **Step 1 as a whole:** go ahead.
2. **Debug symbols:** attached to each release for good.
3. **A smaller Windows download:** now, without waiting for signing. Of the two forms, the `.7z` was built: an installer would be no smaller, and an unsigned one is likelier to be taken for malware.

## Not verified

- Key-press speed of the smaller builds on real Macs and PCs. Only the core was timed, on Linux.
- WinUI features the self-check does not reach, such as touch, in the build without the other components. Nothing in the app calls those components.
- Opening the `.7z` in File Explorer itself, by hand, on Windows 11 22H2. CI uses Windows' `tar.exe`, on newer builds of Windows.
