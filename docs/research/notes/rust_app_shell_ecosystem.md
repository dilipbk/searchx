# Rust app-shell ecosystem for a cross-platform Spotlight-style launcher (state as of 2026-12-02)

Method notes for the report writer (apply to every section):
- Crate versions, release dates, licences and download counts were read from the crates.io API on 2026-12-02. They are cited as `https://crates.io/crates/<name>`. "Recent downloads" means crates.io's rolling 90-day figure.
- README, changelog and Cargo.toml facts were read from the default branch of each GitHub repository on 2026-12-02.
- The web-search budget ran out part-way through. Topics that could not be searched are listed under each section's Gaps. Nothing in Cited Findings comes from memory alone.
- Older sources are flagged inline with their date.

---

## 1. UI toolkit comparison for a launcher window

### Takeaway
No pure-Rust toolkit makes all three OSes first-class for a launcher in late 2026. The two realistic routes are a system-webview shell (Tauri 2, or a custom native shell as Raycast 2.0 chose) and GPUI with gpui-component (the only Rust-native stack with a shipping three-OS launcher, but its crates.io release is 13 months stale). Iced/libcosmic is strongest on Linux/Wayland only, and egui and Slint are viable but have no launcher precedent found.

### Cited Findings

#### Version and maturity snapshot (crates.io, 2026-12-02)

| Toolkit | Latest stable | Released | Pre-release | Licence | Source |
|---|---|---|---|---|---|
| tauri | 2.13.0 | 2026-11-28 | 3.0.0-alpha.6 (2026-11-06) | Apache-2.0 OR MIT | [crates.io](https://crates.io/crates/tauri) |
| wry (webview) | 0.58.2 | 2026-11-26 | n/a | Apache-2.0 OR MIT | [crates.io](https://crates.io/crates/wry) |
| gpui | 0.2.2 | 2025-10-22 | none | Apache-2.0 | [crates.io](https://crates.io/crates/gpui) |
| gpui-component | 0.12.0 | 2026-11-30 | weekly releases since 0.8.1 | Apache-2.0 | [crates.io](https://crates.io/crates/gpui-component) |
| iced | 0.14.0 | 2025-12-07 | none | MIT | [crates.io](https://crates.io/crates/iced) |
| iced_layershell | 0.19.1 | 2026-07-12 | n/a | MIT | [crates.io](https://crates.io/crates/iced_layershell) |
| egui / eframe | 0.38.0 | 2026-12-01 | n/a | MIT OR Apache-2.0 | [crates.io](https://crates.io/crates/egui) |
| slint | 1.19.1 | 2026-11-24 | n/a | GPL-3.0-only OR Royalty-free-2.0 OR commercial | [crates.io](https://crates.io/crates/slint) |
| dioxus | 0.7.10 | 2026-07-30 | 0.8.0-alpha.4 (2026-11-27) | MIT OR Apache-2.0 | [crates.io](https://crates.io/crates/dioxus) |
| blitz (Dioxus native renderer) | 0.2.1 | n/a | 0.3.0-beta.6 (2026-11-27) | MIT OR Apache-2.0 | [crates.io](https://crates.io/crates/blitz) |
| freya | 0.5.4 | 2026-11-22 | 0.6.0-alpha.3 (2026-11-29) | MIT | [crates.io](https://crates.io/crates/freya) |
| xilem / masonry | 0.4.0 | 2025-10-29 | none | Apache-2.0 | [crates.io](https://crates.io/crates/xilem) |
| makepad-widgets | 1.0.0 | 2025-05-13 | none | MIT OR Apache-2.0 | [crates.io](https://crates.io/crates/makepad-widgets) |
| floem | 0.2.0 | 2024-11-14 | none | MIT | [crates.io](https://crates.io/crates/floem) |
| cxx-qt | 0.10.0 | 2026-08-24 | n/a | MIT OR Apache-2.0 | [crates.io](https://crates.io/crates/cxx-qt) |
| accesskit | 0.25.2 | 2026-10-25 | n/a | MIT OR Apache-2.0 | [crates.io](https://crates.io/crates/accesskit) |
| window-vibrancy | 0.8.1 | 2026-09-22 | n/a | Apache-2.0 OR MIT | [crates.io](https://crates.io/crates/window-vibrancy) |

#### Tauri 2 / system webview
- Tauri is actively released: 2.13.0 on 2026-11-28, with a 3.0 alpha line since at least October 2026. — [crates.io](https://crates.io/crates/tauri)
- Tauri's windowing layer, tao, describes itself as "a fork of winit which replaces Linux's port to Gtk". Linux builds need GTK 3. — [tao README](https://github.com/tauri-apps/tao)
- A Tauri maintainer said in a wry discussion that WebKitGTK's performance "isn't that great compared to Chromium" and that it lacks some web APIs such as WebRTC and multimedia. CEF is described there as the most-wanted alternative backend. (Read via search summary, not opened directly.) — [wry discussion #1014](https://github.com/tauri-apps/wry/discussions/1014)
- Tauri's own docs have a "Linux Graphics Issues" page. It says WebKitGTK and the graphics driver disagree on some setups, most often NVIDIA, and suggests `WEBKIT_DISABLE_DMABUF_RENDERER=1`, which gives up the faster rendering path. (Via search summary.) — [Tauri docs](https://v2.tauri.app/develop/debug/linux-graphics/)
- An October 2025 developer post reports slower page loading, a relatively high crash rate and rendering differences on WebKitGTK. It says the Tauri team forked cef-rs, and that CEF adds over 100 MB and breaks each release. (Older, single-author source, via search summary.) — [blog-ximei-me](https://blog-ximei-me.pages.dev/blog/en/2025/1008-tauri-issue)
- tauri-runtime-wry 2.10.0 (2 February 2026) keeps the Linux WebContext alive to prevent zombie WebKit processes after windows are repeatedly closed and reopened. — [Tauri release notes](https://v2.tauri.app/release/tauri-runtime-wry/v2.10.0/)
- Measured on macOS by one developer (May 2026, hardware and Tauri version not stated):
  - Cold launch to a painted window is about 1 s, with about 225 ms to reach setup.
  - Idle RSS is 81 MB for the main process and about 159 MB across 4 processes including WebKit helpers. An equivalent SwiftUI app measured 63 MB.
  - The binary is 8.1 MB and the DMG 2.9 MB.
  - On a pre-warmed hidden window, `show()` plus `set_focus()` returns in 15–18 µs. The remaining perceived delay is "a few tens of milliseconds", dominated by the macOS window fade animation.
  - — [dev.to/tinyforge](https://dev.to/tinyforge/tauri-cold-launch-was-1s-heres-how-i-got-it-to-feel-instant-32lh)
- A Better Stack comparison (July 2026) measured idle memory at 109 MB for Tauri against 128 MB for Electron, a much smaller gap than most blog posts claim. (Via search summary.) — [Better Stack](https://betterstack.com/community/guides/scaling-nodejs/tauri-vs-electron-vs-deno-vs-electrobun/)
- Raycast gives a baseline of about 50 MB for an empty WebView and about 12 MB for a bare Node.js process. — [Raycast blog, 2026-05-14](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast)
- Raycast evaluated Tauri for its 2.0 rewrite and rejected it because it offered less native-side control and was "still young". They built their own native shells around the system WebView instead. — [Raycast blog](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast)
- WebView pitfalls Raycast documented, which apply equally to Tauri:
  - WKWebView: "WebKit throttles requestAnimationFrame, CSS animations, and timers when it thinks a view isn't visible"; blank frames when the window expands; drawing suspended during animated resizes; flicker on open; slow emoji rendering from font fallback, fixed by pre-warming the font.
  - WebView2: Chromium throttling when the window is unfocused; a white flash at startup unless initialisation is controlled; WebView2 versions vary across machines.
  - Both: accessibility, drag-and-drop edge cases and IME "need explicit work in a WebView".
  - — [Raycast blog](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast)
- Tauri issue #1564 is the long-running white-flash report: there is always a delay between window creation and the frontend painting. (Via search summary.) — [tauri#1564](https://github.com/tauri-apps/tauri/issues/1564)
- Window effects through window-vibrancy 0.8.1:
  - macOS: `apply_vibrancy` (10.10+) and `apply_liquid_glass` (macOS 26+).
  - Windows: `apply_mica` (Windows 11), plus `apply_acrylic` and `apply_blur`, both noted as "Bad performance when resizing/dragging the window" on current builds.
  - Linux: "Unsupported, Blur and any vibrancy effects are controlled by the compositor".
  - Tauri additionally needs a transparent window and `macOSPrivateApi: true` on macOS.
  - — [window-vibrancy README](https://github.com/tauri-apps/window-vibrancy)
- The April 2025 boringcactus survey found Tauri readable by Windows Narrator and IME working (candidate window in a corner), but the author's verdict was "I think I genuinely hate Tauri". (Older source.) — [boringcactus survey](https://www.boringcactus.com/2025/04/13/2025-survey-of-rust-gui-libraries.html)

#### GPUI (Zed) and gpui-component
- The latest `gpui` on crates.io is still 0.2.2, published 2025-10-22. — [crates.io](https://crates.io/crates/gpui)
- That release predates GPUI's platform split. In August 2026 a user reported `cargo publish -p gpui` fails because `gpui_macros`, `gpui_shared_string` and `gpui_util` are unpublishable. — [zed discussion #55271](https://github.com/zed-industries/zed/discussions/55271)
- On 2026-10-30 a Zed maintainer said they are "setting up automated releases of GPUI from this repository" on a weekly cadence, "not quite ready yet". — [zed discussion #55271](https://github.com/zed-industries/zed/discussions/55271)
- On 2026-11-23 a secondary report said Zed plans to move GPUI into a dedicated repository (`zed-industries/gpui`) and publish to crates.io "in the following weeks". No version or support policy was announced, and Zed was asking fork maintainers for feedback. The primary source is an X post that was not opened. — [AlphaSignal](https://alphasignal.ai/news/zed-breaks-gpui-out-of-its-editor-monorepo-into-a-standalone-rust-package)
- GPUI's README says it is "still pre-1.0. There will often be breaking changes between versions". — [GPUI README](https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md)
- Platform backends per the README: macOS uses Metal; Linux and FreeBSD use `wayland` and/or `x11` features of the new `gpui_platform` crate; Windows uses Win32 windowing and DirectWrite text with no feature flags. — [GPUI README](https://github.com/zed-industries/zed/blob/main/crates/gpui/README.md)
- Zed 1.0 shipped around 2026-04-29, per a dated post in the same discussion. — [zed discussion #55271](https://github.com/zed-industries/zed/discussions/55271)
- GPUI's Cargo.toml on main now depends on `accesskit`, and the README lists an "Accessibility" topic. — [gpui Cargo.toml](https://github.com/zed-industries/zed/blob/main/crates/gpui/Cargo.toml)
- In April 2025 the boringcactus survey found Narrator "doesn't see the window contents" in GPUI, IME worked, and the verdict was "I'm not sure you're actually supposed to use GPUI at this stage". (Older source, predates the accesskit dependency.) — [boringcactus survey](https://www.boringcactus.com/2025/04/13/2025-survey-of-rust-gui-libraries.html)
- Community forks exist because of the release gap, for example `fc-gpui` 0.9.2 and Longbridge's `gpui-fast`. (Via search summary.) — [gpui-fast](https://github.com/longbridge/gpui-fast)
- gpui-component (now branded "GPUI Kit") is at 0.12.0 with weekly releases. It ships its own `gpui-pre-*` snapshot crates of GPUI instead of depending on the registry `gpui`. — [gpui-component README](https://github.com/longbridge/gpui-component)
- gpui-component's README claims:
  - 75+ components.
  - Virtual lists with variable item sizes, and tables that virtual-scroll "hundreds of thousands of rows".
  - Native Markdown and HTML rendering, and Tree-sitter syntax highlighting.
  - AccessKit roles and actions built in.
  - macOS, Windows and Linux support, plus a `gpui-shell` JavaScript extension runtime with explicitly granted capabilities.
  - Production use in Longbridge Pro.
  - — [gpui-component README](https://github.com/longbridge/gpui-component)
- Loungy, the best-known GPUI launcher, is "currently not in active development". Its README lists launcher-specific GPUI pain: no accessible text input at the time, hotkey rebinding "sketchy since GPUI doesn't report raw keycodes", window positioning "probably still wonky on multi display setups", and only "very rough" Linux support. (Statements predate 2026.) — [Loungy README](https://github.com/MatthiasGrandl/Loungy)
- `look` ships today on all three OSes with a Rust core, a SwiftUI/AppKit shell on macOS and "a GPU-drawn gpui shell on Windows and Linux, with no browser engine in the process". — [look README](https://github.com/kunkka19xx/look)
- look had to build blur itself on GPUI: a `Windows.UI.Composition` layer under GPUI's swap chain on Windows, and on Linux `ext-background-effect-v1` (KWin 6.7+, Hyprland 0.56+, niri) with a fallback to `org_kde_kwin_blur`. — [look architecture doc](https://github.com/kunkka19xx/look/blob/main/docs/architecture.md)
- look notes a GPUI animation limit: "gpui can only resize the box, which relayouts the text inside it every frame", so its Windows/Linux shell fades instead of scaling. — [look architecture doc](https://github.com/kunkka19xx/look/blob/main/docs/architecture.md)

#### Iced, libcosmic and layer-shell
- Iced 0.14.0 (2025-12-07) is the latest release. No 0.15 exists on crates.io a year later, and the previous stable was September 2024 (per a Habr report, via search summary). — [crates.io](https://crates.io/crates/iced); [Habr](https://habr.com/ru/post/974728)
- 0.14 added reactive rendering, input method (IME) support, hot reloading, time-travel debugging, headless and end-to-end testing, incremental markdown parsing with image support, concurrent image decoding, and a `transparent` window setting. — [iced CHANGELOG](https://github.com/iced-rs/iced/blob/master/CHANGELOG.md)
- The 0.14 changelog has no accessibility or AccessKit entry. In April 2025 Narrator "can't see into the window". — [iced CHANGELOG](https://github.com/iced-rs/iced/blob/master/CHANGELOG.md); [boringcactus survey](https://www.boringcactus.com/2025/04/13/2025-survey-of-rust-gui-libraries.html)
- Layer-shell is not in iced or winit: "xdg-shell is all that winit and iced support". The third-party exwlshelleventloop project (`iced_layershell` 0.19.1, with a newer `iced_exwlshell` binding) adds `wlr-layer-shell`, session lock and popups by routing shell actions through the app's `Message` type. — [exwlshelleventloop README](https://github.com/waycrate/exwlshelleventloop)
- libcosmic is not published on crates.io. cosmic-launcher depends on it by git, with `winit` and `wayland` features, and describes itself as a "Layer Shell frontend for pop-os/launcher". — [cosmic-launcher Cargo.toml](https://github.com/pop-os/cosmic-launcher/blob/master/Cargo.toml); [cosmic-launcher README](https://github.com/pop-os/cosmic-launcher)
- Gauntlet, a cross-platform Raycast-style launcher, used a private fork of iced 0.13.1 and is now "no longer being developed". It rated Linux X11 and macOS M1 as official, and Wayland, Windows and macOS Intel as best-effort. — [Gauntlet README](https://github.com/project-gauntlet/gauntlet); [Gauntlet Cargo.toml](https://github.com/project-gauntlet/gauntlet/blob/main/Cargo.toml)

#### egui / eframe
- egui 0.38.0 shipped 2026-12-01 and is titled "`egui::EmbeddedView`", a feature for placing native views above or below egui's surface. — [egui CHANGELOG](https://github.com/emilk/egui/blob/main/CHANGELOG.md)
- 0.37.0 (2026-10-15) added colour emoji and runtime system-font loading. 0.35.0 (2026-06-25) overhauled IME composition visuals. AccessKit has been an unconditional dependency since 0.34 (2026-03-26). — [egui CHANGELOG](https://github.com/emilk/egui/blob/main/CHANGELOG.md)
- April 2025 survey: Narrator sees the text but the text field "feels janky"; IME composes but Tab is eaten; "a perfectly reasonable choice" if IME is not needed. (Older, predates the 2026 IME work.) — [boringcactus survey](https://www.boringcactus.com/2025/04/13/2025-survey-of-rust-gui-libraries.html)
- `egui_virtual_list` 0.13.0 (2026-10-19) provides virtualised lists as a third-party crate. — [crates.io](https://crates.io/crates/egui_virtual_list)
- AccessKit's design suits immediate-mode toolkits "as long as they can provide a stable ID for each UI element". Its adapters cover Windows UI Automation, macOS NSAccessibility and Unix AT-SPI at "rough feature parity". — [AccessKit README](https://github.com/AccessKit/accesskit)

#### Slint
- Slint is triple-licensed. The Royalty-free licence permits proprietary desktop, mobile and web apps at no cost if you show the `AboutSlint` widget or the Slint badge on a public page. It excludes embedded systems. GPLv3 and paid commercial licences are the alternatives. — [Slint LICENSE.md](https://github.com/slint-ui/slint/blob/master/LICENSE.md); [Royalty-free licence text](https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md)
- The Royalty-free licence also forbids distributing an application "that exposes the APIs, in part or in total, of the Software". — [Royalty-free licence text](https://github.com/slint-ui/slint/blob/master/LICENSES/LicenseRef-Slint-Royalty-free-2.0.md)
- April 2025 survey: Narrator "works perfectly"; IME gives correct final text but shows missing glyphs during composition. (Older source.) — [boringcactus survey](https://www.boringcactus.com/2025/04/13/2025-survey-of-rust-gui-libraries.html)

#### Dioxus, Blitz, Freya
- Dioxus desktop renders through a webview by default. The WGPU renderer is still labelled "experimental" in the README. — [Dioxus README](https://github.com/DioxusLabs/dioxus)
- Blitz describes itself as "beta": "usable for making apps if you are an early adopter and willing to live on the bleeding edge. But there are also still many bugs and missing features". — [Blitz README](https://github.com/DioxusLabs/blitz)
- Dioxus offers "Subsecond Rust hot-patching" via the experimental `dx serve --hotpatch`. — [Dioxus README](https://github.com/DioxusLabs/dioxus)
- Freya (Skia-based) ships a `VirtualScrollView` component and an animation API. In April 2025 it was judged "not quite ready for serious use yet, but … definitely promising". — [Freya README](https://github.com/marc2332/freya); [boringcactus survey](https://www.boringcactus.com/2025/04/13/2025-survey-of-rust-gui-libraries.html)

#### Xilem/Masonry, Makepad, Floem
- Xilem and Masonry call themselves "an experimental high-level architecture". They build on winit, Vello, Parley and AccessKit. The last crates.io release was 0.4.0 on 2025-10-29. — [Xilem README](https://github.com/linebender/xilem); [crates.io](https://crates.io/crates/xilem)
- Linebender is still active: its blog has posts dated through 2026-11-21, and `vello` 0.12.0 and `parley` 0.13.0 were released in November 2026. — [Linebender blog](https://linebender.org/blog/); [crates.io vello](https://crates.io/crates/vello); [crates.io parley](https://crates.io/crates/parley)
- Makepad's README now positions it as "an AI-accelerated application and game development environment". The last `makepad-widgets` release on crates.io is 1.0.0 from May 2025. In April 2025 Narrator could not see its window content. — [Makepad README](https://github.com/makepad/makepad); [crates.io](https://crates.io/crates/makepad-widgets); [boringcactus survey](https://www.boringcactus.com/2025/04/13/2025-survey-of-rust-gui-libraries.html)
- Floem's last crates.io release is 0.2.0 from November 2024, and the README says "still maturing". In April 2025 Narrator saw no text and IME would not start. — [crates.io](https://crates.io/crates/floem); [Floem README](https://github.com/lapce/floem); [boringcactus survey](https://www.boringcactus.com/2025/04/13/2025-survey-of-rust-gui-libraries.html)

#### Native UI per platform with a shared Rust core
- The brief's premise that Raycast went native-per-platform for its cross-platform rewrite is contradicted by Raycast's own post. Raycast 2.0 is one React + TypeScript frontend in WKWebView and WebView2, hosted by a Swift/AppKit shell on macOS and a C#/.NET 8/WPF shell on Windows. A long-lived Node process holds business logic and extensions, and Rust is used for the data layer and file indexer. — [Raycast blog, 2026-05-14](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast)
- Raycast's reasons against fully native: "Maintaining two separate native UI stacks would mean twice the work without moving any faster", and WinUI 3 was judged a risky, young framework. Flutter, Qt and React Native for Desktop were ruled out early. — [Raycast blog](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast)
- `look` is a working example of the hybrid: SwiftUI on macOS over a C ABI (`bridge/ffi`) to the Rust core, and GPUI on Windows and Linux. "The macOS SwiftUI app is the design source of truth." — [look architecture doc](https://github.com/kunkka19xx/look/blob/main/docs/architecture.md)
- Binding crates for the native route are current: `objc2` 0.6.5 (2026-10-05), `windows` 0.101.0 (2026-11-30), `gtk4` 0.11.5 (2026-09-20), `libadwaita` 0.9.2, `relm4` 0.11.0, `cxx-qt` 0.10.0. — [objc2](https://crates.io/crates/objc2); [windows](https://crates.io/crates/windows); [gtk4](https://crates.io/crates/gtk4); [libadwaita](https://crates.io/crates/libadwaita); [relm4](https://crates.io/crates/relm4); [cxx-qt](https://crates.io/crates/cxx-qt)
- There is no usable WinUI 3 crate: `windows-app` on crates.io is a 0.0.0 placeholder from 2021. — [crates.io](https://crates.io/crates/windows-app)
- April 2025 survey on native bindings: GTK4 on Windows was invisible to Narrator ("I would have to lower my standards a lot"), and the cxx-qt sample "wouldn't link". (Older, Windows-only test.) — [boringcactus survey](https://www.boringcactus.com/2025/04/13/2025-survey-of-rust-gui-libraries.html)
- cxx-qt lets Rust implement `QObject` subclasses usable from QML, and is CI-tested on Linux, Windows, macOS and WebAssembly. — [cxx-qt README](https://github.com/KDAB/cxx-qt)

### Inferences
- A webview UI makes the preview pane nearly free: images, PDF, highlighted code, markdown, audio and video are all built into the engine. The cost is a memory floor of roughly 50 MB per WebView (Raycast's baseline) and a Linux experience tied to WebKitGTK. With Tauri, Linux is the second-class OS.
- With a pre-created hidden window, the <50 ms show target looks reachable on a webview: the API call is microseconds and the remainder is OS animation. The risk is throttling of hidden webviews, so the first frame after show may be stale unless the Raycast-style workarounds are applied.
- GPUI is the only Rust-native toolkit with evidence of a shipping launcher on all three OSes (look), plus virtual lists, markdown and syntax highlighting ready-made. Its risks are supply-chain ones: a stale crates.io release, snapshot crates or forks, and no stability promise. The announced standalone repository may fix this, but had not shipped at the time of research.
- Iced makes Windows and macOS second-class for accessibility (no AccessKit as of 0.14) and has a slow release cadence. Layer-shell support lives outside the main project.
- egui 0.38's EmbeddedView is the only first-party "embed a native view" feature found in a Rust-native toolkit. It could host Quick Look or a wry webview for previews, but it shipped the day before this research and is unproven.
- Slint's royalty-free clause against exposing Slint APIs could matter if plugins are ever allowed to drive UI directly. This needs a legal read.
- Fully native per-OS UI gives the best fidelity on each OS but triples the UI work. Raycast, with a funded team, judged even two stacks too costly. The look hybrid (native on one OS, GPUI on the other two) is a middle path.

### Gaps
- No published hotkey-to-visible latency or per-keystroke frame time was found for any toolkit. The only launcher-shaped numbers are the Tauri prewarm figures above and look's targets (not measurements).
- No measured cold-start, idle-memory or binary-size numbers were found for GPUI, iced, egui or Slint apps.
- Per-engine numbers (WebView2 vs WKWebView vs WebKitGTK) were not found. A July 2026 blog figure of 380 ms vs 1,420 ms cold start (Tauri vs Electron) appeared in search results, but its source page and method could not be confirmed.
- Not verified this session: RTL and emoji quality per toolkit; whether iced and Slint have built-in list virtualisation; GIF support per toolkit; Slint live-preview tooling; Qt licensing terms for a cxx-qt app; whether gpui-component includes a webview element.
- A claim that Zed paused community-facing GPUI work in February 2026 appeared only in a third-party summary and was not confirmed.
- The contents of the 2026 Linebender status posts were not read, so Xilem's current roadmap is unknown.
- Blur, rounded-corner and transparency support was only confirmed for Tauri (window-vibrancy), iced (`transparent` setting) and GPUI (via look's custom work).

---

## 2. Which launchers use which stack, and what they report

### Takeaway
Shipping launchers split three ways: native per-OS toolkits (Raycast v1, PowerToys, Vicinae, GTK launchers), webviews (Raycast 2.0, Ueli, Flare), and Rust-native GPU toolkits (look, Loungy, Gauntlet, COSMIC). Published performance data is sparse, and three of the open-source Rust attempts (Loungy, Gauntlet, Flare) are now unmaintained.

### Cited Findings

| Launcher | UI stack | Platforms | Status and reported numbers | Source |
|---|---|---|---|---|
| Raycast v1 | Swift/AppKit; extensions in Node workers rendering to native AppKit | macOS | Memory "around 200–300 MB" | [Raycast blog 2026](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast); [Raycast API blog 2023](https://raycast.com/blog/how-raycast-api-extensions-work) |
| Raycast 2.0 | React/TS in WKWebView and WebView2; Swift/AppKit and C#/.NET 8/WPF shells; Node backend; Rust data layer and indexer | macOS, Windows | 350–450 MB "in a similar scenario", "not final"; no latency figures published | [Raycast blog 2026](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast) |
| look | Rust core; SwiftUI on macOS; GPUI on Windows and Linux | macOS, Windows, Linux | Active; targets only (see below); GPLv3 | [look README](https://github.com/kunkka19xx/look) |
| Loungy | GPUI | macOS, rough Linux | "Not in active development" | [Loungy README](https://github.com/MatthiasGrandl/Loungy) |
| Gauntlet | Forked iced 0.13.1; Deno plugin runtime; React reconciler | Linux X11, macOS (official); Wayland, Windows (best-effort) | "No longer being developed" | [Gauntlet README](https://github.com/project-gauntlet/gauntlet) |
| Flare | Tauri 2 + SvelteKit | Linux (AppImage) | "No longer actively maintained" | [Flare README](https://github.com/ByteAtATime/flare); [package.json](https://github.com/ByteAtATime/flare/blob/main/package.json) |
| Vicinae | QtQuick/QML + C++; React/TS extensions | Linux | Active; GPL-3.0 | [Vicinae AGENTS.md](https://github.com/vicinaehq/vicinae/blob/main/AGENTS.md); [LinuxLinks](https://www.linuxlinks.com/vicinae-native-launcher-desktop/) |
| PowerToys Command Palette | Windows App SDK with AOT compilation (the post does not name WinUI 3 or C# in its body) | Windows | See AOT numbers below | [Microsoft DevBlogs, 2025-08-13](https://devblogs.microsoft.com/commandline/powertoys-0-93-is-here-faster-command-palette-new-dashboard-ux-and-more/) |
| Sol | React Native macOS 0.81.6 | macOS | Active | [Sol package.json](https://github.com/ospfranco/sol/blob/main/package.json) |
| Ueli | Electron 45, React 19, Fluent UI | Windows, macOS, Linux | Active; binaries unsigned "due to cost reasons" | [Ueli package.json](https://github.com/oliverschwendener/ueli/blob/main/package.json); [Ueli README](https://github.com/oliverschwendener/ueli) |
| Wox | "Fully native GPU rendering" (framework not named) | Windows, macOS, Linux | "~150 MB of memory" in everyday use; v2.5.0 in November 2026 | [Wox README](https://github.com/Wox-launcher/Wox) |
| anyrun | GTK4 + Rust, gtk4-layer-shell | Linux Wayland only | Active | [anyrun README](https://github.com/anyrun-org/anyrun) |
| walker | GTK4 + Rust, gtk4-layer-shell, separate `elephant` backend service | Linux | Active; GPLv3 | [walker README](https://github.com/abenz1267/walker) |
| onagre | iced + pop-launcher | Linux X11 and Wayland | n/a | [onagre README](https://github.com/onagre-launcher/onagre) |
| cosmic-launcher | libcosmic (iced fork), layer-shell | Linux (COSMIC) | Active | [cosmic-launcher README](https://github.com/pop-os/cosmic-launcher) |
| Flow Launcher | Windows-only; plugins in .NET, Python, Node | Windows | Active | [Flow Launcher README](https://github.com/Flow-Launcher/Flow.Launcher) |

- Raycast 2.0 memory breakdown with the main window hidden: WebContent about 120–200 MB, Node backend about 150–200 MB, Swift shell about 40 MB, WebKit GPU process about 18 MB, WebKit networking about 12 MB. — [Raycast blog](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast)
- Raycast 2.0 tears down inactive windows more aggressively to save memory, "so cold opens have a short delay", and the team is working on grace periods to keep windows warm. — [Raycast blog](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast)
- Raycast 2.0 was reported out of beta in August 2026, replacing v1 as the main desktop version. The Windows public beta was reported in November 2025. (Secondary sources.) — [AlternativeTo, Aug 2026](https://alternativeto.net/news/2026/8/raycast-2-0-is-officially-out-of-beta-with-a-new-interface-and-cross-platform-support/); [AlternativeTo, Nov 2025](https://alternativeto.net/news/2025/11/raycast-for-windows-launches-public-beta-with-native-search-and-extension-support)
- PowerToys 0.93 enabled AOT compilation in the Windows App SDK for Command Palette. Microsoft reports startup memory down 15%, load time down 40%, built-in extension load time down 70% (846.8 ms to 246.8 ms), and install size down about 55% (121 MB to 53.6 MB). Method and hardware are not given. — [Microsoft DevBlogs](https://devblogs.microsoft.com/commandline/powertoys-0-93-is-here-faster-command-palette-new-dashboard-ux-and-more/)
- look states its performance targets (not measurements): "launcher appearance under ~50 ms perceived latency, query update under ~10 ms for top-N from memory, near-zero idle CPU, stable memory footprint". — [look architecture doc](https://github.com/kunkka19xx/look/blob/main/docs/architecture.md)
- Flare's author on why it failed: "always dogfood your projects. I never used Flare as my daily driver, and that disconnect showed", plus "architectural decisions I'd do very differently today". — [Flare README](https://github.com/ByteAtATime/flare)
- Loungy's author now points users to Gauntlet and Vicinae because "they already have a working plugin system". Flare's author points to Vicinae. — [Loungy README](https://github.com/MatthiasGrandl/Loungy); [Flare README](https://github.com/ByteAtATime/flare)
- Vicinae's Show HN post said it used Qt Widgets, while the current repository says QtQuick with QML. The sources conflict, which suggests a migration. — [Show HN](https://hn.svelte.dev/item/45188116); [Vicinae AGENTS.md](https://github.com/vicinaehq/vicinae/blob/main/AGENTS.md)
- The brief lists walker as Go/GTK4. Its current README says "built with GTK4 and Rust", with a separate `elephant` service and a Protocol Buffers build dependency. — [walker README](https://github.com/abenz1267/walker)

### Inferences
- The most durable cross-platform launchers either have funding (Raycast, PowerToys) or narrow their platform scope (Vicinae, anyrun and walker on Linux; Flow on Windows). Solo three-OS efforts tend to stall, which argues for the option with the least per-OS UI work.
- Raycast's memory rose 50–75% moving from native to webview. For a product that sells on being lightweight, this is the main cost of the webview route.
- look is the closest existing match to the target product and architecture. Its codebase and docs are worth a direct study before committing to a stack.

### Gaps
- Flow Launcher's WPF/.NET UI stack was not confirmed from a source this session; only its Windows-only scope and plugin languages were.
- Wox's underlying UI framework is not named in its README.
- No latency or memory figures were found for Vicinae, anyrun, walker, onagre, cosmic-launcher, Sol, Ueli or Flow Launcher.
- `rustcast` (an iced-based macOS launcher that appeared in search results) could not be fetched.
- No independent benchmark of any launcher was found; every number above is self-reported.

---

## 3. Windowing details for a launcher

### Takeaway
Every OS needs platform-specific window code that the cross-platform crates do not cover: an NSPanel on macOS, tool-window styles and a foreground workaround on Windows, and layer-shell on Wayland with a separate fallback for GNOME. Keeping the window created and hidden is the standard way to hit the show-latency target.

### Cited Findings
- winit's latest stable is 0.30.13 (2026-03-02). The 0.31 line has been in beta since November 2025 (beta.4 on 2026-10-24). tao is at 0.38.0 (2026-11-24). — [crates.io winit](https://crates.io/crates/winit); [crates.io tao](https://crates.io/crates/tao)
- winit's scope is abstracting "the common features available everywhere"; platform-specific features are second-tier and maintained by whoever submitted them. — [winit FEATURES.md](https://github.com/rust-windowing/winit/blob/master/FEATURES.md)
- winit (and therefore iced, egui and others built on it) only speaks `xdg-shell` on Wayland; layer-shell requires a different event loop. — [exwlshelleventloop README](https://github.com/waycrate/exwlshelleventloop)

#### macOS
- `tauri-nspanel` 2.1.1 (2026-10-08) converts a Tauri window into an `NSPanel` or builds one, with floating level, `can_become_key_window`, and explicit main-thread handling. — [tauri-nspanel README](https://github.com/ahkohd/tauri-nspanel); [crates.io](https://crates.io/crates/tauri-nspanel)
- Tauri issue #9557, "Window cannot join other spaces and cannot be drawn over fullscreen apps", has been open since April 2024 with no fix recorded on the page. Plain `alwaysOnTop` plus `visibleOnAllWorkspaces` is not enough. — [tauri#9557](https://github.com/tauri-apps/tauri/issues/9557)
- Raycast keeps its window "ordered to front but kept at `alphaValue = 0`", disables WebKit's occlusion detection, triggers rendering in a `requestAnimationFrame` just before showing, and keeps the WKWebView frame at the expanded size even when the window is compact. — [Raycast blog](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast)
- look only orders its window out and back in, never recreating it. It animates content, not the window, because "animating the window would mean touching the `makeKeyAndOrderFront` path that the Cmd+Space cold-login bug lives in". — [look architecture doc](https://github.com/kunkka19xx/look/blob/main/docs/architecture.md)
- look found that re-compositing an `NSVisualEffectView` or `NSGlassEffectView` inside a global animation transaction "flickers the whole window on every keypress". — [look architecture doc](https://github.com/kunkka19xx/look/blob/main/docs/architecture.md)
- The remaining perceived delay on a pre-warmed macOS show is dominated by the window fade animation. — [dev.to/tinyforge](https://dev.to/tinyforge/tauri-cold-launch-was-1s-heres-how-i-got-it-to-feel-instant-32lh)

#### Windows
- Raycast's WPF shell uses acrylic blur-behind with a custom title bar, controls initialisation to avoid a white flash, and gives each window its own WebView2 environment. — [Raycast blog](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast)
- A Tauri commit reverted a Windows fix because it caused white flashes on show and restore, so this is a known regression area. (Via search summary.) — [tauri commit f22ea29](https://www.github.com/tauri-apps/tauri/commit/f22ea2998619cc09c2d426f7b42211a80eed578e)
- look builds its own frosted backdrop on Windows because "the DWM window backdrop blurs the whole window". — [look architecture doc](https://github.com/kunkka19xx/look/blob/main/docs/architecture.md)

#### Linux
- gtk4-layer-shell lists layer-shell as supported on wlroots compositors (Sway), Smithay compositors (COSMIC), Mir and KDE Plasma, and as not supported on "Gnome-on-Wayland" or any X11 desktop. — [gtk4-layer-shell README](https://github.com/wmww/gtk4-layer-shell)
- One secondary page claims Mutter 47 added experimental layer-shell and GNOME 49 moved it closer to mainline. This conflicts with the gtk4-layer-shell README and was not confirmed. — [awob docs](https://jmylchreest.github.io/awob/getting-started/gnome); contradicted by [gtk4-layer-shell README](https://github.com/wmww/gtk4-layer-shell)
- A Rofi user reported crashes under GNOME 48's Wayland session, the failure mode a layer-shell-only launcher would hit. (Via search summary; the source URL is a mirror.) — [Unix StackExchange mirror](https://backiee.wasmer.app/https_unix_stackexchange_com/q/800865)
- Rust options for layer-shell: `gtk4-layer-shell` 0.9.0 (2026-11-21), `smithay-client-toolkit` 0.21.1 (2026-07-23), `layershellev` 0.19.1 and `iced_layershell` 0.19.1. — [gtk4-layer-shell](https://crates.io/crates/gtk4-layer-shell); [smithay-client-toolkit](https://crates.io/crates/smithay-client-toolkit); [layershellev](https://crates.io/crates/layershellev)
- look injects float and no-border window rules automatically on i3, Sway and Hyprland, in place of layer-shell. — [look README](https://github.com/kunkka19xx/look)
- anyrun has a known issue where it "refuses to close" on some NVIDIA driver versions unless `GSK_RENDERER=ngl` is set. — [anyrun README](https://github.com/anyrun-org/anyrun)

### Inferences
- The launcher needs a small per-OS window module regardless of toolkit: NSPanel subclass via objc2 on macOS, Win32 extended styles via the `windows` crate, and a layer-shell surface on Wayland. Toolkits that own the event loop (GPUI, iced, egui via winit) make the Wayland part harder than toolkits that expose the native handle.
- GNOME is the Linux desktop most likely to be second-class: no confirmed layer-shell, so the fallback is an ordinary toplevel the compositor positions.
- Hidden webviews get throttled on both macOS and Windows, so a webview launcher must explicitly force a render before or at show time.

### Gaps
- Windows specifics (`WS_EX_TOOLWINDOW`, `WS_EX_NOACTIVATE`, `SetForegroundWindow` restrictions and workarounds) were not researched from sources. The [SetForegroundWindow reference](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow) was confirmed reachable but not read.
- No sources were found on showing the window on the active monitor or Space, hide-on-blur behaviour, or mixed-DPI handling, beyond Loungy's note that multi-display positioning was "wonky".
- Current Mutter layer-shell status needs checking against GNOME release notes.
- Which compositors implement layer-shell today could not be read from wayland.app (the support matrix needs JavaScript).

---

## 4. Global hotkeys

### Takeaway
`global-hotkey` covers Windows, macOS and X11 but not Wayland. On Wayland the choice is between the GlobalShortcuts portal (uneven compositor support), reading evdev directly (needs group membership), or asking the user to bind a CLI toggle in their compositor, which is what existing launchers do.

### Cited Findings
- `global-hotkey` 0.10.0 (2026-11-09) supports "Windows, macOS, Linux (X11 Only)". It needs a Win32 event loop on the creating thread on Windows, and creation on the main thread on macOS. — [global-hotkey README](https://github.com/tauri-apps/global-hotkey); [crates.io](https://crates.io/crates/global-hotkey)
- `tauri-plugin-global-shortcut` is at 2.4.1, with 3.0.0-alpha.3 published 2026-10-14. — [crates.io](https://crates.io/crates/tauri-plugin-global-shortcut)
- `rdev` 0.5.3 was last released 2023-06-26. — [crates.io](https://crates.io/crates/rdev)
- `handy-keys` 0.3.5 (2026-11-14) supports modifier-only hotkeys and blocks registered hotkeys from reaching other apps. Requirements per OS:
  - macOS: accessibility permission.
  - Windows: low-level keyboard hooks, no special permission.
  - Linux: reads `/dev/input/event*` directly, so it works on Wayland, X11 and the console, but the user must be in the `input` group. Blocking additionally needs write access to `/dev/uinput`.
  - — [handy-keys README](https://github.com/handy-computer/handy-keys); [crates.io](https://crates.io/crates/handy-keys)
- `ashpd` 0.14.3 (2026-11-21) includes a `global_shortcuts` module for the portal. — [crates.io](https://crates.io/crates/ashpd); [docs.rs source](https://docs.rs/crate/ashpd/latest/source/src/desktop/global_shortcuts.rs)
- The portal spec is at version 2. Apps create a session, bind shortcuts to it, and receive `Activated` and `Deactivated` signals. — [xdg-desktop-portal docs](https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.GlobalShortcuts.html)
- Portal support by desktop, from mixed-date secondary sources:
  - KDE Plasma: supported and the most established.
  - GNOME: reported implemented in GNOME 48.
  - Hyprland: supported, but a 2024 post says it ignores the app's preferred default trigger.
  - Sway and other wlroots compositors: not supported as of the 2024 source.
  - COSMIC: reported unsupported in an older issue.
  - niri: unconfirmed.
  - — [GNOME issue tracker](https://gitlab.gnome.org/GNOME/xdg-desktop-portal-gnome/-/issues/85); [This Week in GNOME #189](https://thisweek.gnome.org/posts/2025/02/twig-189); [xfwl4 issue](https://gitlab.xfce.org/xfce/xfwl4/-/issues/93); [dec05eba, 2024](https://dec05eba.com/2024/03/29/wayland-global-hotkeys-shortcut-is-mostly-useless/)
- How shipping launchers handle Wayland:
  - Gauntlet: "Global shortcut may not be supported… Please use CLI command instead, and invoke it using window manager specific approach" (`gauntlet open`).
  - Flare: re-running the binary toggles the window, bound in the compositor config (`bind = ALT, Space, exec, …` on Hyprland).
  - look: registers `Alt+Space` automatically on i3, Sway and Hyprland.
  - — [Gauntlet README](https://github.com/project-gauntlet/gauntlet); [Flare README](https://github.com/ByteAtATime/flare); [look README](https://github.com/kunkka19xx/look)
- Default launcher shortcuts in the wild: Gauntlet uses Cmd+Space on macOS, Alt+Space on Windows and Super+Space on X11; look uses Cmd+Space on macOS and Alt+Space elsewhere. — [Gauntlet README](https://github.com/project-gauntlet/gauntlet); [look architecture doc](https://github.com/kunkka19xx/look/blob/main/docs/architecture.md)
- Loungy hit a mismatch between GPUI key events and the Tauri hotkey crate: "GPUI doesn't report raw keycodes, while the Tauri hotkey manager uses raw keycodes". — [Loungy README](https://github.com/MatthiasGrandl/Loungy)
- Vicinae has proposed its own `vicinae-hotkey-v1` Wayland protocol to KDE. Only the thread title was seen. — [KDE Discuss](https://discuss.kde.org/t/vicinae-hotkey-v1-wayland-protocol-implementation/49031)

### Inferences
- A layered Linux strategy is needed: X11 grab via `global-hotkey`; the portal via `ashpd` where available; and always a `toggle` CLI subcommand as the documented fallback.
- Double-tap modifier hotkeys cannot be expressed through `RegisterHotKey`-style APIs, so they need a key-event listener: an event tap on macOS (accessibility permission), a low-level hook on Windows, and evdev on Linux. `handy-keys` is the only maintained crate found that advertises modifier-only shortcuts.
- The Wayland hotkey story makes Linux second-class for first-run experience under any toolkit choice.

### Gaps
- How to take over Cmd+Space from Spotlight, and the Win key or Alt+Space on Windows, was not found in any source read. look mentions a "Cmd+Space cold-login bug" without detail.
- The [RegisterHotKey reference](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey) was confirmed reachable but not read.
- The portal support matrix rests on secondary and partly outdated sources. GNOME 48+, COSMIC and niri status should be re-checked against release notes.
- Whether `global-hotkey` 0.8–0.10 added any portal support could not be confirmed; the changelog entries were truncated, and the README still says X11 only.

---

## 5. Tray, autostart, single instance and CLI-toggle IPC

### Takeaway
This layer is well served by maintained crates, mostly from the Tauri team and usable without Tauri. The main choices are the Linux tray backend and the macOS autostart mechanism.

### Cited Findings
- `tray-icon` 0.27.0 and `muda` 0.22.0 were both released 2026-11-25. — [crates.io tray-icon](https://crates.io/crates/tray-icon); [crates.io muda](https://crates.io/crates/muda)
- tray-icon has two Linux backends: the default GTK 3 AppIndicator (`libappindicator` or `libayatana-appindicator`), and a `ksni` feature using the StatusNotifierItem D-Bus interface, which needs no GTK system libraries and runs its own worker thread. — [tray-icon README](https://github.com/tauri-apps/tray-icon)
- On macOS the tray icon must be created on the main thread with an event loop running. — [tray-icon README](https://github.com/tauri-apps/tray-icon)
- `auto-launch` 0.6.0 (2026-01-10) supports Windows, macOS and Linux. macOS offers three modes (Launch Agent plist by default, AppleScript, or SMAppService on macOS 13+). Linux offers XDG autostart `.desktop` files (default) or systemd user services. — [auto-launch README](https://github.com/zzzgydi/auto-launch); [crates.io](https://crates.io/crates/auto-launch)
- `smappservice-rs` 0.1.3 wraps `SMAppService` for login items, agents and daemons, and requires macOS 13+. Its last release was May 2025. — [smappservice-rs README](https://github.com/gethopp/smappservice-rs); [crates.io](https://crates.io/crates/smappservice-rs)
- look notes that "Autostart via `.desktop` files only works on full DEs (GNOME, KDE)"; on standalone window managers the user adds it manually. — [look README](https://github.com/kunkka19xx/look)
- `tauri-plugin-single-instance` 2.5.5 uses D-Bus on Linux: Flatpak and Snap packages must set `DBUS_ID` if the Tauri identifier differs from the package ID. — [plugin README](https://github.com/tauri-apps/plugins-workspace/tree/v2/plugins/single-instance); [crates.io](https://crates.io/crates/tauri-plugin-single-instance)
- The standalone `single-instance` crate was last released in December 2021. — [crates.io](https://crates.io/crates/single-instance)
- `interprocess` 2.4.11 (2026-11-30) provides cross-platform local sockets, implemented with named pipes on Windows and Unix domain sockets elsewhere. — [interprocess README](https://github.com/kotauskas/interprocess); [crates.io](https://crates.io/crates/interprocess)
- `zbus` 6.6.0 (2026-11-30) is the pure-Rust D-Bus implementation, also used by AccessKit's Unix adapter. — [crates.io](https://crates.io/crates/zbus); [AccessKit README](https://github.com/AccessKit/accesskit)
- Both Flare ("To toggle the visibility of the window, simply run it again") and Gauntlet (`gauntlet open`) use a second-invocation CLI as the toggle mechanism. — [Flare README](https://github.com/ByteAtATime/flare); [Gauntlet README](https://github.com/project-gauntlet/gauntlet)

### Inferences
- One local socket (via `interprocess`) can serve both single-instance detection and the CLI toggle on all three OSes, without requiring D-Bus.
- The `ksni` tray backend avoids pulling GTK 3 into a non-GTK app, which matters for GPUI, iced or egui builds.
- SMAppService is the modern macOS path and is available in two crates; the Launch Agent default in `auto-launch` is the legacy route.

### Gaps
- Tray behaviour on GNOME (which needs an extension for StatusNotifierItem) was not researched.
- How `auto-launch` registers on Windows (registry key or startup folder) was not confirmed from the README excerpt.
- No source was found on MSIX or Flatpak-sandbox autostart handling.

---

## 6. Clipboard history

### Takeaway
No single crate covers all formats plus change notification on all three OSes including Wayland. The practical design is per-OS capture code, SQLite storage, and strict handling of the "concealed" markers each OS defines. Wayland capture depends on the data-control protocol, which not every compositor offers.

### Cited Findings

#### Capture crates
| Crate | Version (date) | Coverage | Source |
|---|---|---|---|
| arboard | 3.7.0 (2026-10-15) | Text and images; maintained by 1Password; Linux defaults to X11, Wayland behind the `wayland-data-control` feature | [README](https://github.com/1Password/arboard); [crates.io](https://crates.io/crates/arboard) |
| clipboard-rs | 0.3.5 (2026-06-30) | Text, HTML, RTF, image (PNG), file list, and change watching on Windows, macOS and Linux X11 only | [README](https://github.com/ChurchTao/clipboard-rs); [crates.io](https://crates.io/crates/clipboard-rs) |
| wl-clipboard-rs | 0.9.5 (2026-10-26) | Wayland only; requires `ext-data-control` or `wlr-data-control` | [README](https://github.com/YaLTeR/wl-clipboard-rs); [crates.io](https://crates.io/crates/wl-clipboard-rs) |
| clipboard-master | 4.1.0 (2026-10-23) | Change notification only | [README](https://github.com/DoumanAsh/clipboard-master); [crates.io](https://crates.io/crates/clipboard-master) |
| copypasta | 0.10.2 (2025-04-25) | n/a | [crates.io](https://crates.io/crates/copypasta) |
| smithay-clipboard | 0.7.3 (2025-11-02) | n/a | [crates.io](https://crates.io/crates/smithay-clipboard) |

- clipboard-master's mechanisms: a dummy window receiving clipboard messages on Windows; `x11_clipboard` and `wl-clipboard-rs` on Linux; and polling `NSPasteboard::changeCount` on macOS "as there is no event notification". — [clipboard-master README](https://github.com/DoumanAsh/clipboard-master)
- arboard warns that the data-control protocol extensions "are not supported by all Wayland compositors", and recommends XWayland as the fallback. — [arboard README](https://github.com/1Password/arboard)
- anyrun, a Wayland-native launcher, uses data-control for its clipboard handling. — [anyrun README](https://github.com/anyrun-org/anyrun)

#### Concealed and transient markers
- macOS (nspasteboard.org convention):
  - `org.nspasteboard.TransientType`: "should not be recorded or displayed in a pasteboard history".
  - `org.nspasteboard.ConcealedType`: obfuscate on screen; "Avoid recording it to a file, or consider encrypting it".
  - `org.nspasteboard.AutoGeneratedType`: "probably should not be recorded".
  - `org.nspasteboard.source`: the source app's bundle ID.
  - Legacy types to honour as well: `com.agilebits.onepassword`, `de.petermaurer.TransientPasteboardType`, `com.typeit4me.clipping`.
  - — [nspasteboard.org](https://nspasteboard.org/)
- Windows registered formats:
  - `ExcludeClipboardContentFromMonitorProcessing`: any data in this format excludes the item from history and sync.
  - `CanIncludeInClipboardHistory`: a DWORD of 0 excludes from history.
  - `CanUploadToCloudClipboard`: a DWORD of 0 excludes from cloud sync.
  - — [Microsoft Learn](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats)
- Linux: the MIME type `x-kde-passwordManagerHint` with value `secret` makes Klipper skip the entry. It is set by KeePassXC and KDE Wallet and honoured by Klipper and CopyQ. Adoption is uneven; Bitwarden was reported not to set it. (Via search summary.) — [KDE bug 458063](https://bugs.kde.org/show_bug.cgi?id=458063); [Bitwarden community](https://community.bitwarden.com/t/linux-prevent-passwords-from-being-stored-in-clipboard-manager-history/94231)
- Chrome on macOS writes the password as `public.utf8-plain-text` plus an empty `org.nspasteboard.ConcealedType`; Firefox later adopted the same approach. (Via search summary.) — [Mozilla bug 1801880](https://bugzilla.mozilla.org/show_bug.cgi?id=1801880)

#### macOS pasteboard privacy
- Apple previewed pasteboard privacy in macOS 15.4: `NSPasteboard` gained an `accessBehavior` property (always allow, never allow, or ask), and the general pasteboard's default is documented as asking on programmatic access. — [Apple docs](https://developer.apple.com/documentation/appkit/nspasteboard/accessbehavior-swift.enum/default.md); [Michael Tsai, 2025-05-12](https://mjtsai.com/blog/2025/05/12/pasteboard-privacy-preview-in-macos-15-4)
- New `detect` methods let an app check what kinds of data are present without reading the content and without warning the user. — [Michael Tsai](https://mjtsai.com/blog/2025/05/12/pasteboard-privacy-preview-in-macos-15-4)
- Whether the prompt is enforced in macOS 26 is unclear: a 2026 third-party article says it is announced but not enforced by default as of mid-2026, and a developer forum thread found no MDM setting in a macOS 26 beta. — [dev.to/jrw0ng](https://dev.to/jrw0ng/macos-tahoe-has-built-in-clipboard-history-heres-what-its-still-missing-for-developers-2026-4eko); [Apple forums](https://developer.apple.com/forums/thread/794560)
- macOS 26's Spotlight has a built-in clipboard history, and a forum post reports it hides items marked Concealed or Transient. — [Apple forums](https://developer.apple.com/forums/thread/794798)

#### Storage and secrets
- `rusqlite` 0.43.0 (2026-11-15), `sqlx` 0.9.1 (2026-11-18) and `redb` 5.0.0 (2026-11-18) are all current. — [rusqlite](https://crates.io/crates/rusqlite); [sqlx](https://crates.io/crates/sqlx); [redb](https://crates.io/crates/redb)
- `sled`'s last stable release is 0.34.7; its newest pre-release, 1.0.0-alpha.124, dates from October 2024. — [crates.io](https://crates.io/crates/sled)
- `keyring` 4.2.0 (2026-08-29) is the maintained wrapper over OS credential stores. — [crates.io](https://crates.io/crates/keyring); [keyring README](https://github.com/open-source-cooperative/keyring-rs)
- look stores app data in a single SQLite database and keeps clipboard history "shell-side and in-memory for current session". — [look architecture doc](https://github.com/kunkka19xx/look/blob/main/docs/architecture.md)

#### Pasting back
- `enigo` 0.6.1 (2025-08-28) simulates input on Windows, macOS and Linux X11 by default. Wayland and libei backends are "Experimental" and feature-gated because "there are currently some bugs". — [enigo README](https://github.com/enigo-rs/enigo); [crates.io](https://crates.io/crates/enigo)
- Flare's Wayland snippet expansion needs a udev rule granting access to keyboard event devices. — [Flare README](https://github.com/ByteAtATime/flare)
- Loungy used Swift (via swift-rs) to reach macOS accessibility APIs for autofill, and those features had no Linux implementation. — [Loungy README](https://github.com/MatthiasGrandl/Loungy)

### Inferences
- Use OS APIs directly (objc2 `NSPasteboard`, the `windows` crate with `AddClipboardFormatListener`, X11 XFixes, Wayland data-control) for capture of all formats. The general crates each miss something: arboard lacks HTML, RTF and file lists; clipboard-rs lacks Wayland.
- SQLite is the low-risk store, and FTS5 gives search over text entries. sled should be avoided on maintenance grounds.
- macOS polling means a clipboard manager will read the pasteboard programmatically many times a day. If Apple enforces the prompt, the app needs the user to grant "always allow"; use the `detect` methods to avoid needless reads.
- Paste-back on Wayland is the weakest link: there is no stable, unprivileged way to synthesise Ctrl+V, so Linux/Wayland is second-class for this feature.

### Gaps
- Whether GNOME's Mutter supports data-control (and therefore whether clipboard history can work on GNOME Wayland without a shell extension) could not be searched.
- Encryption at rest (SQLCipher via rusqlite features, `age`) was not researched from sources.
- Dedupe strategies and image-storage approaches used by existing clipboard managers were not researched.
- The [AddClipboardFormatListener reference](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-addclipboardformatlistener) was confirmed reachable but not read.
- The Windows concealed-format details beyond Microsoft's page (for example the "Clipboard Viewer Ignore" format) come from a search summary only.

---

## 7. File preview and thumbnails from Rust

### Takeaway
OS thumbnail services are reachable through maintained bindings, and pure-Rust renderers now cover images, SVG, PDF (hayro), code and markdown. Video frames and Office rendering still need a native dependency or an OS preview handler.

### Cited Findings

#### OS preview services
- `objc2-quick-look-thumbnailing` and `objc2-quick-look-ui` are both at 0.3.2 (2025-10-04) and are generated bindings in the objc2 project. — [thumbnailing](https://crates.io/crates/objc2-quick-look-thumbnailing); [quick-look-ui](https://crates.io/crates/objc2-quick-look-ui)
- The `windows` crate is at 0.101.0 (2026-11-30). — [crates.io](https://crates.io/crates/windows)
- egui 0.38 adds `EmbeddedView` for compositing a native view with egui's surface. — [egui CHANGELOG](https://github.com/emilk/egui/blob/main/CHANGELOG.md)
- window-vibrancy can reparent a caller-supplied `WKWebView` into a glass view's content view, showing that mixing native views with a Tauri window is supported at that level. — [window-vibrancy README](https://github.com/tauri-apps/window-vibrancy)

#### Rendering and extraction crates
| Need | Crate | Version (date) | Licence | Notes | Source |
|---|---|---|---|---|---|
| Raster images | image | 0.25.10 (2026-03-10) | MIT OR Apache-2.0 | n/a | [crates.io](https://crates.io/crates/image) |
| SVG | resvg | 0.50.0 (2026-11-11) | Apache-2.0 OR MIT | Now under Linebender | [crates.io](https://crates.io/crates/resvg) |
| PDF (pure Rust) | hayro | 0.9.0 (2026-11-02) | Apache-2.0 OR MIT | See below | [crates.io](https://crates.io/crates/hayro) |
| PDF (Pdfium) | pdfium-render | 0.9.6 (2026-11-21) | MIT OR Apache-2.0 | Binds Pdfium at run time | [crates.io](https://crates.io/crates/pdfium-render) |
| PDF (MuPDF) | mupdf | 0.8.0 (2026-06-22) | AGPL-3.0 | n/a | [crates.io](https://crates.io/crates/mupdf) |
| Code highlighting | syntect | 5.3.0 (2025-09-27) | MIT | n/a | [crates.io](https://crates.io/crates/syntect) |
| Code highlighting | tree-sitter-highlight | 0.27.2 (2026-11-07) | MIT | n/a | [crates.io](https://crates.io/crates/tree-sitter-highlight) |
| Markdown | pulldown-cmark | 0.13.6 (2026-10-30) | MIT | n/a | [crates.io](https://crates.io/crates/pulldown-cmark) |
| Markdown | comrak | 1.2.0 (2026-11-23) | BSD-2-Clause | n/a | [crates.io](https://crates.io/crates/comrak) |
| Audio decode and metadata | symphonia | 0.6.1 (2026-08-13) | MPL-2.0 | n/a | [crates.io](https://crates.io/crates/symphonia) |
| Video frames | ffmpeg-next | 9.1.0 (2026-11-11) | WTFPL (bindings) | n/a | [crates.io](https://crates.io/crates/ffmpeg-next) |
| Video and audio | gstreamer | 0.25.4 (2026-09-21) | MIT OR Apache-2.0 (bindings) | n/a | [crates.io](https://crates.io/crates/gstreamer) |
| Spreadsheets | calamine | 0.39.0 (2026-11-29) | MIT | n/a | [crates.io](https://crates.io/crates/calamine) |
| DOCX | docx-rs | 0.4.22 (2026-07-21) | MIT | n/a | [crates.io](https://crates.io/crates/docx-rs) |
| PDF text | pdf-extract | 0.12.1 (2026-09-16) | MIT | n/a | [crates.io](https://crates.io/crates/pdf-extract) |
| Multi-format extraction | kreuzberg | 4.10.4 (2026-09-21) | MIT | See below | [crates.io](https://crates.io/crates/kreuzberg) |
| Multi-format extraction | extractous | 0.3.0 (2024-12-21) | Apache-2.0 | No release in two years | [crates.io](https://crates.io/crates/extractous) |
| File-type sniffing | infer | 0.22.0 (2026-07-15) | MIT | n/a | [crates.io](https://crates.io/crates/infer) |

- hayro's README says it renders "almost any PDF that renders in other viewers like Chrome (PDFium) or Firefox (pdf.js)", backed by a regression suite of 1,600+ PDFs. It is read-only by design. Remaining weakness: "there are still many ways to trigger timeouts and OOM errors" on untrusted input. — [hayro README](https://github.com/LaurenzV/hayro)
- hayro had about 5.07 million downloads in the last 90 days, more than pdfium-render's 2.24 million. — [hayro](https://crates.io/crates/hayro); [pdfium-render](https://crates.io/crates/pdfium-render)
- pdfium-render can bind to a system Pdfium, a bundled dynamic library, or a statically linked build. Prebuilt binaries come from the `bblanchon/pdfium-binaries` project. — [pdfium-render README](https://github.com/ajrcarey/pdfium-render)
- kreuzberg's crates.io repository now points to `kreuzberg-lts`, and the main repository's README brands the project "Xberg", claiming 107 formats, OCR backends and MCP tooling. The rename's implications were not investigated. — [crates.io](https://crates.io/crates/kreuzberg); [kreuzberg repository](https://github.com/kreuzberg-dev/kreuzberg)
- Toolkit-side rendering: iced 0.14's markdown widget gained image support and incremental parsing; gpui-component offers "Native Markdown and HTML rendering, syntax highlighting". — [iced CHANGELOG](https://github.com/iced-rs/iced/blob/master/CHANGELOG.md); [gpui-component README](https://github.com/longbridge/gpui-component)
- look keeps one markdown reader in its Rust core, "Data only; each shell decides how a heading or a link looks", so previews render the same in the SwiftUI and GPUI shells. — [look architecture doc](https://github.com/kunkka19xx/look/blob/main/docs/architecture.md)

### Inferences
- A sensible split is: ask the OS for thumbnails first (Quick Look, the Windows shell image factory, freedesktop thumbnail cache), and fall back to pure-Rust renderers where the OS has nothing, chiefly on Linux.
- hayro removes the need to ship Pdfium for PDF previews, but untrusted PDFs should be rendered with a timeout and memory cap, ideally out of process.
- mupdf's AGPL licence rules it out for a closed-source product.
- Video preview is the hard case for non-webview toolkits: it needs FFmpeg or GStreamer (large native dependencies with their own licences) or an embedded native player view. A webview handles audio and video with no extra dependency.

### Gaps
- The official API pages for [QLThumbnailGenerator](https://developer.apple.com/documentation/quicklookthumbnailing/qlthumbnailgenerator), [IShellItemImageFactory](https://learn.microsoft.com/en-us/windows/win32/api/shobjidl_core/nn-shobjidl_core-ishellitemimagefactory) and the [freedesktop thumbnail spec](https://specifications.freedesktop.org/thumbnail-spec/latest/) were confirmed reachable but not read, so no behavioural claims are made about them.
- No example was found of a Rust app embedding `QLPreviewView` or a Windows `IPreviewHandler` inside a GPUI, iced or Tauri window.
- Thumbnail latency and quality comparisons (OS service vs pure Rust) were not found.
- PPTX extraction crates and FFmpeg/GStreamer licensing implications were not researched.

---

## 8. App icon extraction and caching

### Takeaway
There is no robust cross-platform icon crate. The maintained options are thin and each has an OS gap, so per-OS code plus a disk cache is the realistic plan.

### Cited Findings
- `file_icon_provider` 1.0.2 (2026-08-05) covers "Windows, MacOS and Linux (Gnome)". Its README says "Linux support is limited, and the library must be called from the main thread", and it needs GTK development packages on Linux. — [file_icon_provider README](https://github.com/IohannRabeson/file_icon_provider); [crates.io](https://crates.io/crates/file_icon_provider)
- `icns` 0.5.0 (2026-09-14) reads and writes Apple `.icns` files. — [crates.io](https://crates.io/crates/icns)
- `windows-icons` 0.4.0 (2026-08-06) has no repository link on crates.io. — [crates.io](https://crates.io/crates/windows-icons)
- `freedesktop-icons` 0.4.0 was last released in April 2025. — [crates.io](https://crates.io/crates/freedesktop-icons)
- `systemicons` 0.9.13 was last released in November 2024, with about 5,400 downloads in the last 90 days. — [crates.io](https://crates.io/crates/systemicons)

### Inferences
- Expect to write per-OS extraction: `NSWorkspace` icon lookup via objc2 on macOS, shell image APIs via the `windows` crate, and freedesktop icon-theme lookup on Linux.
- Cache rendered icons as PNG on disk keyed by app path plus modification time, and load them lazily into the list. This is a design suggestion, not something a source confirmed.

### Gaps
- No source was found on icon caching strategies in existing launchers, on UWP/MSIX app icon extraction, or on handling themed and symbolic icons on Linux.
- Quality and performance of `windows-icons` and `freedesktop-icons` were not evaluated.

---

## 9. Plugin and extension system options

### Takeaway
Three models are proven in launchers: out-of-process JSON over stdio (pop-launcher, Flow, Raycast), a JavaScript runtime with a React reconciler (Raycast, Vicinae, Gauntlet), and Wasm components (Zed). Raycast chose ecosystem access over sandboxing; Zed chose sandboxing and a narrow API.

### Cited Findings

#### Runtime crates (crates.io, 2026-12-02)
| Approach | Crate | Version (date) | Licence | Source |
|---|---|---|---|---|
| Wasm components | wasmtime | 51.0.0 (2026-11-20) | Apache-2.0 WITH LLVM-exception | [crates.io](https://crates.io/crates/wasmtime) |
| Wasm plugin framework | extism | 1.41.0 (2026-10-09) | BSD-3-Clause | [crates.io](https://crates.io/crates/extism) |
| Lua | mlua | 0.12.3 (2026-11-22) | MIT | [crates.io](https://crates.io/crates/mlua) |
| Rhai | rhai | 1.27.0 (2026-10-21) | MIT OR Apache-2.0 | [crates.io](https://crates.io/crates/rhai) |
| JavaScript (V8) | deno_core | 0.413.0 (2026-10-21) | MIT | [crates.io](https://crates.io/crates/deno_core) |
| JavaScript (QuickJS) | rquickjs | 0.15.0 (2026-11-27) | MIT | [crates.io](https://crates.io/crates/rquickjs) |
| JavaScript (pure Rust) | boa_engine | 0.22.0 (2026-08-28) | Unlicense OR MIT | [crates.io](https://crates.io/crates/boa_engine) |
| MCP | rmcp | 3.12.0 (2026-11-26) | Apache-2.0 | [crates.io](https://crates.io/crates/rmcp) |

- `rmcp`, the official Rust MCP SDK, had about 33.8 million downloads in the last 90 days. — [crates.io](https://crates.io/crates/rmcp)
- Extism adds "persistent memory/module-scope variables, secure & host-controlled HTTP without WASI, runtime limiters & timers" on top of standard Wasm runtimes, and targets running "arbitrary, untrusted code". — [Extism README](https://github.com/extism/extism)

#### Raycast (2023 design, updated in 2026)
- Each extension runs in its own Node worker with a heap limit; a crash shows an error screen for that extension only. (2023 source.) — [Raycast API blog, 2023-05-31](https://raycast.com/blog/how-raycast-api-extensions-work)
- UI is React through a custom reconciler that emits a JSON render tree. Trees are diffed with JSON Patch and sent over JSON-RPC on stdio streams; payloads are gzipped above a size threshold. — [Raycast API blog](https://raycast.com/blog/how-raycast-api-extensions-work)
- Raycast considered and rejected sandboxing (process-level was costly, engine-level degraded performance). It relies on mandatory open-source review instead, and admits this is "not a bulletproof solution". — [Raycast API blog](https://raycast.com/blog/how-raycast-api-extensions-work)
- Its first attempt, TypeScript on JavaScriptCore, was abandoned because developers "weren't delighted that they couldn't just use all of their preferred npm packages". — [Raycast API blog](https://raycast.com/blog/how-raycast-api-extensions-work)
- In Raycast 2.0, extensions run in the shared long-lived Node backend, and Node is bundled with the app. — [Raycast blog, 2026-05-14](https://www.raycast.com/blog/a-technical-deep-dive-into-the-new-raycast)

#### Zed (October 2024 source)
- Extensions are Rust compiled to `wasm32-wasip1` components against WIT definitions, loaded into Wasmtime with async host bindings. — [Zed blog, 2024-10-21](https://zed.dev/blog/zed-decoded-extensions)
- The API is versioned as WIT directories (`wit/since_v0.2.0` and so on); the host picks the bindings version matching what the extension was built against. — [Zed blog](https://zed.dev/blog/zed-decoded-extensions)
- The team first explored embedding a JavaScript runtime and chose Wasm once the Component Model matured. — [Zed blog](https://zed.dev/blog/zed-decoded-extensions)
- The API was deliberately narrow: "only allows users to add new language support, themes, snippets, and slash commands", with no UI panels, arbitrary HTTP or free file access. One developer worked around this by shipping a language server. — [Zed blog](https://zed.dev/blog/zed-decoded-extensions)
- `zed_extension_api` on crates.io is at 0.7.0 (2025-09-12). — [crates.io](https://crates.io/crates/zed_extension_api)

#### Other launchers
- pop-launcher: plugins are separate processes speaking "JSON IPC over the stdin and stdout pipes". "If a plugin crashes, the launcher will continue functioning normally." — [pop-launcher README](https://github.com/pop-os/launcher)
- Flow Launcher supports plugins in .NET (C#, F#), Python and Node, and documents a JSON-RPC protocol. — [Flow Launcher README](https://github.com/Flow-Launcher/Flow.Launcher); [Flow JSON-RPC docs](https://www.flowlauncher.com/docs/#/json-rpc)
- Gauntlet ran TypeScript plugins on Deno, which "allows to sandbox JavaScript plugin code"; plugins must declare permissions explicitly, and are distributed as a branch of a Git repository with no central server. — [Gauntlet README](https://github.com/project-gauntlet/gauntlet)
- Vicinae offers React/TypeScript extensions "compatible with the Raycast ecosystem", plus Raycast-compatible script commands and dmenu mode. — [Vicinae README](https://github.com/vicinaehq/vicinae)
- Flare's list of why Raycast extensions break off macOS: AppleScript and hard-coded paths, bundled macOS native binaries, and assumed macOS permissions. — [Flare README](https://github.com/ByteAtATime/flare)
- anyrun plugins are native shared libraries (`.so`) implementing four functions. — [anyrun README](https://github.com/anyrun-org/anyrun)
- look uses declarative user "source" blocks run through the login shell, and "connect blocks: long-lived child processes" with a wire protocol. — [look architecture doc](https://github.com/kunkka19xx/look/blob/main/docs/architecture.md)
- gpui-component's `gpui-shell` hosts a JavaScript runtime with "every capability granted explicitly". — [gpui-component README](https://github.com/longbridge/gpui-component)
- On Windows, an app that registers a packaged MCP server for agents must sign production releases with a Trusted Root Program certificate; the feature is pre-release. — [Microsoft Learn](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)

### Inferences
- An out-of-process JSON-RPC protocol over stdio is the cheapest first step. It is language-agnostic, crash-isolated, proven by three launchers, and structurally close to MCP's stdio transport, so MCP servers could be supported with the same plumbing.
- A declarative render tree (list, detail, form, actions) sent from plugin to host keeps the UI native to whichever toolkit is chosen, and is the same shape Raycast and Vicinae use. Designing the tree to be Raycast-like would ease later compatibility.
- Wasm gives real sandboxing but costs ecosystem reach; Raycast's JavaScriptCore failure shows plugin authors want their usual packages. Wasm suits small first-party-style providers more than a community store.
- Whatever the runtime, a permission manifest per plugin (as Gauntlet and gpui-shell do) is cheap to add at the start and hard to retrofit.

### Gaps
- No source was found comparing mlua, Rhai, rquickjs and Boa for launcher plugins, or measuring startup cost of any runtime.
- MCP-servers-as-launcher-extensions has no confirmed precedent in the sources read.
- The Zed description is from October 2024; its extension capabilities have probably grown since (the WIT directories reportedly reach `since_v0.8.0`) but this was not verified.
- Wasmtime resource-limiting details (epoch interruption, fuel) were not covered by the source read.

---

## 10. Packaging, signing and updates

### Takeaway
Tooling exists for every format, but Windows signing is the constraint: Azure Artifact Signing is cheap yet geographically restricted, and no certificate type removes SmartScreen warnings on day one any more. macOS needs a paid developer account and notarisation; Linux needs several formats.

### Cited Findings

#### Tools (crates.io, 2026-12-02)
| Tool | Version (date) | What it produces | Source |
|---|---|---|---|
| tauri-bundler | 2.11.0 (2026-11-28) | Tauri's bundler | [crates.io](https://crates.io/crates/tauri-bundler) |
| tauri-plugin-updater | 2.14.1 (2026-10-28) | Signed self-update | [crates.io](https://crates.io/crates/tauri-plugin-updater) |
| cargo-packager | 0.11.8 (2025-11-27) | DMG, .app, .deb, AppImage, Pacman, NSIS, MSI (WiX), with a companion updater | [README](https://github.com/crabnebula-dev/cargo-packager); [crates.io](https://crates.io/crates/cargo-packager) |
| cargo-bundle | 0.12.0 (2026-09-20) | n/a | [crates.io](https://crates.io/crates/cargo-bundle) |
| cargo-dist | 0.34.0 (2026-11-02) | Tarballs and installers plus CI release planning | [README](https://github.com/axodotdev/cargo-dist); [crates.io](https://crates.io/crates/cargo-dist) |
| velopack (Rust crate) | 1.2.161 (2026-09-29) | Installer and update framework | [crates.io](https://crates.io/crates/velopack) |
| self_update | 1.3.4 (2026-12-01) | In-place binary update | [crates.io](https://crates.io/crates/self_update) |
| cargo-wix | 0.3.9 (2025-03-13) | MSI via WiX | [crates.io](https://crates.io/crates/cargo-wix) |

- cargo-packager, the toolkit-agnostic bundler from the Tauri ecosystem, has not had a release in a year. — [crates.io](https://crates.io/crates/cargo-packager)
- Velopack is written in Rust and supports Windows, macOS and Linux with delta packages. Per release it emits a `Setup.exe` installer, a portable zip, and full and delta `.nupkg` packages. — [Velopack README](https://github.com/velopack/velopack); [Velopack docs](https://docs.velopack.io/packaging/overview)
- On Linux Velopack ships only a self-updating AppImage: "There is no setup/installer package for Linux." — [Velopack docs](https://docs.velopack.io/packaging/overview)
- A Velopack user testimonial reports updates that "apply and relaunch in ~2 seconds with no UAC prompts". (Anecdotal, from the project README.) — [Velopack README](https://github.com/velopack/velopack)
- Tauri's updater requires a signature: "This cannot be disabled." It works from an update server or a static JSON file, and produces update artifacts for AppImage, NSIS, MSI and `.app.tar.gz`. — [Tauri updater docs](https://v2.tauri.app/plugin/updater/)
- Tauri's supported Linux formats are Debian package, Snap, AppImage, Flatpak, RPM and AUR. — [Tauri distribute docs](https://v2.tauri.app/distribute/)

#### macOS
- Distribution outside the App Store requires both code signing and notarisation. Signing needs a paid Apple Developer account ($99 per year); the free plan cannot notarise. — [Tauri distribute docs](https://v2.tauri.app/distribute/); [Tauri macOS signing docs](https://v2.tauri.app/distribute/sign/macos/)
- Only the Apple Developer Account Holder can create Developer ID Application certificates. CI signing uses a base64-encoded `.p12` and Apple ID credentials in environment variables. — [Tauri macOS signing docs](https://v2.tauri.app/distribute/sign/macos/)
- look ships signed and notarised builds, one per architecture. Ueli ships unsigned and tells users to bypass Gatekeeper. — [look README](https://github.com/kunkka19xx/look); [Ueli README](https://github.com/oliverschwendener/ueli)

#### Windows (Microsoft Learn page dated 2026-10-29)
| Option | Cost | Availability | SmartScreen | Source |
|---|---|---|---|---|
| Microsoft Store (MSIX) | Free | Worldwide | No warnings; Microsoft re-signs | [Microsoft Learn](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options) |
| Azure Artifact Signing (formerly Trusted Signing) | About $9.99/month | Organisations: USA, Canada, EU, UK. Individuals: USA and Canada only | Reputation builds over time; initial warnings expected | [Microsoft Learn](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options) |
| OV certificate | $150–300/year | Worldwide | Same as Artifact Signing | [Microsoft Learn](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options) |
| EV certificate | $400+/year | Worldwide | "Same as OV since 2024 — no longer instant bypass" | [Microsoft Learn](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options) |
| SignPath Foundation | Free for qualifying open-source projects | n/a | OV-level | [Microsoft Learn](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options) |
| Unsigned | Free | n/a | "Strong SmartScreen block" | [Microsoft Learn](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options) |

- Artifact Signing's Basic plan covers up to 5,000 signatures per month, then $0.005 each. (Via search summary of the product page.) — [Azure product page](https://azure.microsoft.com/en-gb/products/artifact-signing)
- Artifact Signing needs no hardware token and integrates with CI. OV keys have had to live on an HSM or hardware token since June 2023. — [Microsoft Learn](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
- Conflict on eligibility: a Microsoft Q&A thread reports new sign-ups restricted to US and Canadian organisations with three years of verifiable history, with individual onboarding paused. This contradicts the Learn page and may be an AI-generated answer. — [Microsoft Q&A](https://learn.microsoft.com/en-us/answers/questions/5810735/cant-create-a-new-trusted-signing-individual-ident); contradicted by [Microsoft Learn](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)
- From 1 March 2026 the CA/Browser Forum caps publicly trusted code-signing certificate validity at 458 days. (Via search summary of an SSL.com page.) — [SSL.com](https://www.ssl.com/products/software-integrity/code-signing/ev-sole-proprietor/)
- Windows 11 Smart App Control "blocks unknown unsigned apps even if they weren't downloaded from the browser", and users cannot allow a single app. — [Tauri Windows signing docs](https://v2.tauri.app/distribute/sign/windows/)
- look ships an NSIS installer to `%LOCALAPPDATA%` and warns that "SmartScreen will warn on the first download while reputation builds". Its Windows builds are x86_64 only. — [look README](https://github.com/kunkka19xx/look)
- PowerToys cut Command Palette's install size about 55% (121 MB to 53.6 MB) by enabling AOT. — [Microsoft DevBlogs](https://devblogs.microsoft.com/commandline/powertoys-0-93-is-here-faster-command-palette-new-dashboard-ux-and-more/)

#### Linux
- Flare shipped only an AppImage and required glibc 2.38 (Ubuntu 24.04, Fedora 40 or newer). — [Flare README](https://github.com/ByteAtATime/flare)
- look distributes via a Nix flake with a binary cache, noting the nixpkgs package "lags releases". Vicinae is in the AUR. — [look README](https://github.com/kunkka19xx/look); [AUR](https://aur.archlinux.org/packages/vicinae-git)
- cosmic-launcher builds a `.deb` and a Nix flake. — [cosmic-launcher README](https://github.com/pop-os/cosmic-launcher)

### Inferences
- For a non-Tauri Rust app, Velopack is the most complete installer-plus-updater with delta updates on all three OSes. Its Linux story is AppImage only, so distro packages (deb, rpm, AUR, Flatpak) need separate tooling such as cargo-packager or hand-written manifests.
- A launcher needs global hotkeys, clipboard access and input synthesis, which sit badly with Flatpak and MSIX sandboxes. Unsandboxed formats (AppImage, deb/rpm, NSIS/MSI) are the likely primary channels.
- Budget for SmartScreen warnings during the first releases whichever certificate is used. If the publisher is an individual outside the USA and Canada, the cheapest compliant route is an OV certificate or, for open source, SignPath Foundation.
- Recurring cost floor is roughly $99/year for Apple plus $120/year for Artifact Signing or $150–300/year for OV.

### Gaps
- macOS notarisation from CI was only covered through Tauri's docs; `notarytool` specifics and non-Tauri workflows were not researched.
- WiX vs NSIS vs MSIX trade-offs for a launcher, and Flatpak/Snap sandbox limits on hotkeys and clipboard, were not researched from sources.
- Velopack's code-signing and notarisation integration was not read in detail.
- cargo-dist's current maintenance status and installer list were not confirmed beyond its version and README outline.
- The 458-day validity rule and Artifact Signing's per-signature pricing rest on search summaries, not pages opened directly.
- Current Artifact Signing eligibility should be re-confirmed with Microsoft before planning, given the conflicting Q&A report.
