# Linux internals for a third-party Rust Spotlight-style launcher (state as of 2026-12-02)

Reading notes for the report writer:

- "Spec" = freedesktop/Wayland/kernel specified behaviour. "Compositor-specific" = depends on Mutter (GNOME), KWin (KDE Plasma), wlroots (Sway etc.), Hyprland, COSMIC (cosmic-comp/Smithay), niri.
- Protocol support tables come from the wayland.app protocol explorer as fetched on 2026-12-02. The compositor versions it listed were: Mutter 51, KWin 6.7, Sway 1.11, Hyprland 0.57.2, COSMIC 1.11.0, niri 26.04, labwc 0.20.2, river 0.5.0, Wayfire 0.9.0, Weston 15.0.1, Mir 2.26. The page does not define its symbols; "x" is read as "not implemented" and a number as the implemented interface version.
- Items marked **[first-hand]** were measured by me in this research session (no URL). Items marked **[uncited background]** are from my prior knowledge and were not confirmed against a source in this session — treat as leads, not facts.
- Wayland support moves fast: anything dated before 2026 is flagged with its date where known.

---

## 1. Application discovery: Desktop Entry spec, search paths (Flatpak/Snap/AppImage), icons, launching correctly, Rust crates

### Takeaway
App discovery on Linux is fully specified and file-based: parse `*.desktop` files in `applications/` under every `$XDG_DATA_DIRS` component (plus Flatpak/Snap export dirs, which distros normally add to `XDG_DATA_DIRS` but sometimes do not), apply `Hidden`/`NoDisplay`/`OnlyShowIn`/`NotShowIn`/`TryExec` filtering, and resolve icons via the Icon Theme spec with mandatory `hicolor` fallback. Launching "correctly" means more than `exec`: expand Exec field codes, honour `DBusActivatable`, pass an `xdg-activation` token, and ideally place the process in an `app-*.scope`/`.service` systemd unit.

### Cited Findings

**Desktop Entry Specification (spec'd)**
- Current spec version is 1.5 (published 2020-04-27). — [Desktop Entry Spec](http://specifications.freedesktop.org/desktop-entry/latest-single/)
- Recognized keys include `Type` (Application/Link/Directory), `Name` (required), `GenericName`, `NoDisplay`, `Comment`, `Icon`, `Hidden`, `OnlyShowIn`, `NotShowIn`, `DBusActivatable`, `TryExec`, `Exec`, `Path`, `Terminal`, `Actions`, `MimeType`, `Categories`, `Implements`, `Keywords`, `StartupNotify`, `StartupWMClass`, `URL`, `PrefersNonDefaultGPU`, `SingleMainWindow`. — [Desktop Entry Spec](http://specifications.freedesktop.org/desktop-entry/latest-single/)
- `NoDisplay` = entry exists but is kept out of menus (used for MIME handlers); `Hidden` = treat as deleted for that user; `TryExec` = executable checked to decide whether the app is installed (entry may be ignored if missing); `Keywords` = extra localized search terms. — [Desktop Entry Spec](http://specifications.freedesktop.org/desktop-entry/latest-single/)
- `OnlyShowIn`/`NotShowIn` are matched against `XDG_CURRENT_DESKTOP`, a colon-separated list checked in order; if `OnlyShowIn` is present the default is not to show. — [Desktop Entry Spec](http://specifications.freedesktop.org/desktop-entry/latest-single/)
- Exec field codes: `%f` (single file), `%F` (file list), `%u` (single URL), `%U` (URL list), `%i` (expands to `--icon <Icon>`), `%c` (translated name), `%k` (desktop file location); deprecated and to be ignored/removed: `%d %D %n %N %v %m`; `%%` is a literal percent. A command line may contain at most one of `%f %u %F %U`. — [Desktop Entry Spec](http://specifications.freedesktop.org/desktop-entry/latest-single/)
- Exec quoting: arguments with reserved characters are double-quoted; inside quotes, `"`, backtick, `$` and `\` are backslash-escaped; field codes must not appear inside quoted arguments; because string-escaping is applied first, a literal backslash in a quoted argument needs four backslashes in the file. — [Desktop Entry Spec](http://specifications.freedesktop.org/desktop-entry/latest-single/)
- Localized keys (`Name[lang_COUNTRY@MODIFIER]`) are matched against `LC_MESSAGES` in the order `lang_COUNTRY@MODIFIER`, `lang_COUNTRY`, `lang@MODIFIER`, `lang`, then the unlocalized key; the encoding part is ignored. — [Desktop Entry Spec](http://specifications.freedesktop.org/desktop-entry/latest-single/)
- Desktop file ID: path relative to the `$XDG_DATA_DIRS` component, strip `applications/`, replace `/` with `-` (`/usr/share/applications/foo/bar.desktop` → `foo-bar.desktop`). On duplicate IDs the first match in `$XDG_DATA_DIRS` order wins (this is how user overrides in `~/.local/share/applications` work). — [Desktop Entry Spec](http://specifications.freedesktop.org/desktop-entry/latest-single/)
- Actions: listed in `Actions=`; each has a `[Desktop Action <id>]` group with `Name` (required), `Icon` (optional), `Exec` (required unless the main entry is DBusActivatable). — [Desktop Entry Spec](http://specifications.freedesktop.org/desktop-entry/latest-single/)
- D-Bus activation: `org.freedesktop.Application` has `Activate(a{sv} platform_data)`, `Open(as uris, a{sv})`, `ActivateAction(s name, av parameter, a{sv})`. `platform_data` may carry `desktop-startup-id` (X11 startup notification) and `activation-token` (= `XDG_ACTIVATION_TOKEN`, Wayland). Bus name = desktop file name without `.desktop`; object path = name with dots→slashes, leading slash, dashes→underscores. — [Desktop Entry Spec](http://specifications.freedesktop.org/desktop-entry/latest-single/)

**Search paths incl. Flatpak / Snap / AppImage**
- Flatpak exports desktop files to `applications/` under `$HOME/.local/share/flatpak/exports/share` (user installs) or `/var/lib/flatpak/exports/share` (system installs); host software only sees a Flatpak app's desktop file if Flatpak exported it; distributions normally add these paths to the host `XDG_DATA_DIRS`. — [Flatpak Requirements & Conventions](https://docs.flatpak.org/en/latest/conventions.html)
- That path injection is not reliable in practice: a Launchpad bug documents the Ubuntu Flatpak package overwriting an existing `XDG_DATA_DIRS`, which broke Snap icons in Wayland sessions; Snap's entries rely on `/var/lib/snapd/desktop` being appended to `XDG_DATA_DIRS`. — [Launchpad bug 1801814](https://bugs.launchpad.net/ubuntu/+source/flatpak/+bug/1801814)
- Guix has a bug where GNOME did not recognise the Flatpak applications path. — [Guix issue 56567](https://issues.guix.gnu.org/56567)
- AppImages have no standard install step: the AppImageLauncher README states desktop integration cannot be provided by AppImages themselves; `appimaged` (oldest solution) is a background daemon scanning predefined dirs such as `~/Downloads` and `~/.bin`; AppImageLauncher integrates AppImages into the app menu on first run. — [AppImageLauncher README](https://launchpad.net/appimagelauncher/2.x/v2.1.4/+download/AppImageLauncher_v2.1.4_README.md)
- Gear Lever is a GTK tool (Flatpak ID `it.mijorus.gearlever`) that adds local AppImages to the applications menu. — [Gear Lever repo](https://github.com/mijorus/gearlever)

**Icon Theme Specification (spec'd)**
- Spec version 0.13 (2013-07-02). Base dirs searched in order: `$HOME/.icons`, `$XDG_DATA_DIRS/icons`, `/usr/share/pixmaps`. — [Icon Theme Spec](https://specifications.freedesktop.org/icon-theme/latest/)
- `index.theme`: `[Icon Theme]` with `Name`, `Comment`, `Directories`, `Inherits`, optional `ScaledDirectories`; per-directory `Size` (required), `Scale` (default 1), `Context`, `Type` (`Fixed`/`Scalable`/`Threshold`, default Threshold), `MinSize`/`MaxSize`, `Threshold` (default 2). — [Icon Theme Spec](https://specifications.freedesktop.org/icon-theme/latest/)
- Formats: PNG (recommended), XPM (legacy), SVG (optional support). — [Icon Theme Spec](https://specifications.freedesktop.org/icon-theme/latest/)
- Lookup algorithm: `FindIcon` searches the user theme, recursively its parents, then `hicolor`, then `LookupFallbackIcon` (unthemed icons directly in base dirs). `LookupIcon` first tries an exact size match (`DirectoryMatchesSize`, scale must match) then the closest (`DirectorySizeDistance`). `hicolor` must exist and must always be searched last. — [Icon Theme Spec](https://specifications.freedesktop.org/icon-theme/latest/)
- The spec's only caching rule: re-check the top-level icon dir mtime unless checked within the last 5 seconds. — [Icon Theme Spec](https://specifications.freedesktop.org/icon-theme/latest/)
- The `Icon` key of a desktop entry is either an icon name (themed lookup) or an absolute path. — [Desktop Entry Spec](http://specifications.freedesktop.org/desktop-entry/latest-single/)

**Launching correctly**
- systemd's desktop-environment guidance: launch apps as `app[-<launcher>]-<ApplicationID>[@<RANDOM>].service` or `app[-<launcher>]-<ApplicationID>-<RANDOM>.scope` (RANDOM mandatory for scopes); `.service` is encouraged; place units in `app.slice` (vs `session.slice` for the shell and `background.slice`); if no application ID exists, derive one (e.g. from `basename(argv[0])`) that contains no `-`. Purpose: per-app cgroups for resource control/OOM prioritisation. — [systemd: Desktop Environment Integration](https://systemd.io/DESKTOP_ENVIRONMENTS/)
- `xdg-activation-v1` flow: the launcher calls `get_activation_token`, optionally `set_serial` (seat + serial of the triggering input event; "some compositors refuse activation without a valid, recent serial"), `set_app_id`, `set_surface`, then `commit`; the compositor returns the token in `done`. The token is handed to the child via the `XDG_ACTIVATION_TOKEN` env var (child should unset it) or via `activation-token` in `org.freedesktop.Application` platform data; the child calls `activate(token, surface)`. The compositor may ignore invalid tokens or decline. — [wayland.app xdg-activation-v1](https://wayland.app/protocols/xdg-activation-v1)
- xdg-activation-v1 is implemented by Mutter 51, KWin 6.7, Sway 1.11, Hyprland 0.57.2, COSMIC 1.11.0, niri 26.04, labwc, river, Wayfire, Mir; not by Weston, Cage, GameScope, Treeland. — [wayland.app xdg-activation-v1](https://wayland.app/protocols/xdg-activation-v1)
- `Terminal=true`: the spec only says "whether the program runs in a terminal window" and does not define which terminal; `xdg-terminal-exec` is a shell implementation of the *proposed* Default Terminal Execution Specification (candidates = desktop entries with the `TerminalEmulator` category, per-desktop preference lists in XDG config dirs); the spec is still a proposal in the freedesktop terminal-wg. — [xdg-terminal-exec(1)](https://man.archlinux.org/man/xdg-terminal-exec.1.en); [xdg list 2018 thread](https://lists.freedesktop.org/archives/xdg/2018-August/014073.html)
- pop-launcher models "launch" as a `DesktopEntry {path, gpu_preference}` response so the *frontend* does the spawn (with `GpuPreference` `Default`/`NonDefault`, mapping to `PrefersNonDefaultGPU`). — [pop-os/launcher](https://github.com/pop-os/launcher)

**Rust crates**
- `freedesktop-desktop-entry` (pop-os, MPL-2.0, 0.7.x line) parses Desktop Entry files; it is a parser, not an icon resolver. — [pop-os/freedesktop-desktop-entry](https://github.com/pop-os/freedesktop-desktop-entry); [docs.rs](https://docs.rs/crate/freedesktop-desktop-entry/latest)
- `linicon` (2.0.0): icon lookup for FreeDesktop systems. — [docs.rs linicon](https://docs.rs/crate/linicon/2.0.0)
- `freedesktop` / `freedesktop-icon` (0.0.3): newer crates advertising a cached current icon theme (`LazyLock`) and lazy loading of inherited themes; self-described, no benchmarks. — [docs.rs freedesktop](https://docs.rs/crate/freedesktop/0.0.3); [docs.rs freedesktop-icon](https://docs.rs/crate/freedesktop-icon/latest)
- `freedesktop_entry_parser` and `freedesktop-file-parser` (0.3.1, depends on `freedesktop-icons` 0.4.0) are alternative parsers. — [lib.rs freedesktop_entry_parser](https://lib.rs/crates/freedesktop_entry_parser); [docs.rs freedesktop-file-parser](https://docs.rs/crate/freedesktop-file-parser/0.3.1/source/Cargo.lock)
- `ashpd` (0.13.10) wraps XDG portals including `global_shortcuts`. — [docs.rs ashpd](https://docs.rs/crate/ashpd/latest/source/src/desktop/global_shortcuts.rs)

### Inferences
- A launcher should scan `XDG_DATA_DIRS` **and** unconditionally add `/var/lib/flatpak/exports/share`, `~/.local/share/flatpak/exports/share`, `/var/lib/snapd/desktop` and `~/.local/share` if missing, because distro env setup for these is demonstrably fragile (Launchpad 1801814, Guix 56567).
- Dedup by desktop file ID with first-in-`XDG_DATA_DIRS`-wins is required to honour user overrides and `Hidden=true` tombstones.
- Because the icon spec has no mandated on-disk index, a launcher needs its own icon-path cache keyed by (theme, name, size, scale) and invalidated by theme-dir mtime.
- For focus handoff on Wayland, the launcher must request the activation token while its own surface still has focus and with the serial of the Enter/click event, then put it in the child's environment or D-Bus platform data.
- Watching the `applications/` dirs with inotify is cheap (a handful of directories) and avoids stale app lists after installs.

### Gaps
- **[uncited background]** GTK ships `icon-theme.cache` (mmap-able hash generated by `gtk-update-icon-cache`) and KDE has its own icon cache; the icon spec page fetched does not mention these. Not confirmed against a source.
- **[uncited background]** `gio launch` / `gtk-launch` / `GDesktopAppInfo` and KDE `KIO::ApplicationLauncherJob` are the reference launch implementations; `gtk-launch` takes a desktop file ID. Not sourced this session.
- No benchmarks found comparing Rust icon-lookup crates; no confirmation of where Gear Lever/appimaged write `.desktop` files (probably `~/.local/share/applications`, unverified).
- Could not fetch the Arch Wiki (bot protection), so Arch's "Desktop entries" page was not consulted.
- Did not verify how `gio`/GLib (2.84+) and KDE choose a terminal for `Terminal=true` today.

---

## 2. Existing file indexers: LocalSearch/TinySPARQL, Baloo, Recoll, plocate/mlocate, FSearch

### Takeaway
There is no single cross-desktop file index: GNOME has LocalSearch (SPARQL over D-Bus, home-recursive only from GNOME 50), KDE has Baloo (LMDB + inotify, long history of CPU/RAM/index-size complaints), plocate is fast but only as fresh as the last `updatedb` run, Recoll is full-text/Xapian and opt-in, and FSearch is a standalone GUI. A cross-distro launcher cannot depend on any of them being present, populated or fresh.

### Cited Findings

**GNOME LocalSearch / TinySPARQL**
- In July 2024 the Tracker SPARQL library was renamed TinySPARQL and Tracker Miners was renamed LocalSearch. — [Wikipedia: TinySPARQL](https://en.wikipedia.org/wiki/TinySPARQL)
- The rename added new D-Bus names (`LocalSearch3`) while keeping the old ones for compatibility. — [localsearch MR 540](https://gitlab.gnome.org/GNOME/localsearch/-/merge_requests/540)
- The LocalSearch SPARQL endpoint is at D-Bus name `org.freedesktop.LocalSearch3`, accessed with the TinySPARQL library. — [LocalSearch endpoint docs](https://localsearch-ac0dff.pages.gitlab.gnome.org/endpoint.html)
- CLI: `tinysparql query` takes a D-Bus service with `-b`; `localsearch info <file>` prints stored metadata; files are modelled as `nfo:FileDataObject`. — [tinysparql-query(1)](https://man.archlinux.org/man/tinysparql-query.1.en); [localsearch-info(1)](https://man.archlinux.org/man/localsearch-info.1.en)
- Coverage before GNOME 50: "Nautilus and GNOME Shell only have a fast index for XDG folders in a recursive manner"; other locations fall back to in-place crawling. For GNOME 50 (LocalSearch 3.11) the proposal is to index the home directory recursively by default (MR 630) and optionally store removable-device indexes on the device (MR 629, off by default). Posted by Carlos Garnacho on 2025-10-19. — [GNOME Discourse: A more comprehensive LocalSearch index for GNOME 50](https://discourse.gnome.org/t/a-more-comprehensive-localsearch-index-for-gnome-50/32030)
- Configuration is via gsettings schema `org.freedesktop.Tracker3.Miner.Files`, keys `index-single-directories` and `index-recursive-directories`; `localsearch reset --filesystem` wipes the index; `localsearch status --follow` and `localsearch status --stat FileDataObject` report progress/counts. — [GNOME Discourse thread](https://discourse.gnome.org/t/a-more-comprehensive-localsearch-index-for-gnome-50/32030)
- Exclusions/limits in the same post: git repositories are ignored; directories containing `.nomedia` are ignored; fstab mountpoints are not recursed into; content is indexed only for a few selected plain-text extensions; extraction runs in separate extractor processes with a "dead man switch" that kills the extractor if one file takes > 5 s, records the in-progress file as a symlink in `/tmp`, and marks it bad after a crash; removable-media entries expire after 3 days. — [GNOME Discourse thread](https://discourse.gnome.org/t/a-more-comprehensive-localsearch-index-for-gnome-50/32030)
- The author gave no performance numbers and explicitly asked testers for ballpark reports. — [GNOME Discourse thread](https://discourse.gnome.org/t/a-more-comprehensive-localsearch-index-for-gnome-50/32030)
- Distro lag: Ubuntu 25.04 shipped tinysparql 3.8 (GNOME 47) because LocalSearch 3.9 (GNOME 48) switched to ffmpeg/libav. — [Launchpad list archive](https://archive.lists.launchpad.net/debcrafters-packages/msg04620.html)

**KDE Baloo**
- KDE's architecture page: Baloo is now only a file indexer, focused on small memory footprint and fast searching; the `baloo_file` daemon uses KFileMetaData for metadata/text, inotify for change tracking, and indexes in two phases (phase 1: filename, fast mimetype, mtime; phase 2: content). — [KDE Community Wiki: Baloo/Architecture](https://community.kde.org/Baloo/Architecture)
- Index lives under `~/.local/share/baloo/`; CLI tools are `baloosearch6` and `balooctl6` (`purge` deletes the index). — [ArchWiki: Baloo](https://wiki.archlinux.org/title/Baloo)
- Baloo's file watcher can hit the inotify watch limit, after which changes are ignored; the fix is raising `fs.inotify.max_user_watches`. — [ArchWiki: Baloo](https://wiki.archlinux.org/title/Baloo); [Baloo kinotify.cpp](https://lxr.kde.org/source/frameworks/baloo/src/file/kinotify.cpp?v=kf5-qt5)
- A Baloo D-Bus KRunner runner exists in plasma-workspace (`runners/baloo/org.kde.krunner1.xml`). — [KDE LXR](https://lxr.kde.org/source/plasma/plasma-workspace/runners/baloo/org.kde.krunner1.xml)
- Complaints (open/confirmed bugs across KF5/KF6): "baloo_file_extractor high CPU usage, baloo stops indexing" (KF 6.3, 5 GB index on btrfs); "Baloo File Extractor uses 25-40% CPU and 3 GB of RAM while indexing an HDD"; "Baloo_file use 100% cpu and 4Gb of RAM for Checking for unindexed files"; "Defaulting to 'scan file content' causes huge CPU load and index filesize" (CONFIRMED); "Regressions in baloo in kf6 cause it to hog the machine". — [KDE bug 488645](https://bugs.kde.org/show_bug.cgi?id=488645); [bug 500665](https://bugs.kde.org/show_bug.cgi?id=500665); [bug 428416](https://bugs.kde.org/show_bug.cgi?id=428416); [bug 502086](https://bugs.kde.org/show_bug.cgi?id=502086); [bug 487916](https://bugs.kde.org/show_bug.cgi?id=487916)
- Index-size reports range from ~8 GiB to ~45 GiB; one user saw an 18.75 GiB file with 948 MiB actually used. — [KDE Discuss: Baloo huge index file](https://discuss.kde.org/t/baloo-huge-index-file/32102/)
- LMDB `MDB_BAD_TXN` errors indicate index corruption; remedy is purge + reindex. — [KDE bug 406868](https://bugs.kde.org/show_bug.cgi?id=406868)
- A 2018 KDE list thread states Baloo's LMDB + inotify design does not work on NFS (old; forum-level statement). — [plasma-devel 2018-07](https://mail.kde.org/pipermail/plasma-devel/2018-July/087451.html)

**plocate / mlocate**
- plocate is a `locate(1)` based on posting lists: an inverted index over trigrams, so a query intersects a few posting lists instead of scanning every path; nearly all I/O is asynchronous via io_uring when available (Linux 5.1+), which "reduces the impact of seek latency on systems without SSDs". — [plocate.sesse.net](https://plocate.sesse.net/)
- Author's numbers on one host with ~27 million files: `mlocate.db` 1.1 GB vs `plocate.db` 466 MB; query `movit-fosdem-talk` took 20.118 s with mlocate vs 0.008 s with plocate (hardware unspecified). — [plocate.sesse.net](https://plocate.sesse.net/)
- Results are per-user visibility-filtered (a user sees a file only if `find(1)` would list it). — [plocate.sesse.net](https://plocate.sesse.net/)
- Page lists current version 1.1.25, last updated 2026-09-06; companion tools `updatedb(8)`, `plocate-build(8)`, `updatedb.conf(5)`. — [plocate.sesse.net](https://plocate.sesse.net/)

**Recoll**
- Recoll is a full-text desktop search tool built on the Xapian library, mostly desktop-independent, designed not to require a permanent daemon; on Linux it can use inotify. — [Wikipedia: Recoll](https://en.wikipedia.org/wiki/Recoll); [recoll.org](https://www.recoll.org/)
- `recollindex -m` runs as a real-time monitoring daemon (fam/gamin/inotify, depending on build); this mode must be enabled at build time. — [recollindex(1)](https://man.archlinux.org/man/recollindex.1.en)
- Recoll ships a GNOME Shell Search Provider (GSSP 1.1.0 released 2024 because 1.0.0 stopped working with newer GNOME). — [recoll.org](https://www.recoll.org/); [Recoll user manual](https://www.recoll.org/usermanual/usermanual.html)

**FSearch**
- FSearch is a file-name search utility written in C on GTK3 (requires GTK 3.24), inspired by Everything, with as-you-type results and include/exclude folder configuration. — [cboxdoerfer/fsearch](https://github.com/cboxdoerfer/fsearch)
- Listed limitation: sorting many results by Type is slow because that field is not indexed. — [cboxdoerfer/fsearch](https://github.com/cboxdoerfer/fsearch)

**Other Everything-style attempts**
- `gosearch`: uses fanotify directory-entry events (create/delete/move) to keep a file index up to date in real time; notes fanotify only reports the parent directory, so the index must be a tree. — [ozeidan/gosearch](https://github.com/ozeidan/gosearch/)
- `EverythingX`: uses fanotify on Linux, daemon requires root (kernel 5.9+), plus an occasional full rescan to catch misses. — [pkg.go.dev everythingx](https://pkg.go.dev/github.com/AlanKK/everythingx)

### Inferences
- A launcher can *optionally* federate to LocalSearch (D-Bus SPARQL) and Baloo (`baloosearch6`/runner) for content search, but must own a filename index itself: coverage before GNOME 50 was XDG folders only, Baloo is frequently disabled by users because of the bug history above, and neither exists on wlroots/Hyprland/COSMIC setups by default.
- plocate's design (trigram posting lists, compact on-disk index, ms queries over tens of millions of paths) is the best-documented model for a launcher's own filename index; its weakness is purely freshness (batch `updatedb`).
- LocalSearch's per-file extractor watchdog (5 s kill, crash blacklist) is a good pattern to copy if the launcher ever extracts content or generates previews.

### Gaps
- No published indexing-time/DB-size/memory numbers for LocalSearch (the maintainer explicitly declined to give any).
- Whether GNOME 50/51 actually shipped home-recursive indexing by default was not confirmed (only the October 2025 proposal was found).
- **[uncited background]** FSearch keeps its index in RAM, rebuilds by rescanning on start/interval, and (in stable releases) has no inotify/fanotify live monitoring — the README fetched does not state this either way.
- **[uncited background]** LocalSearch uses inotify per directory via GLib monitors; not confirmed this session.
- `baloosearch6` output format and Baloo's D-Bus API were not verified; `recollq` not verified.
- mlocate/plocate default `updatedb` schedule (typically a daily systemd timer) and `PRUNEPATHS`/`PRUNEFS` defaults not sourced.

---

## 3. Why there is no MFT shortcut; fast initial crawl and staying in sync (getdents64, ignore/jwalk, io_uring, inotify, fanotify, btrfs/ZFS, eBPF) — with numbers

### Takeaway
Linux has no filesystem-independent, unprivileged "enumerate every file + change journal" facility: the initial index must be built by walking directories, and the only whole-filesystem change feed (fanotify `FAN_MARK_FILESYSTEM` with FID reporting) needs `CAP_SYS_ADMIN`; unprivileged code is limited to per-directory inotify/fanotify inode marks. The good news is that a parallel walk is fast: ~1M entries enumerate in ~0.2–0.5 s warm and ~0.5–1.5 s cold on ext4 in my measurements, with `stat` of every file being the dominant cost (2–6 s single-threaded, ~0.7–2 s with 4 threads).

### Cited Findings

**inotify (spec'd kernel behaviour)**
- "Inotify monitoring of directories is not recursive": every subdirectory needs its own watch. — [inotify(7)](https://man7.org/linux/man-pages/man7/inotify.7.html)
- Limits in `/proc/sys/fs/inotify/`: `max_user_watches` (per real UID), `max_user_instances`, `max_queued_events`; on queue overflow events are dropped and `IN_Q_OVERFLOW` (wd = -1) is delivered — apps should rebuild their cache. — [inotify(7)](https://man7.org/linux/man-pages/man7/inotify.7.html)
- Caveats: no information about which user/process caused the event; no events for mmap/msync/munmap access; no events for remote changes on network filesystems; pseudo-filesystems not monitorable; rename pairs (`IN_MOVED_FROM`/`IN_MOVED_TO` share a cookie) are not atomic and may be non-consecutive; the app must maintain its own wd→path map. — [inotify(7)](https://man7.org/linux/man-pages/man7/inotify.7.html)
- Default `max_user_watches` was 8192 from 2005 until Waiman Long's late-2020 patch, which sets it to use up to 1% of addressable memory, clamped to [8192, 1048576]; the author estimated ~1680 bytes of kernel memory per watch on x86-64 (inotify mark + pinned inode), and noted watches also pin inodes in cache. — [LKML patch v1](https://lore.kernel.org/lkml/20201026204418.23197-1-longman@redhat.com/); [linux-fsdevel patch](https://lore.kernel.org/linux-fsdevel/20201029154535.2074-1-longman@redhat.com/); [Amir Goldstein reply](https://lore.kernel.org/lkml/CAOQ4uxiejMYqFXUSU8YSsvtAADwHWTGdhT80-51yFjJGSR3bTw@mail.gmail.com/)
- **[first-hand]** On this session's machine (Linux 6.18, 15 GiB RAM) the defaults were `fs.inotify.max_user_watches=128408`, `max_user_instances=128`, `max_queued_events=16384`; `fs.fanotify.max_user_marks=136856`, `max_user_groups=128`, `max_queued_events=16384`. So a typical 16 GB desktop gets ~128k watches by default — enough for ~128k directories, not for every directory on a large disk.

**fanotify (spec'd kernel behaviour)**
- fanotify can mark an inode (file/dir), a mount, or an entire filesystem; directory inode marks are not recursive. — [fanotify(7)](https://man7.org/linux/man-pages/man7/fanotify.7.html)
- `FAN_MARK_FILESYSTEM` exists since Linux 4.20 and requires `CAP_SYS_ADMIN`; `FAN_MARK_MOUNT` also requires `CAP_SYS_ADMIN` and cannot be used with events that need file handles (e.g. `FAN_CREATE`, `FAN_ATTRIB`). — [fanotify_mark(2)](https://man7.org/linux/man-pages/man2/fanotify_mark.2.html)
- Directory-entry events `FAN_CREATE`, `FAN_DELETE`, `FAN_MOVED_FROM`, `FAN_MOVED_TO`, `FAN_ATTRIB`, `FAN_DELETE_SELF`, `FAN_MOVE_SELF` exist since Linux 5.1 and require a group that identifies objects by file handle; `FAN_RENAME` since 5.17 (backported to 5.15.154, 5.10.220). — [fanotify_mark(2)](https://man7.org/linux/man-pages/man2/fanotify_mark.2.html)
- Flag versions: `FAN_REPORT_FID` 5.1; `FAN_REPORT_DIR_FID` and `FAN_REPORT_NAME` 5.9 (`FAN_REPORT_DFID_NAME` = both); `FAN_REPORT_TARGET_FID` 5.17; `FAN_REPORT_PIDFD` 5.15; `FAN_REPORT_FD_ERROR` 6.13; `FAN_REPORT_MNT` 6.14 (with `FAN_MARK_MNTNS`, 6.14, for mount-namespace events). — [fanotify_init(2)](https://man7.org/linux/man-pages/man2/fanotify_init.2.html); [fanotify_mark(2)](https://man7.org/linux/man-pages/man2/fanotify_mark.2.html)
- **Unprivileged mode (since Linux 5.13, also 5.10.220):** `fanotify_init()` works without `CAP_SYS_ADMIN` but (a) no `FAN_UNLIMITED_QUEUE`/`FAN_UNLIMITED_MARKS`, (b) only `FAN_CLASS_NOTIF` (no permission events), (c) must use file-handle reporting (`FAN_REPORT_FID` family), (d) **can only mark inodes — `FAN_MARK_MOUNT` and `FAN_MARK_FILESYSTEM` are refused**, (e) PIDs of other processes are withheld. — [fanotify_init(2)](https://man7.org/linux/man-pages/man2/fanotify_init.2.html); [linux-man patch thread](https://lore.kernel.org/linux-man/20210318160817.3586288-2-amir73il@gmail.com/)
- Limits: before 5.13 hardcoded 16384 queued events, 128 groups/user, 8192 marks/group; since 5.13 configurable per-UID via `/proc/sys/fs/fanotify/{max_queued_events,max_user_groups,max_user_marks}`; overflow yields `FAN_Q_OVERFLOW`. — [fanotify(7)](https://man7.org/linux/man-pages/man7/fanotify.7.html)
- Filesystem caveats for FID groups: `ENODEV` when the filesystem reports a zero fsid (example: FUSE); `EXDEV` on btrfs subvolumes whose fsid differs from the root superblock (and since 6.8 for marks spanning subvolumes); `EOPNOTSUPP` if the filesystem cannot encode file handles. — [fanotify_mark(2)](https://man7.org/linux/man-pages/man2/fanotify_mark.2.html)
- `FAN_MARK_EVICTABLE` (5.19): inode marks that do not pin the inode in cache (mark is lost on eviction). `FAN_EVENT_ON_CHILD` covers only immediate children; "to watch a full tree, mark the mount or filesystem instead". — [fanotify_mark(2)](https://man7.org/linux/man-pages/man2/fanotify_mark.2.html)
- Other limits: no events for mmap/msync/munmap, none for remote network-FS changes, and events are missed for objects accessed through a second bind-mount path (for mount marks). — [fanotify(7)](https://man7.org/linux/man-pages/man7/fanotify.7.html)
- Historical context: a 2012–2013 LKML thread "Better support for (desktop) file search / indexing applications" already complained that inotify needs a watch per directory and fanotify was root-only. — [LKML thread](https://lore.kernel.org/lkml/201211011355.54347.Martin@lichtvoll.de/T/)

**Filesystem-specific change tracking**
- `btrfs subvolume find-new <subvol> <gen>` lists files modified since a generation number (store the last generation and feed it back), but "does not detect all types of changes, for example deleted files", and only reports blocks related to file data. — [Gentoo Wiki: Btrfs/snapshots](https://wiki.gentoo.org/wiki/Btrfs/snapshots); [linux-btrfs "btrfs subvolume diff" thread](https://lore.kernel.org/all/20150423045311.GB20088@merlins.org/T/)
- `zfs diff` reports differences between ZFS snapshots (`-F` adds file type); it needs snapshots and can be computationally heavy/slow. — [zfs-diff(8)](https://manpages.debian.org/trixie-backports/zfsutils-linux/zfs-diff.8.en.html); [FreeBSD-stable list, Feb 2025](https://lists.freebsd.org/archives/freebsd-stable/2025-February/002713.html)

**io_uring for directory walking**
- `IORING_OP_GETDENTS` has been proposed repeatedly (Lennert Buytenhek 2021, Stefan Roesch v7 Dec 2021, Dominique Martinet "take 2" Apr 2023, Hao Xu Aug 2023 — the last marked Superseded in patchwork); no evidence found that any version was merged. — [LWN 846633](https://lwn.net/Articles/846633/); [Martinet series](https://lore.kernel.org/r/20230422-uring-getdents-v2-0-2db1e37dc55e@codewreck.org/); [Hao Xu patch (Superseded)](https://patchwork.kernel.org/project/f2fs/patch/20230825135431.1317785-30-hao.xu@linux.dev)
- A blog benchmark of 100,000 files on NVMe/ext4 with a Rust `ls` clone found parallel `stat` (crossbeam threads) 2.4x faster on the stat phase / 1.6x total vs single-threaded, while batched io_uring `statx` was no faster on a warm cache ("cache hits are already fast"); names-only `getdents()` enumeration is the floor. — [nazquadri.dev: Why ls -l is slow](https://nazquadri.dev/blog/the-layer-below/inodes)

**Published crawl numbers**
- `fd` README: home folder with ~750,000 subdirectories and ~4 million files, warm cache, hyperfine: `fd -u '[0-9]\.jpg$' ~` 854.8 ms ± 10 ms vs `find -iname` 11.226 s and `find -iregex` 19.922 s (≈13x / 23x); fd credits the `ignore` and `regex` crates; hardware not stated; cold-cache results "show the same trends". — [sharkdp/fd](https://github.com/sharkdp/fd)
- `jwalk` benchmarks (walk of the Linux source tree on a Late-2015 iMac — macOS, old hardware): unsorted 8 threads jwalk 54.6 ms vs `ignore` 70.8 ms; sorted+metadata 8 threads jwalk 87.0 ms vs `ignore` 122.1 ms; single-thread `walkdir` 134 ms unsorted / 310 ms sorted+metadata. jwalk parallelises at the directory level with rayon and claims "about 4x walkdir speed for sorted results with metadata". — [jwalk benchmarks.md](https://github.com/Byron/jwalk/blob/main/benches/benchmarks.md); [Byron/jwalk](https://github.com/Byron/jwalk)

**[first-hand] 1M-file crawl measurement (this session, 2026-12-02)**
- Setup: 1,000,000 empty files in 10,000 leaf directories (100 files each; 1,010,101 entries total, 3 levels deep), ext4 on a virtio block device inside a Firecracker VM, 4 vCPUs (Intel Xeon @ 2.30 GHz), 15 GiB RAM, Linux 6.18; cold = after `sync; echo 3 > /proc/sys/vm/drop_caches`. Rust 1.97 release build, crates `walkdir 2.5.1`, `ignore 0.4.35` (parallel walker, filters off), `jwalk 0.9.0`. Creating the tree took 7.5 s.

| Tool | Names only, cold | Names only, warm | + `stat` each entry, cold | + `stat`, warm |
|---|---|---|---|---|
| GNU `find` (1 thread) | 1.51 s | 0.54 s | 6.38 s | 2.46 s |
| Python `os.scandir` (1 thread) | – | 0.41 s | – | – |
| `walkdir` (1 thread) | 1.15 s | 0.31–0.33 s | 5.85 s | 2.31–2.38 s |
| `ignore` parallel (4 threads) | 0.53 s | 0.21–0.23 s | 2.15 s | 0.72–0.78 s |
| `jwalk` (4 threads) | 0.54 s | 0.23–0.24 s | 5.03 s* | 2.09–2.41 s* |

  \* In my harness the jwalk `metadata()` call ran on the single consumer thread, so those two cells measure parallel readdir + serial stat, not jwalk's best case; `ignore` ran the stat inside its worker callbacks.
- Derived per-entry costs: ≈0.2–0.3 µs/entry warm for names (4 threads); ≈2.3 µs per `stat` warm single-threaded; cold stat ≈5–6 µs/entry single-threaded on this storage.
- Caveats: not bare-metal NVMe and not btrfs; freshly created, uniformly shaped tree of empty files is a best case for inode locality (cold numbers on an aged filesystem will be worse); d_type from `getdents64` let the walkers avoid stat in the names-only columns.

### Inferences
- "Why no MFT trick": NTFS exposes one global table plus the USN journal to (elevated) user space; Linux's VFS spans many filesystems (ext4, btrfs, XFS, bcachefs, ZFS, FUSE, NFS) with no common enumerate-all-inodes or persistent-change-journal API, so the portable path is `getdents64` + optional `statx`. (Inference from the kernel API surface documented above; no single source states this.)
- Because names-only enumeration is 5–10x cheaper than names+stat, a launcher should index names (and d_type) first to become useful within ~1 s per million files, then backfill size/mtime lazily or in a low-priority parallel pass.
- Staying in sync, in descending order of fidelity: (1) optional privileged helper (system service with `CAP_SYS_ADMIN`) using fanotify `FAN_MARK_FILESYSTEM | FAN_REPORT_DFID_NAME` per filesystem — one mark per filesystem, handles renames with `FAN_RENAME` on ≥5.17, but must special-case btrfs subvolumes (`EXDEV`) and FUSE (`ENODEV`); (2) unprivileged inotify (or fanotify inode marks) on a bounded set of "hot" directories within the ~128k default watch budget; (3) periodic parallel re-crawl using directory mtime to skip unchanged directories; always re-crawl on `IN_Q_OVERFLOW`/`FAN_Q_OVERFLOW`.
- Unprivileged fanotify (5.13+) gives no scaling advantage over inotify for this use case (inode marks only); its benefits are file-handle identities and `FAN_MARK_EVICTABLE`.
- btrfs `find-new` and `zfs diff` are not viable as primary sync mechanisms: both are filesystem-specific, `find-new` misses deletions, `zfs diff` requires snapshots (and typically privileges).
- io_uring is not a win for warm-cache metadata walks today (no merged getdents op; statx batching showed no gain in the one benchmark found); thread-pool parallelism is the practical approach.

### Gaps
- No public benchmark was found that matches the requested scenario exactly (≈1M files, ext4 vs btrfs, bare-metal NVMe, cold vs warm, `ignore`/`jwalk`/io_uring). My measurement above is on virtualised storage with ext4 only; btrfs was not measured.
- eBPF-based change tracking (e.g. tracing VFS hooks, LSM/fentry programs) — no reliable source found this session; it would also need `CAP_BPF`/root, so it does not solve the unprivileged problem. **[uncited background]**
- bcachefs change-tracking features: nothing found.
- Whether any 2025–2026 kernel relaxed the `CAP_SYS_ADMIN` requirement for filesystem/mount marks (e.g. via user-namespace-owned filesystems) was not confirmed; the man pages fetched still state the requirement.
- Exact kernel release in which the inotify default-limit patch landed (commonly cited as 5.11) was not confirmed from a primary changelog.
- btrfs `send`/generation-based incremental enumeration via the tree-search ioctl (requires privileges) not researched.

---

## 4. Desktop search integration points: GNOME Shell SearchProvider2, KRunner D-Bus runners, COSMIC pop-launcher plugins, settings search

### Takeaway
Each desktop exposes a different plug-in surface for its *own* search UI — GNOME Shell's `org.gnome.Shell.SearchProvider2` (D-Bus, max 3 results per app in the overview), KRunner's `org.kde.krunner1` D-Bus runners, and pop-launcher's JSON-lines-over-stdio plugins on COSMIC/Pop — and a third-party launcher can both *provide* results to them and *consume* some of the same providers.

### Cited Findings

**GNOME Shell search providers**
- Interface `org.gnome.Shell.SearchProvider2`: `GetInitialResultSet(as terms) → as`, `GetSubsearchResultSet(as previous, as terms) → as`, `GetResultMetas(as ids) → aa{sv}`, `ActivateResult(s id, as terms, u timestamp)`, `LaunchSearch(as terms, u timestamp)`. — [GNOME Developer: Search provider tutorial](https://developer.gnome.org/documentation/tutorials/search-provider.html)
- Result meta keys: `id`, `name`, `icon`, `gicon`, `icon-data`, optional `description`, optional `clipboardText`. — [GNOME Developer: Search provider tutorial](https://developer.gnome.org/documentation/tutorials/search-provider.html)
- Registration: an ini file in `$(datadir)/gnome-shell/search-providers/` with keys `DesktopId`, `BusName`, `ObjectPath`, `Version`; the app should be D-Bus activatable and start in service mode without opening a window. — [GNOME Developer: Search provider tutorial](https://developer.gnome.org/documentation/tutorials/search-provider.html)
- The overview shows a maximum of three results per application. — [GNOME Developer: Search provider tutorial](https://developer.gnome.org/documentation/tutorials/search-provider.html)
- A forum statement surfaced in search (exact origin page not verified — it appeared in results alongside this KDE Discuss thread and GNOME Discourse posts): "third party launchers are not really supported in GNOME Shell… the closest you can get is using some Shell extensions", and that a dock-like app "would probably be implemented as a Shell Extension". Treat as opinion, not project policy. — [KDE Discuss: How do I write a dock app which works on Wayland?](https://discuss.kde.org/t/how-do-i-write-a-dock-app-which-works-on-wayland/44641)

**KRunner**
- D-Bus runners implement `org.kde.krunner1` (methods include `Match`, `Actions`, `Run`; `Teardown` and `Config` were added in Frameworks 5.86); the canonical XML is `frameworks/krunner/src/data/org.kde.krunner1.xml`. — [KDE LXR org.kde.krunner1.xml](https://lxr.kde.org/source/frameworks/krunner/src/data/org.kde.krunner1.xml); [dbusrunner.cpp](https://lxr.kde.org/source/frameworks/krunner/src/dbusrunner.cpp)
- Metadata `.desktop` keys: `X-Plasma-API=DBus` (or `DBus2`, which enables lifecycle method calls), `X-Plasma-DBusRunner-Service` (required; may end in `*` for multiple services), `X-Plasma-DBusRunner-Path` (defaults to `/runner`), `X-Plasma-Request-Actions-Once=true`, `X-Plasma-Runner-Min-Letter-Count`, `X-Plasma-Runner-Match-Regex`, `X-Plasma-Runner-Syntaxes`. — [KDE Developer: KRunner metadata format](https://develop.kde.org/docs/plasma/krunner/metadata)
- C++ runners: match categories `ExactMatch`/`PossibleMatch`/`InformationalMatch`, relevance float 0.0–1.0; runners are usable by "any application using the KRunner library", e.g. the default Application Launcher (Kickoff). — [KDE Developer: KRunner](https://develop.kde.org/docs/plasma/krunner/)
- A Rust crate `krunner` (0.1.1) exists for writing D-Bus runners. — [docs.rs krunner](https://docs.rs/crate/krunner/latest/source/src/sync.rs)

**COSMIC / pop-launcher**
- pop-launcher is a Rust, IPC-based launcher *service*: the frontend spawns `pop-launcher` and exchanges one JSON message per line over stdin/stdout; plugins are separate processes started on demand, and a crashing plugin does not take down the launcher. — [pop-os/launcher](https://github.com/pop-os/launcher)
- Frontend→service `Request`: `Activate(u32)`, `ActivateContext{id,context}`, `Complete(u32)`, `Context(u32)`, `Exit`, `Interrupt`, `Quit(u32)`, `Search(String)`. Plugin→service `PluginResponse`: `Append(PluginSearchResult)`, `Clear`, `Close`, `Context{id,options}`, `DesktopEntry{path,gpu_preference}`, `Fill(String)`, `Finished`. Service→frontend `Response`: `Close`, `Context`, `DesktopEntry`, `Update(Vec<SearchResult>)`, `Fill`. — [pop-os/launcher](https://github.com/pop-os/launcher)
- Plugin dirs: `~/.local/share/pop-launcher/plugins/{plugin}/`, `/etc/pop-launcher/plugins/{plugin}/`, `/usr/lib/pop-launcher/plugins/{plugin}/`; each has a `plugin.ron` (`name`, `description`, `bin.path`, `icon`, optional `query` block with `regex`, `isolate`, `persistent`, `no_sort`, `history`). — [pop-os/launcher](https://github.com/pop-os/launcher)
- Bundled plugins (from the justfile): `calc`, `desktop_entries`, `files`, `find`, `pop_shell`, `pulse`, `recent`, `scripts`, `terminal`, `web`. Known frontends: pop-shell, cosmic-launcher, onagre. — [pop-os/launcher](https://github.com/pop-os/launcher)
- `IconSource` is `{"Name": …}` (themed name or path) or `{"Mime": …}` (MIME type for file icons). — [pop-os/launcher](https://github.com/pop-os/launcher)
- cosmic-launcher is a "Layer Shell frontend for pop-launcher"; its toplevel (window-switching) plugin currently uses a COSMIC-defined protocol and says it will move to wlr-foreign-toplevel-management "when it is ready". — [cosmic-launcher README](https://github.com/pop-os/cosmic-launcher/blob/master/README.md)

**Settings search**
- KDE: System Settings modules (KCMs) can be searched and opened from KRunner; the runner lives in the systemsettings source (`runner/systemsettingsrunner.cpp`); known rough edges include not finding a KCM by a word in its parent group (bug 433566) and ranking of a KCM over the actual action (bug 474981). — [KDE UserBase: Plasma Search](https://userbase.kde.org/System_Settings/Plasma_Search); [systemsettingsrunner.cpp](https://sources.debian.org/src/systemsettings/4%3A6.6.3-1/runner/systemsettingsrunner.cpp); [bug 433566](https://bugs.kde.org/show_bug.cgi?id=433566)

### Inferences
- Shipping a SearchProvider2 ini + D-Bus service and a KRunner D-Bus runner `.desktop` lets the launcher's index (files, clipboard, snippets) appear inside GNOME's overview and KRunner — a cheap way to be useful on GNOME where a floating overlay is hardest.
- pop-launcher's process-per-plugin, line-delimited JSON design is a proven Rust reference for a crash-isolated plugin protocol; a compatible adapter would let the new launcher reuse existing pop-launcher plugins.
- Settings panels can be enumerated portably through desktop entries: KCMs and GNOME Settings panels are installed as `.desktop` files (many `NoDisplay=true`), so a launcher that indexes NoDisplay entries with `X-KDE-*`/Settings categories gets "settings search" without desktop-specific APIs — unverified, see Gaps.

### Gaps
- Exact signature of `org.kde.krunner1.Match` (commonly `Match(s query) → a(sssida{sv})`) and the property keys (`urls`, `category`, `subtext`, `icon-data`, `actions`, `multiline`) were not confirmed from the XML this session. **[uncited background]**
- Install directory for D-Bus runner metadata (commonly `share/krunner/dbusplugins/`) not confirmed. **[uncited background]**
- GNOME Settings search: nothing found on gnome-control-center's search provider or how panels are exposed (panel `.desktop` files `gnome-*-panel.desktop`, launch via `gnome-control-center <panel>`). **[uncited background]** `kcmshell6 <kcm>` likewise unverified.
- Whether a third-party app may *call* other apps' SearchProvider2 services (it is plain session D-Bus, so technically yes outside a sandbox) was not confirmed by a source.
- `cosmic_toplevel` plugin name and how Super is wired to cosmic-launcher in cosmic-comp were not confirmed.

---

## 5. Wayland constraints and solutions (global hotkeys, overlay windows, clipboard monitoring, activation, paste simulation, window lists)

### Takeaway
On Wayland every launcher superpower is either a privileged protocol or a portal, and support splits three ways: wlroots/Hyprland/niri/COSMIC implement layer-shell, data-control, virtual-keyboard and foreign-toplevel; KDE implements layer-shell and `ext-data-control-v1` plus the GlobalShortcuts portal but not virtual-keyboard; GNOME implements none of the privileged Wayland protocols (only portals + xdg-activation), so on GNOME a launcher needs a normal xdg-toplevel window, the GlobalShortcuts portal (GNOME 48+) or a user-configured keybinding, and a GNOME Shell extension for clipboard history.

### Cited Findings

**Protocol support matrix (wayland.app, fetched 2026-12-02; number = implemented version, x = not implemented)**

| Protocol | Mutter 51 | KWin 6.7 | Sway 1.11 | Hyprland 0.57.2 | COSMIC 1.11.0 | niri 26.04 | labwc 0.20.2 | river 0.5.0 | Wayfire 0.9.0 |
|---|---|---|---|---|---|---|---|---|---|
| wlr-layer-shell-unstable-v1 | x | 5 | 4 | 5 | 5 | 5 | 4 | 4 | 4 |
| ext-data-control-v1 | x | 1 | 1 | 1 | 1 | 1 | 1 | 1 | x |
| wlr-data-control-unstable-v1 | x | x | 2 | 2 | 2 | 2 | 2 | 2 | 2 |
| virtual-keyboard-unstable-v1 | x | x | 1 | 1 | 1 | 1 | 1 | 1 | 1 |
| ext-foreign-toplevel-list-v1 | x | x | 1 | 1 | 1 | 1 | 1 | 1 | x |
| xdg-activation-v1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 | 1 |

  — [wlr-layer-shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1); [ext-data-control-v1](https://wayland.app/protocols/ext-data-control-v1); [wlr-data-control](https://wayland.app/protocols/wlr-data-control-unstable-v1); [virtual-keyboard](https://wayland.app/protocols/virtual-keyboard-unstable-v1); [ext-foreign-toplevel-list-v1](https://wayland.app/protocols/ext-foreign-toplevel-list-v1); [xdg-activation-v1](https://wayland.app/protocols/xdg-activation-v1)

**Global hotkeys**
- Portal `org.freedesktop.portal.GlobalShortcuts` (interface version 2): `CreateSession`, `BindShortcuts(session, shortcuts, parent_window, options)` (only one bind attempt per session; "will typically result in the portal presenting a dialog"), `ListShortcuts`, `ConfigureShortcuts` (added in v2); signals `Activated`, `Deactivated`, `ShortcutsChanged`. Each shortcut has an id + `description` (required) + `preferred_trigger` (optional, a *suggestion* in the shortcuts XDG spec syntax); the response carries a human-readable `trigger_description`. `Activated`/`Deactivated` options may include an `activation_token` usable to activate a window. — [XDG Desktop Portal: GlobalShortcuts](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html)
- GNOME: GNOME 48 release notes state apps can "register system-wide global shortcuts" via the portal and call it fully supported; xdg-desktop-portal-gnome 49.beta lists further Global Shortcuts improvements. — [GNOME 48 developer notes](https://release.gnome.org/48/developers/); [xdg-desktop-portal-gnome 49.beta tag](https://salsa.debian.org/gnome-team/xdg-desktop-portal-gnome/-/tags/49.beta)
- KDE: `BindShortcuts` is handled by xdg-desktop-portal-kde (bug about BindShortcuts issues, resolved); the global shortcut daemon is `kglobalacceld` (`plasma-kglobalaccel.service`). — [KDE bug 498575](https://bugs.kde.org/show_bug.cgi?id=498575); [Gentoo: kglobalacceld](https://packages.gentoo.org/packages/kde-plasma/kglobalacceld)
- Hyprland: xdg-desktop-portal-hyprland 1.0.0 added GlobalShortcuts portal support (since Hyprland 0.24.1); the user still binds a key to the app-registered shortcut via the `global` dispatcher — legacy hyprlang `bind = SUPERSHIFT, A, global, coolApp:myToggle`, and since Hyprland 0.55 (hyprlang deprecated in favour of Lua) `hl.bind("SUPER + SHIFT + A", hl.dsp.global("coolApp:myToggle"))`; `hyprctl globalshortcuts` lists registered ids; works only with XDPH. — [xdph releases](https://www.github.com/hyprwm/xdg-desktop-portal-hyprland/releases?page=2); [Hyprland wiki: global binds](https://wiki.hypr.land/configuring/core/binds/globals/)
- COSMIC: a COSMIC Epoch discussion posted 2026-03-15 states "COSMIC doesn't yet support the XDG GlobalShortcuts portal"; the workaround is a COSMIC custom keybinding that `Spawn(...)`s a command. No System76 reply in the thread (latest reply 2026-06-24). — [cosmic-epoch discussion 3333](https://github.com/pop-os/cosmic-epoch/discussions/3333)
- A third-party Python client (updated August 2026) claims the portal works on "KDE Plasma 6+, GNOME 48+, Hyprland, etc." — [python-global-shortcut-portal](https://codeberg.org/marvin1099/python-global-shortcut-portal)
- Universal fallback used by existing launchers: let the compositor/DE own the key and run a CLI/IPC toggle. Albert's docs say Wayland hotkey adoption "is still in its infancy" and tell users to bind `albert toggle` in their DE (GNOME does not invoke a shell for bindings, so wrap in `sh -c`), or send `["toggle"]` to `~/.cache/albert/ipc_socket`. — [Albert FAQ](https://albertlauncher.github.io/gettingstarted/faq)

**Overlay / positioning (layer-shell)**
- wlr-layer-shell layers: background(0), bottom(1), top(2), overlay(3); anchors are a bitfield (top/bottom/left/right); `set_exclusive_zone`; `keyboard_interactivity` = none(0, default) / exclusive(1) / on_demand(2, since v4); `set_layer` since v2; `set_exclusive_edge` since v5. — [wayland.app wlr-layer-shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1)
- gtk4-layer-shell README: supported on wlroots compositors, Smithay compositors (COSMIC), Mir (some need `--add-wayland-extension zwlr_layer_shell_v1`), and KDE Plasma on Wayland; **unsupported: GNOME on Wayland and any X11 desktop**; if linking libwayland, it must be linked after gtk4-layer-shell; Rust bindings are the `gtk4-layer-shell` crate. — [wmww/gtk4-layer-shell](https://github.com/wmww/gtk4-layer-shell)
- Mutter has an open request "implement layer_shell protocol" (issue 973); a Mutter maintainer indicated GNOME Shell's own panel would use a private protocol rather than layer-shell. — [mutter issue 973](https://gitlab.gnome.org/GNOME/mutter/-/issues/973)
- Real-world consequence: Rofi 2.0 crashes on Debian 13 / GNOME Shell 48 Wayland "due to missing layer shell support". — [rofi discussion 2230](https://github-users.yhajoa.workers.dev/davatorium/rofi/discussions/2230)
- `ext-layer-shell` exists only as a draft MR in wayland-protocols (MR 28). — [wayland-protocols MR 28](https://gitlab.freedesktop.org/wayland/wayland-protocols/-/merge_requests/28)
- On GNOME there is no Wayland or GTK4 API to centre a window or keep it above others; a GNOME developer suggests a Shell extension that moves the window when it appears and sets the "above" flag. — [GNOME Discourse: GTK4 always on top and centered](https://discourse.gnome.org/t/gtk4-set-window-always-on-top-and-on-center-of-current-monitor/9068/4); [GNOME Discourse: always on top programmatically](https://discourse.gnome.org/t/any-way-to-set-window-always-on-top-programmatically/31579)
- Mutter has a long-standing request for a Wayland window-positioning extension (issue 316). — [mutter issue 316](https://gitlab.gnome.org/GNOME/mutter/-/issues/316)
- Layer-shell positions via anchors + margins, not absolute pixel coordinates (KDE's layer-shell-qt likewise). — [Latte Dock issue 95](https://invent.kde.org/plasma/latte-dock/-/issues/95)
- Rust/toolkit status: winit has an open feature request for wlr-layer-shell (issue 2582); `layershellev` (0.13.5, Feb 2025) provides a winit-like event loop for layer-shell; `tauri-plugin-widgets` uses gtk-layer-shell behind a feature flag and falls back to an ordinary frameless window on failure. — [winit issue 2582](https://github.com/rust-windowing/winit/issues/2582); [lib.rs layershellev](https://lib.rs/crates/layershellev); [tauri-plugin-widgets source](https://docs.rs/crate/tauri-plugin-widgets/0.5.0/source/src/linux/mod.rs)

**Clipboard monitoring**
- `ext-data-control-v1` "allows a privileged client to control data devices" (act as clipboard manager): `ext_data_control_manager_v1.get_data_device(seat)`; device events `data_offer`, `selection`, `primary_selection`, `finished`; requests `set_selection`, `set_primary_selection`; offers list MIME types and `receive(mime, fd)`. Staging protocol. — [wayland.app ext-data-control-v1](https://wayland.app/protocols/ext-data-control-v1); [wayland-protocols MR 336](https://gitlab.freedesktop.org/wayland/wayland-protocols/-/merge_requests/336)
- `wlr-data-control-unstable-v1` is marked "deprecated and not intended for production use" in favour of ext-data-control-v1; primary selection arrived in its v2. — [wayland.app wlr-data-control](https://wayland.app/protocols/wlr-data-control-unstable-v1)
- KDE: KWin supports `ext_data_control_manager_v1` and **dropped the older wlr version in Plasma 6.5**, which broke CopyQ, `wl-paste --watch`, wl-clipboard-rs and RustDesk until they bound the new global. — [KDE bug 510176 (CopyQ)](https://bugs.kde.org/show_bug.cgi?id=510176); [KDE bug 513822 (wl-paste --watch)](https://bugs.kde.org/show_bug.cgi?id=513822); [KDE bug 511511 (wl-clipboard-rs)](https://bugs.kde.org/show_bug.cgi?id=511511)
- GNOME: Mutter does not implement data-control (issue 524 "Support wlr-data-control"; issue 1602 "Third-party clipboard managers support on wayland", which notes that on Wayland only the focused application receives clipboard events so third-party managers only work on X11). — [mutter issue 524](https://gitlab.gnome.org/GNOME/mutter/-/issues/524); [mutter issue 1602](https://gitlab.gnome.org/GNOME/mutter/-/issues/1602)
- GNOME workaround in practice: Vicinae requires a "Vicinae GNOME extension" that exposes clipboard events (and window-management APIs) over D-Bus to the native backend. — [Vicinae docs: GNOME support](https://docs.vicinae.com/gnome-support); [extensions.gnome.org Vicinae](https://extensions.gnome.org/extension/8594/vicinae)
- Password-manager hint: the convention is a clipboard offer with MIME type `x-kde-passwordManagerHint` whose content is `secret`; introduced by KDE Klipper (which does not insert such entries into history), honoured by CopyQ, set by KeePassXC and KDE Wallet; `wl-copy` gained a `--sensitive` flag; Bitwarden has been reported as *not* setting it. — [Klipper source](https://invent.kde.org/plasma/plasma-workspace/-/blob/6f9721765017dbd4c6dba2131c544bf3552d1592/klipper/klipper.cpp); [CopyQ security docs](https://copyq-de.readthedocs.io/de/stable/security.html); [gopass issue 2611](https://www.github.com/gopasspw/gopass/issues/2611); [Bitwarden community](https://community.bitwarden.com/t/linux-prevent-passwords-from-being-stored-in-clipboard-manager-history/94231)
- Vicinae's ignore rules as a reference: skip selections carrying `x-kde-passwordManagerHint`, an internal `vicinae/concealed` offer, empty selections; stores metadata + FTS index in SQLite and payloads on disk, optionally encrypted. — [Vicinae docs: clipboard](https://docs.vicinae.com/clipboard)

**Simulating paste / synthetic input**
- `wtype` needs `virtual-keyboard-unstable-v1`, which GNOME and KDE do not implement ("Compositor does not support the virtual keyboard protocol"); KDE has open/confirmed requests to implement it (bugs 497774, 502882). — [KDE bug 497774](https://bugs.kde.org/show_bug.cgi?id=497774); [KDE bug 502882](https://bugs.kde.org/show_bug.cgi?id=502882); [KeePass: Auto-Type on Wayland](https://keepass.info/help/kb/autotype_wayland.html)
- `ydotool`/`dotool` inject through the kernel `uinput` device and therefore work under any compositor, but need write access to `/dev/uinput` (root or a udev rule) and, for ydotool, the `ydotoold` daemon. — [Jordan Sissel: xdotool and Wayland fragmentation](https://semicomplete.com/blog/xdotool-and-exploring-wayland-fragmentation/); [KDE Discuss: keystrokes via CLI](https://discuss.kde.org/t/how-to-enter-keystrokes-and-combos-via-cli/29000)
- libei: a client connects to the compositor's EIS implementation directly or via the portal (`org.freedesktop.portal.RemoteDesktop.ConnectToEIS`); the libei tracking issue lists Mutter and xdg-desktop-portal-gnome as merged, xdg-desktop-portal-kde as an open issue, and wlroots as "Not planned" (page undated; may be stale). — [libei README](https://sources.debian.org/src/libei/1.5.0-2/README.md); [libei portal tracking issue](https://gitlab.freedesktop.org/libinput/libei/-/issues/1)
- Rust: `eitype` types via libei through the portal and states it works on desktops supporting it (GNOME, KDE…); `enigo` (0.6.1) has a libei backend that falls back to the portal when no EI socket is found. — [docs.rs eitype](https://docs.rs/crate/eitype/0.2.0); [enigo libei backend](https://docs.rs/crate/enigo/latest/source/src/linux/libei.rs)
- KDE-specific: `kwin-type` uses the `org_kde_kwin_fake_input` protocol to type text. — [Phoronix: KWin-Type](https://phoronix.com/news/KDE-KWin-Type)

**Window lists**
- `ext-foreign-toplevel-list-v1` exposes each toplevel's `title`, `app_id` and a stable `identifier`, and is "intentionally minimalistic" — no activate/close requests. Not implemented by Mutter 51 or KWin 6.7. — [wayland.app ext-foreign-toplevel-list-v1](https://wayland.app/protocols/ext-foreign-toplevel-list-v1)

**Focus / activation**
- xdg-activation tokens may be invalid when issued (e.g. requester not focused) and the compositor may decline activation it considers unwanted (focus-stealing prevention). — [wayland.app xdg-activation-v1](https://wayland.app/protocols/xdg-activation-v1)
- GNOME's focus-stealing prevention is a known pain point; there have been proposals to disable it until it works better (mutter issue 673 is referenced). — [GNOME Shell & Mutter blog](https://blogs.gnome.org/shell-dev/)
- Vicinae docs note that on GNOME its HUD/notification surfaces are "normal floating windows that can grab focus" (disable with `VICINAE_DISABLE_HUD=1`). — [Vicinae docs: GNOME support](https://docs.vicinae.com/gnome-support)

### Inferences
- **Hotkey strategy:** (1) try the GlobalShortcuts portal (works on GNOME ≥ 48, KDE Plasma 6, Hyprland via XDPH) and use the `activation_token` delivered with `Activated` to focus the launcher window; (2) always ship a `launcher toggle` CLI that talks to the daemon over a Unix socket/D-Bus, and document per-compositor bindings (Sway/niri/Hyprland config, COSMIC custom shortcut, GNOME custom shortcut); (3) on X11 use a classic `XGrabKey`. The app cannot dictate the key through the portal — `preferred_trigger` is only a hint and the user confirms in a compositor dialog.
- **Window strategy:** layer-shell (`overlay` or `top` layer, `keyboard_interactivity=exclusive` or `on_demand`, anchored/centered with margins) on KWin, wlroots, Hyprland, niri, COSMIC; on GNOME a regular undecorated xdg-toplevel which Mutter places itself (new windows are typically centred — unverified) plus an optional Shell extension for precise placement/always-on-top; on X11 an override-redirect or `_NET_WM_STATE_ABOVE` window.
- **Clipboard strategy:** bind `ext-data-control-v1` first, fall back to `wlr-data-control-unstable-v1` (still the only option on Wayfire 0.9 per the table, and on older Sway/Hyprland versions), X11 XFixes on X11, and a companion GNOME Shell extension on GNOME. Always honour `x-kde-passwordManagerHint`.
- **Paste-into-previous-window strategy:** set the selection, hide the launcher so focus returns, then inject Ctrl+V (Ctrl+Shift+V for terminals) via virtual-keyboard (wlroots/Hyprland/niri/COSMIC), libei/RemoteDesktop portal (GNOME, KDE — involves a permission prompt), or uinput as a last resort. There is no universal unprivileged mechanism.
- A conflicting claim surfaced in a search summary that "mutter 47 added experimental layer-shell support"; this is contradicted by the wayland.app table (Mutter 51: not implemented), the gtk4-layer-shell README and the rofi/GNOME 48 crash report, so treat GNOME as **no layer-shell** as of late 2026.

### Gaps
- GlobalShortcuts portal on wlroots/Sway (xdg-desktop-portal-wlr), niri (a PR #1165 exists in search results but was not read) and COSMIC after March 2026: status unconfirmed.
- Whether GNOME's custom keybinding path passes an activation token to the spawned command (so `launcher toggle` can focus its window) was not verified; this is the classic cause of "window opens but isn't focused" on GNOME.
- X11 specifics requested in the brief (XFixes `XFixesSelectSelectionInput` selection-owner notifications; PRIMARY vs CLIPBOARD) were not sourced — ArchWiki "Clipboard" was blocked by bot protection. **[uncited background]**: on X11 a clipboard manager uses XFixes selection notify events and can read both PRIMARY and CLIPBOARD without privileges.
- KWin 6.7's exact layer-shell behaviours (e.g. keyboard interactivity quirks) and whether KWin restricts `ext-data-control` to specific clients (desktop-file `X-KDE-Wayland-Interfaces` allow-listing) were not confirmed. **[uncited background]**
- Screenshots/screen capture (ScreenCast/Screenshot portals, `ext-image-copy-capture-v1`) not researched.
- Exact name of Hyprland's underlying protocol (`hyprland-global-shortcuts-v1`) not confirmed.

---

## 6. How existing Linux launchers cope (toolkits, protocols, startup latency)

### Takeaway
Every successful Wayland launcher follows one of two patterns: a tiny short-lived layer-shell client optimised for cold start (tofi, fuzzel, wofi, rofi 2.x), or a long-running daemon/service toggled by a CLI/IPC command bound in the compositor (Albert, Ulauncher, Vicinae, Walker+Elephant, cosmic-launcher+pop-launcher). GNOME is the consistent outlier where layer-shell launchers break and extensions are needed.

### Cited Findings
- **rofi:** Wayland (layer-shell) support from the lbonn fork has been merged into mainline; "Rofi now officially supports Wayland (since 2025)", first mainline release with it is 2.0.0, with Wayland enabled by default alongside X11/xcb. The fork also added Wayland clipboard support and a `-global-kb` option using the keyboard-shortcuts-inhibit protocol. — [lbonn/rofi](https://github.com/lbonn/rofi); [davatorium/rofi](https://github.com/davatorium/rofi)
- rofi 2.0 crashes on GNOME Shell 48 Wayland because layer-shell is missing. — [rofi discussion 2230](https://github-users.yhajoa.workers.dev/davatorium/rofi/discussions/2230)
- **tofi:** for wlroots compositors; by default not faster than alternatives, but when given a font *file* path it skips Fontconfig (measured ~120 ms on a laptop with ~10,000 fonts) and can be on screen in ~2 ms. Benchmarks (v0.1.0, launch → Sway reports window mapped, mean of 10): Ryzen 7 3700X 9.5 ms fullscreen / 5.2 ms dmenu-style; Ryzen 5 5600U 17.1 / 4.0 ms (28.1 / 6.0 ms on battery); Raspberry Pi Zero 2 W 119 / 67 ms; `--late-keyboard-init` saves 1–2 ms on laptops and up to 60 ms on the Pi. Fullscreen first frame ≈20 ms vs ≈1 ms for a ribbon. ~50% of startup is waiting on things outside tofi's control; the author declined daemonising. Uses Pango by default, HarfBuzz + Cairo directly when a font file is given. — [philj56/tofi](https://www.Github.com/philj56/tofi)
- **fuzzel:** no measured startup figures found; users report it "feels instant" versus wofi and stays performant with a few thousand entries (anecdotal). — [Lemmy thread](https://lemmy.imagisphe.re/post/874239)
- **Albert** (C++/Qt): recommends binding `albert toggle` in the DE on Wayland, or writing `["toggle"]` to its IPC socket at `~/.cache/albert/ipc_socket`; i.e. a persistent daemon with an IPC toggle. — [Albert FAQ](https://albertlauncher.github.io/gettingstarted/faq)
- **Ulauncher v6** (still pre-release; betas 23/24/30 seen): now supports wlr-layer-shell for positioning and showing over fullscreen windows (#1172), with a later fix "use relative positioning for layer shell on Wayland"; ships `ulauncher-toggle`, described as a wrapper around `gapplication launch io.ulauncher.Ulauncher` (D-Bus activation of the running instance; the search snippet for this was garbled, so verify the exact command); the Wayland hotkey remains a documented limitation (user binds the toggle command in the DE); most v5 extensions run on v6. — [Ulauncher v6.0.0-beta23 notes](https://newreleases.io/project/github/Ulauncher/Ulauncher/release/v6.0.0-beta23); [Ulauncher repo](https://GitHub.com/Ulauncher/Ulauncher); [Ulauncher issue 869](https://www.github.com/Ulauncher/Ulauncher/issues/869)
- **Vicinae:** native C++ (cpp23) + Qt launcher with React/TypeScript extensions compatible with the Raycast ecosystem (many Raycast extensions don't work yet due to missing APIs/Linux incompatibilities); features: app search, file search, clipboard history, emoji picker, calculator, window/workspace switcher, snippets, script commands, dmenu mode. Runs as `vicinae server` (systemd `vicinae.service`). Clipboard: ext-data-control-v1 on Wayland, GNOME via its own Shell extension, native on X11. — [vicinaehq/vicinae](https://github.com/vicinaehq/vicinae); [Vicinae docs: clipboard](https://docs.vicinae.com/clipboard); [Vicinae docs: GNOME support](https://docs.vicinae.com/gnome-support)
- **Walker:** "just a frontend" for a backend service called Elephant; data comes from separately installed Elephant providers (clipboard, calc, bluetooth…). — [Walker docs: providers](https://benz.gitbook.io/walker/providers)
- **anyrun** (Rust): Wayland-native, GTK layer-shell overlay, plugins are shared libraries (e.g. `libapplications.so`), styled with GTK CSS; several forks (GTK3 original, GTK4 forks). — [Kirottu/anyrun](https://github.com/Kirottu/anyrun/); [anyrun review](https://www.linuxlinks.com/anyrun-wayland-native-application-launcher/)
- **onagre** (Rust): built with iced and pop-launcher; works on X11 and Wayland; extended with pop-launcher plugins. — [onagre overview](https://www.linuxlinks.com/onagre-general-purpose-application-launcher)
- **Sherlock** (Rust + GTK4): lightweight, configurable, plugins for Wikipedia, dictionaries, clipboard history. — [Sherlock overview](https://www.linuxlinks.com/sherlock-lightweight-highly-configurable-application-launcher/)
- **cosmic-launcher** (Rust, libcosmic/iced): layer-shell frontend for pop-launcher, runs continuously as a COSMIC shell component. — [cosmic-launcher README](https://github.com/pop-os/cosmic-launcher/blob/master/README.md); [cosmic-epoch README](https://cdn.jsdelivr.net/gh/pop-os/cosmic-epoch@master/README.md)
- **KRunner:** runs as a D-Bus-activated/systemd user service (`plasma-krunner.service`, `org.kde.krunner.service`) inside Plasma, i.e. it is toggled, not cold-started. — [plasma-krunner.service.in](https://lxr.kde.org/source/plasma/plasma-workspace/krunner/plasma-krunner.service.in?v=kf5-qt5); [KDE Discuss](https://discuss.kde.org/t/plasma-6-upgrade-krunner-failing-to-start/10950/2)
- **GNOME Shell overview search** runs inside the compositor process and federates app-provided SearchProvider2 services, showing ≤3 results per provider. — [GNOME Developer: Search provider tutorial](https://developer.gnome.org/documentation/tutorials/search-provider.html)
- Other Rust/GTK4 launchers depending on gtk4-layer-shell: Worf, hyprshell (requires gtk4-layer-shell 1.1.1). — [lib.rs worf-launcher](https://lib.rs/crates/worf-launcher); [docs.rs hyprshell](https://docs.rs/crate/hyprshell/4.9.5/source/README.md)
- A cross-toolkit launcher author's conclusion (Compose Multiplatform issue): the way to do global hotkeys on Wayland "is … not to do global hotkeys" — rely on CLI options and external bindings. — [compose-multiplatform issue 4518](https://github.com/JetBrains/compose-multiplatform/issues/4518)

### Inferences
- For a feature-rich Spotlight-style launcher (index, clipboard history, extensions) the daemon + IPC-toggle architecture is the only one in use; cold-start-per-invocation is viable only for minimal dmenu-style tools. Budget: tofi shows 2–20 ms is achievable cold; a daemon with a pre-created (unmapped or zero-size) surface should aim to map within one or two frames.
- Font discovery (Fontconfig ≈120 ms worst case), icon theme lookup and desktop-entry parsing are the classic startup costs — all should be cached in the daemon.
- The most "Raycast-like" competitor on Linux (Vicinae) already had to ship a GNOME Shell extension; expect the same.
- Toolkit choice in Rust: GTK4 + `gtk4-layer-shell`, or iced/libcosmic (cosmic-launcher, onagre), or `layershellev`/smithay-client-toolkit; winit/Tauri alone cannot create layer-shell surfaces.

### Gaps
- wofi (GTK3, effectively unmaintained?) and dmenu/bemenu: not researched this session. **[uncited background]**: wofi is a GTK3 layer-shell launcher.
- No measured startup latency found for rofi, fuzzel, wofi, Albert, Ulauncher, Vicinae, Walker, anyrun.
- Whether Sherlock/Walker have explicit daemon ("service") modes and pre-mapped windows was not confirmed (Walker's Elephant backend split is confirmed).
- Vicinae's window strategy (layer-shell via Qt layer-shell on supporting compositors, plain window on GNOME) and its file-indexing method were not confirmed from docs.
- Albert's Wayland window positioning mechanism not confirmed.

---

## 7. File previews and thumbnails

### Takeaway
Thumbnails are a shared, spec'd on-disk cache (`~/.cache/thumbnails/{normal,large,x-large,xx-large}/<md5(uri)>.png`) that a launcher can read directly and populate itself; generation services (tumbler on XFCE, KIO PreviewJob on KDE, GNOME's thumbnailers) and quick-look UIs (GNOME Sushi over D-Bus) are desktop-specific.

### Cited Findings
- Thumbnail Managing Standard: latest release 0.9.0 (December 2020) added `x-large` and `xx-large`; 0.8.0 moved to the XDG Base Directory spec; 0.7.0 added read-only shared repositories. — [Thumbnail spec index](http://specifications.freedesktop.org/thumbnail/latest/)
- Cache dir is `$XDG_CACHE_HOME/thumbnails` (default `~/.cache/thumbnails`) with `normal` (128×128), `large` (256×256), `x-large` (512×512), `xx-large` (1024×1024) and `fail/<app-version>/`. — [Thumbnail spec](http://specifications.freedesktop.org/thumbnail/latest-single/)
- Filename = MD5 of the file's canonical URI as 32 hex chars + `.png`; format is 8-bit non-interlaced PNG with alpha, aspect ratio preserved, EXIF orientation applied. — [Thumbnail spec](http://specifications.freedesktop.org/thumbnail/latest-single/)
- Required PNG text keys `Thumb::URI` and `Thumb::MTime`; `Thumb::Size` should be checked if present; optional `Thumb::Mimetype`, `Description`, `Software`. A thumbnail is stale if the original's mtime (or size) differs. — [Thumbnail spec](http://specifications.freedesktop.org/thumbnail/latest-single/)
- Directories mode 700, files 600; write to a temp file in the same directory and `rename()` into place; don't cache thumbnails for originals you can't read; shared `.sh_thumbnails/` directories hold read-only thumbnails keyed by relative URI. — [Thumbnail spec](http://specifications.freedesktop.org/thumbnail/latest-single/)
- tumbler (XFCE) is a D-Bus service implementing the thumbnail management D-Bus spec: `org.freedesktop.thumbnails.Thumbnailer1` (requests, progress signals), `Cache1`, `Manager1`; extensible with specialised thumbnailer services. — [XFCE docs: tumbler](https://docs.xfce.org/xfce/tumbler/start); [XFCE blog: Using Tumbler in client applications](https://blog.xfce.org/category/d-bus)
- GNOME Sushi is a D-Bus-activated quick previewer for Nautilus; apps call `ShowFile` on the `org.gnome.NautilusPreviewer2` interface. A Fedora thread documents previews breaking with a D-Bus `InvalidArgs` error on interface mismatch. — [GNOME/sushi](https://github.com/GNOME/sushi); [Fedora Discussion](https://discussion.fedoraproject.org/t/sushi-preview-doesnt-work-in-nautilus-anymore-dbus-error-invalidargs/185837)
- KDE: `KIO::PreviewJob` takes items, a size and an optional enabled-plugin list (otherwise from global config) and can return scaled/cached previews; thumbnail plugins ship in kio-extras. — [KIO previewjob.cpp](https://api.kde.org/frameworks/kio/html/previewjob_8cpp_source.html); [kio-extras thumbnail docs](https://docs.kde.org/trunk5/en/kio-extras/kioslave5/thumbnail/thumbnail.pdf)
- `thumbnailer-bridge` is a small tool bridging to the D-Bus thumbnailer for non-DE setups. — [elvyria/thumbnailer-bridge](https://github.com/elvyria/thumbnailer-bridge)

### Inferences
- A cross-desktop launcher should (1) look up `md5(file:// URI)` in the largest suitable size dir and validate `Thumb::MTime`; (2) on miss, generate in-process for common types (images via the `image` crate, etc.) and write back to the shared cache following the spec so file managers benefit too; (3) optionally call `org.freedesktop.thumbnails.Thumbnailer1` when present.
- A Quick Look-style preview must be built in-app; Sushi's D-Bus API is usable only where Sushi is installed (GNOME) and is a separate window the launcher doesn't control.

### Gaps
- **[uncited background]** GNOME's thumbnailer registry (`/usr/share/thumbnailers/*.thumbnailer` files with `Exec=`/`MimeType=`, run sandboxed via bubblewrap by gnome-desktop) — a launcher can invoke these binaries directly; not sourced this session.
- Exact `ShowFile` signature for Sushi (uri, parent window handle, close-if-shown boolean) not confirmed.
- Thumbnail behaviour inside Flatpak (cache is outside the sandbox unless `xdg-cache/thumbnails` is granted) not sourced.

---

## 8. Packaging and distribution trade-offs; autostart

### Takeaway
A launcher is close to a worst case for Flatpak: it must read host `.desktop` files and icons, crawl the home directory, talk to arbitrary D-Bus services and spawn host applications — the last of which requires `--talk-name=org.freedesktop.Flatpak` (`flatpak-spawn --host`), which Flatpak itself describes as effectively a full sandbox bypass. Native packages (.deb/.rpm/AUR/Nix) or an AppImage avoid this; autostart is via XDG autostart `.desktop` files (converted to systemd units by `systemd-xdg-autostart-generator`) or a proper systemd user service.

### Cited Findings
- Flatpak filesystem permissions: `--filesystem=host` exposes all top-level host paths except reserved ones; `host-os` mounts `/usr`, `/bin`, `/sbin`, `/lib*`, `/etc/ld.so.cache`, `/etc/alternatives` under `/run/host`; `host-etc` mounts `/etc` at `/run/host/etc`; `host-root` (Flatpak ≥ 1.17.0) mounts the whole host at `/run/host/root`; `home` gives the home dir except `~/.var/app`. Reserved paths such as `/usr`, `/etc`, `/run/host` have no effect when requested directly. — [Flatpak: Sandbox Permissions](https://docs.flatpak.org/en/latest/sandbox-permissions.html)
- Session D-Bus is filtered by default: an app may own only its `$FLATPAK_ID` namespace (and `org.mpris.MediaPlayer2.$FLATPAK_ID`) and talk only to those, `org.freedesktop.DBus` and `org.freedesktop.portal.*`; `--socket=session-bus` removes filtering and is described as a security risk. — [Flatpak: Sandbox Permissions](https://docs.flatpak.org/en/latest/sandbox-permissions.html)
- Display sockets: use `--socket=wayland` + `--socket=fallback-x11`; `--socket=inherit-wayland-socket` is "very sensitive". — [Flatpak: Sandbox Permissions](https://docs.flatpak.org/en/latest/sandbox-permissions.html)
- `flatpak-spawn --host` runs a command on the host and requires access to the `org.freedesktop.Flatpak` D-Bus interface. — [flatpak-spawn(1)](https://www.man7.org/linux/man-pages/man1/flatpak-spawn.1.html)
- Flatpak security advisory text: the `org.freedesktop.Flatpak` service is for specially flagged apps that need to run arbitrary code on the host; granting it is effectively a full sandbox bypass. — [Flatpak advisory GHSA-4ppf-fxf6-vxg2](https://github.com/flatpak/flatpak/security/advisories/GHSA-4ppf-fxf6-vxg2)
- "The Flathub hosting service places requirements on which permissions can be used" (specific rules not enumerated on the page). — [Flatpak: Sandbox Permissions](https://docs.flatpak.org/en/latest/sandbox-permissions.html)
- Portals available regardless of sandbox include GlobalShortcuts (see §5), OpenURI, file chooser, notifications, screenshots; since GNOME 48, GTK also registers unsandboxed apps with portals to improve portal functionality. — [Flatpak: Sandbox Permissions](https://docs.flatpak.org/en/latest/sandbox-permissions.html); [GNOME 48 developer notes](https://release.gnome.org/48/developers/)
- Flatpak-installed apps are launched from the host through their exported desktop files (see §1). — [Flatpak Requirements & Conventions](https://docs.flatpak.org/en/latest/conventions.html)
- Existing launchers' distribution: Gear Lever (an integration tool) ships as Flatpak; Vicinae's repo carries Nix flake packaging (`flake.nix`, `default.nix`); the rofi Wayland fork and cosmic-launcher have AUR packages. — [Gear Lever](https://github.com/mijorus/gearlever); [vicinaehq/vicinae](https://github.com/vicinaehq/vicinae); [AUR rofi-lbonn-wayland](https://aur.archlinux.org/packages/rofi-lbonn-wayland?all_reqs=1); [AUR cosmic-launcher-git](https://aur.archlinux.org/packages/cosmic-launcher-git)
- A third-party launcher integrated by a downstream distro: Nitrux documents Vicinae as its application launcher/clipboard manager. — [Nitrux docs](https://nxos.org/documentation/desktop-user-experience/desktop/vicinae/)
- Autostart: `systemd-xdg-autostart-generator` turns XDG autostart entries into user units when the DE starts `xdg-desktop-autostart.target`; it honours `OnlyShowIn=`/`NotShowIn=` and GNOME/KDE autostart conditions; generated units get `After=graphical-session.target`; `X-systemd-skip=true` in the desktop file excludes it (use when shipping your own systemd service). `graphical-session.target` / `graphical-session-pre.target` are the cross-desktop session targets. — [systemd: Desktop Environment Integration](https://systemd.io/DESKTOP_ENVIRONMENTS/)
- Example in the wild: Vicinae is run as a `vicinae.service` user unit (environment such as `VICINAE_DISABLE_HUD=1` is set in the unit). — [Vicinae docs: GNOME support](https://docs.vicinae.com/gnome-support)
- GNOME Shell search providers and KRunner D-Bus runners are registered through files under the host `$(datadir)` (`gnome-shell/search-providers/*.ini`, runner `.desktop` metadata), i.e. they assume a host-visible install prefix. — [GNOME Developer: Search provider tutorial](https://developer.gnome.org/documentation/tutorials/search-provider.html); [KDE Developer: KRunner metadata](https://develop.kde.org/docs/plasma/krunner/metadata)

### Inferences
- Flatpak as the *primary* channel implies `--filesystem=host` (or `home` + `host-os`), `--talk-name=org.freedesktop.Flatpak`, wide D-Bus talk permissions, and still breaks a privileged fanotify helper, `/dev/uinput` paste injection and GNOME Shell extension companions — i.e. the sandbox is nominal. Reasonable position: native packages first (deb/rpm repos, AUR, Nix flake), AppImage for a zero-install download, Flatpak later/optional with clearly documented holes.
- Under Flatpak the host's `XDG_DATA_DIRS` is not the sandbox's: host `.desktop` files/icons must be read from `/run/host/usr/share`, `/var/lib/flatpak/exports/share`, `~/.local/share` etc., and launches must go through `flatpak-spawn --host` (or `gtk-launch`/`gio launch` on the host) — implementation complexity specific to that packaging.
- A layer-shell overlay needs the real Wayland socket; `--socket=wayland` provides it, so layer-shell works from Flatpak (inference; not sourced).
- Ship both an XDG autostart `.desktop` (with `X-systemd-skip=true`) and a `systemd --user` unit `WantedBy=graphical-session.target`, plus D-Bus activation so `launcher toggle` can start the daemon on demand.
- An AppImage cannot install search-provider ini files, runner metadata, a polkit/capability helper or a GNOME extension by itself; those need a first-run "integration" step writing to `~/.local/share` (GNOME Shell reads search providers from `XDG_DATA_DIRS`, unverified for `~/.local/share`).

### Gaps
- Flathub's concrete linter/review rules for `--talk-name=org.freedesktop.Flatpak` and `--filesystem=host` (requires exception requests) were not retrieved.
- Snap packaging (classic confinement requirement for a launcher) not researched.
- AppImage runtime specifics as of 2026 (FUSE 3 / static runtime, no-FUSE extraction) not researched.
- No source found on Nix-specific pitfalls (non-FHS paths for `.desktop`/icons under `/run/current-system/sw/share` and `~/.nix-profile/share`). **[uncited background]**
- Mechanics for shipping a capability-bearing helper (`setcap cap_sys_admin+ep` or a root systemd system service + polkit) for fanotify filesystem marks were not sourced.

---

## 9. Cross-cutting summary of compositor-specific vs spec'd behaviour (for the report writer)

### Takeaway
Portable-by-spec: desktop entries, icon themes, thumbnails cache, systemd app units, xdg-activation, the GlobalShortcuts portal API. Compositor-dependent: whether that portal has a backend (GNOME ≥ 48, KDE, Hyprland yes; COSMIC no as of March 2026), layer-shell (everyone but GNOME), data-control (everyone but GNOME; KDE only the `ext` variant since Plasma 6.5), virtual-keyboard (neither GNOME nor KDE), foreign-toplevel-list (neither GNOME nor KDE).

### Cited Findings
- GNOME (Mutter 51) implements none of wlr-layer-shell, ext-/wlr-data-control, virtual-keyboard, ext-foreign-toplevel-list; it does implement xdg-activation-v1. — [wayland.app tables](https://wayland.app/protocols/wlr-layer-shell-unstable-v1); [ext-data-control](https://wayland.app/protocols/ext-data-control-v1); [virtual-keyboard](https://wayland.app/protocols/virtual-keyboard-unstable-v1); [foreign-toplevel-list](https://wayland.app/protocols/ext-foreign-toplevel-list-v1); [xdg-activation](https://wayland.app/protocols/xdg-activation-v1)
- KDE (KWin 6.7) implements layer-shell v5, ext-data-control-v1 and xdg-activation; not wlr-data-control (dropped in Plasma 6.5), virtual-keyboard or ext-foreign-toplevel-list. — [wayland.app wlr-layer-shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1); [KDE bug 510176](https://bugs.kde.org/show_bug.cgi?id=510176)
- Sway 1.11, Hyprland 0.57.2, niri 26.04, COSMIC 1.11.0, labwc, river implement all six protocols in the §5 table. — [wayland.app wlr-layer-shell](https://wayland.app/protocols/wlr-layer-shell-unstable-v1); [ext-data-control](https://wayland.app/protocols/ext-data-control-v1)
- GlobalShortcuts portal backends: GNOME 48+ — [GNOME 48 developer notes](https://release.gnome.org/48/developers/); KDE — [KDE bug 498575](https://bugs.kde.org/show_bug.cgi?id=498575); Hyprland — [Hyprland wiki](https://wiki.hypr.land/configuring/core/binds/globals/); COSMIC not yet (2026-03-15) — [cosmic-epoch discussion 3333](https://github.com/pop-os/cosmic-epoch/discussions/3333)
- Linux has no unprivileged whole-filesystem change feed: fanotify filesystem/mount marks need `CAP_SYS_ADMIN`; unprivileged fanotify (5.13+) is inode-marks-only; inotify is per-directory with a default budget of at most 1,048,576 watches (1% of RAM). — [fanotify_init(2)](https://man7.org/linux/man-pages/man2/fanotify_init.2.html); [inotify limit patch](https://lore.kernel.org/linux-fsdevel/20201029154535.2074-1-longman@redhat.com/)

### Inferences
- Minimum viable backend matrix for a cross-distro launcher: **window** {layer-shell | plain xdg-toplevel (GNOME) | X11}; **hotkey** {GlobalShortcuts portal | compositor binding → CLI toggle | X11 grab}; **clipboard** {ext-data-control | wlr-data-control | GNOME extension D-Bus | X11 XFixes}; **paste** {virtual-keyboard | libei/RemoteDesktop portal | uinput | X11 XTEST}; **windows list** {ext-foreign-toplevel-list (+ wlr-foreign-toplevel-management for activation) | KWin scripting/D-Bus | GNOME extension | X11 EWMH}. Each axis needs runtime capability detection (bind the Wayland globals / probe the portal), not compile-time or `XDG_CURRENT_DESKTOP` guessing.
- GNOME is the cost centre: three of five axes require a companion Shell extension or a portal with a user prompt.

### Gaps
- Support status changes release-to-release; the wayland.app snapshot should be re-checked at report time, especially for Mutter (ext-data-control / layer-shell requests remain open) and KWin (virtual-keyboard requests are confirmed/open).
- Budgie, Cinnamon (Muffin 6.7.4: layer-shell v4 yes; data-control no per wayland.app), XFCE (xfwm4 X11 / labwc Wayland), LXQt and elementary (Gala) were not analysed beyond the wayland.app rows.
