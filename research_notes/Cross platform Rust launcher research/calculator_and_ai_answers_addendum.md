# Calculator and AI answers: gap-closing addendum

Checked 2026-12-02. This file is an addendum to `calculator_and_ai_answers.md`. That file was not present in the workspace when this pass ran, so the addendum was written from the gap list alone and saved alongside where the original belongs. Where the two disagree, this file is newer.

Every topic below has three parts: Takeaway, Cited findings (each with the URL opened and the date checked) and Gaps (what is still unverified).

## How this was produced

- **Measured.** Section C5 (binary size and speed) was built and run in this session. The harness and raw criterion output are in `bench/`.
- **Researched.** The other sections come from five parallel research passes that opened each cited page on 2026-12-02.
- **Re-checked independently.** After the passes finished, these claims were verified a second time from the primary source:
  - the Official Journal text of Regulation (EU) 2026/1744, Article 111(4) and recital 38 (section A21);
  - the cpc licence conflict: crates.io metadata, the LICENSE file inside the published crates, and the repository manifest (section C1);
  - crates.io versions, dates and licences for jiff, cpc, kalk, interim, parse_datetime, chrono-english, two_timer, qalculate-rs, rmcp, async-openai, llama-cpp-2, burn, mlx-rs, llm-chain and emojis;
  - the fend-core 1.5.9 signatures for `ExchangeRateFnV2`, `output_is_empty` and the deprecated `is_unit_type`, against the crate source.
- **Not re-checked.** Everything else rests on the cited page as read by the research pass. Prices in particular were read once and not cross-checked against a second source.

In the sections below, "I" is the research pass that wrote that section.

Conventions used in citations: "crates.io API" means `https://crates.io/api/v1/crates/<name>`; "rendered" means the page was loaded in headless Chromium because it needs JavaScript; "markdown variant" means the vendor's own `.md` or `.md.txt` source of the same docs page; "secondary" marks anything that is not the vendor or project itself.

## What changes the earlier conclusions

Calculator side:

1. **No engine does "add 15 percent".** fend-core, numbat and rink-core all evaluate `120 + 15%` to 120.15. fend's maintainer has left the requests open or unplanned. The launcher needs its own rewrite step before evaluation (C3, C5).
2. **fend parses `sin(pi/4)^2` as `sin((pi/4)^2)`.** It is a known precedence bug, open since 2021. The same rewrite step should cover it (C3, C5).
3. **fend-core is the cheapest to embed**: no dependencies, about 0.8 MB, no start-up cost. Numbat costs about 2.0 MB, a 30 ms prelude load and 1–2 ms per evaluation. rink-core is fastest per evaluation but needs a 23–27 ms context build (C5).
4. **cpc is AGPL in practice.** crates.io says MIT, but the shipped LICENSE file and the repository say AGPL-3.0 from version 4.2.0 on (C1).
5. **There is no usable libqalculate binding**, and libqalculate is GPL-2.0-or-later. Running the `qalc` CLI as a subprocess is the only route for a non-GPL launcher (C2).
6. **Raycast's use of SoulverCore could not be confirmed from any primary source**, and Raycast shipped a rebuilt calculator on macOS and Windows on 2026-11-13 (C6).
7. **"The engine returned Ok" is not a sufficient test for showing a calculator row.** A lone number, a date and `3d` all evaluate successfully in all three engines. Other launchers settled on: require an operator or function, hide the row when the result equals the input, and keep `=` as the explicit override (C5, C8).
8. **jiff reached 1.0 on 2026-11-15** (C9).

AI side:

9. **`gemini-2.5-flash` was shut down on 2026-12-01.** Gemini 4 models are named Carbon, Argon, Neon and Hydrogen. Search grounding on Gemini 3 and newer is paid-tier only: 5,000 free search queries a month, then $14 per 1,000 (A1).
10. **Perplexity retired Sonar Chat Completions on 2026-09-27.** The replacement is the Agent API; the Search API is $5 per 1,000 requests, or $1 with Fast Search (A2).
11. **The Brave "$5 vs $20" discrepancy is resolved**: $5 a month per plan, four plans, and the credit is conditional on attributing Brave (A4).
12. **Gemini search grounding cannot be zero-retention on the developer API** (30-day storage that cannot be disabled), and Google's terms allow only paid services for apps offered to users in the EEA, Switzerland or the UK (A20).
13. **The EU AI Act Article 50(2) deferred date is 2 December 2026**, for systems placed on the market before 2 August 2026. The 2 December 2027 date belongs to Annex III high-risk systems (A21).
14. **Aion Instruct is `microsoft/Aion-1.0-Instruct-2.3B`**, MIT-licensed with open weights, replacing Phi Silica behind the Windows AI APIs (A9).
15. **Apple's Private Cloud Compute is open to third-party apps in the 27 releases**, but only under a managed entitlement limited to small App Store developers (A11).
16. **Nobody publishes a search-plus-answer time to first token.** The planning figure built from cited numbers is about 1.5–2.5 s (A5).
17. **rmcp is an official Tier 1 MCP SDK. Anthropic still publishes no official Rust SDK** (A18, A19).

## Still unverifiable after this pass

Each section ends with its own Gaps list. The ones most likely to matter:

- Whether Raycast's calculator uses, or ever used, SoulverCore: no primary statement found (C6).
- Perplexity's historic Sonar and Sonar Pro per-request and citation-token fees: no longer published anywhere current (A2).
- A measured end-to-end time to first answer token for any web-grounded provider: none published, and none measured here because no API keys were available (A5).
- Token rates for Intel and Snapdragon NPUs from a vendor source, and any speed or memory figures for Aion Instruct (A9, A10).
- Whether Private Cloud Compute is available to apps distributed outside the App Store (A11).
- ONNX Runtime GenAI's execution-provider list: its GitHub pages returned 404 during the pass (A6).
- Binary sizes on macOS and Windows, and timings on laptop-class hardware: measured on Linux x86_64 in a shared VM only (C5).
- Whether a launcher that relays a third-party model's text counts as a "provider" under Article 50(2): a legal question the sources do not answer (A21).
- Filed issues for the specific false-positive inputs "1password", "3d" and version numbers: none found, although all three engines were tested against them directly (C5, C8).

---

# Part 1: Calculator side

## C1. Alternative engines: kalk/kalker, cpc, meval, rust_decimal, astro-float, rug

**Takeaway.** None of these replaces fend or Numbat for a launcher row. **cpc** is the only one with units, currency and `%`. But its git repo and the LICENSE file shipped in every crate since 4.2.0 are **AGPL-3.0**, while the crates.io metadata still says MIT, so treat it as AGPL. Only ≤4.1.0 is cleanly MIT. **kalk** is MIT, active, and handles functions, variables, complex numbers and `%`. But its default backend is rug/GMP (LGPL, and the GMP build does not support Windows MSVC), so a cross-platform build means `default-features = false` (f64). **meval** is unmaintained since 2018/2021. **rust_decimal** and **astro-float** are number types, not parsers: useful only if we write our own evaluator. Don't use **rug** in a shipped MSVC binary.

| Crate | Licence (SPDX, crates.io) | Latest (crates.io) | Last commit seen | Units | Currency | `%` | Precision | Complex | User fns/vars | no_std / wasm |
|---|---|---|---|---|---|---|---|---|---|---|
| kalk (lib) / kalker (CLI) | MIT / MIT | kalk 3.2.3 and kalker 2.2.3, both 2026-07-10 | 2026-11-21 | Only user-declared units (`unit` decl) plus deg/rad angle mode. No built-in unit DB found | No | Yes: `10 + 50%` = 15 | rug Float (MPFR) by default; f64 if `rug` feature off | Yes | Yes (fns, vars, derivatives, integrals, sums) | Ships wasm (`@paddim8/kalk`). no_std not stated |
| cpc | metadata "MIT", but shipped LICENSE (4.2.0+) and HEAD Cargo.toml are AGPL-3.0-only | 5.0.0, 2026-08-02 | 2026-10-06 | Yes, 21+ unit types | Yes: fetches EUR rates from api.frankfurter.dev, or you can inject them | Yes (`10% of …`; `%` is percent or modulo by context) | 128-bit decimal (fastnum d128) | No | Variables not mentioned | Has a wasm build. Native build pulls in reqwest, rustyline, sys-locale |
| meval | Unlicense/MIT | 0.2.0, 2018-09-30 | 2021-10-11 | No | No | `%` is modulo | f64 only | No | Custom vars/fns via `Context` | not stated |
| rust_decimal | MIT | 1.43.0, 2026-09-02 | 2026-11-30 | n/a (number type) | n/a | n/a | 96-bit integer plus scale (about 28 digits) | No | n/a | `alloc` feature for no_std, plus a `wasm` feature |
| astro-float | MIT | 0.9.6, 2026-08-07 | 2026-08-07 | n/a | n/a | n/a | arbitrary-precision binary float, pure Rust | No | `expr!` macro only | Works without std if an allocator is available |
| rug | LGPL-3.0+ (dep gmp-mpfr-sys 1.7.1 is LGPL-3.0+) | 1.30.0, 2026-04-27 | not checked | n/a | n/a | n/a | arbitrary (GMP Integer/Rational, MPFR Float) | Yes (MPC Complex) | n/a | Windows MSVC target not supported |

**Cited findings**
- kalk 3.2.3 (2026-07-10) and kalker 2.2.3 (2026-07-10), both licensed `MIT`. kalk default features = `["rug","gmp-mpfr-sys"]`, and it also has `use-system-libs`. Sources: https://crates.io/api/v1/crates/kalk and https://crates.io/api/v1/crates/kalker, checked 2026-12-02.
- The kalk README says: "The cargo feature `rug` enables rug, and is used by default. If you disable this, kalk will use `f64` instead, making it more portable". The API is `parser::eval(&mut parser::Context::new(), "5*3", precision)`. The README also says number bases `0b1101`/`0o5.3`/`0xff`/`1101_2` are supported. https://raw.githubusercontent.com/PaddiM8/kalker/HEAD/kalk/README.md, checked 2026-12-02.
- The kalker README lists user-defined functions/variables, derivatives, integration, vectors and matrices, and a wasm build. Its Windows build instructions point to the gmp-mpfr-sys MSYS2 route. https://github.com/PaddiM8/kalker, checked 2026-12-02.
- The kalker repo LICENSE file is the MIT License ("Copyright (c) 2020 Oliver Waldemar"). https://raw.githubusercontent.com/PaddiM8/kalker/HEAD/LICENSE, checked 2026-12-02.
- kalker repo signals: 41 open issues, 4 open PRs, not archived. Newest commits: 2026-11-21 "Prevent panic during radix parsing", 2026-09-18, 2026-09-13. Sources: https://github.com/PaddiM8/kalker and https://github.com/PaddiM8/kalker/commits/master, checked 2026-12-02.
- The kalker reference documents "`%` Percent, eg. `5%` gives `0.05`, `10 + 50%` gives `15`" and lists complex numbers. It does not mention units or currency. https://kalker.xyz/, checked 2026-12-02. From the kalk 3.2.3 crate source: the parser rewrites `x + y%` specially (src/parser.rs line 428), has `unit` declarations (`DECL_UNIT`), and uses deg/rad as the angle unit (default `rad`). Source: the 3.2.3 crate download, https://crates.io/api/v1/crates/kalk/3.2.3/download, checked 2026-12-02.
- cpc 5.0.0 was published 2026-08-02. crates.io `license` reads `MIT` for every version. https://crates.io/api/v1/crates/cpc, checked 2026-12-02.
- **But** the LICENSE file inside the published crates is the GNU AGPL v3 for 4.2.0, 4.3.0 and 5.0.0. It is the MIT text for 4.1.0 and earlier. I checked this in the downloaded crates (https://crates.io/api/v1/crates/cpc/5.0.0/download, checked 2026-12-02). The repo HEAD Cargo.toml says `license = "AGPL-3.0-only"`. https://raw.githubusercontent.com/kasper9n/cpc/HEAD/Cargo.toml, checked 2026-12-02.
- The cpc commit history shows "Switch license to AGPLv3" (Jul 1, 2026) and "Switch to AGPL-3.0 license" (Oct 6, 2026, PR #49). The repo is owned by kasper9n (crates.io `repository` points there). https://github.com/kasper9n/cpc/commits/main, checked 2026-12-02. The GitHub repo page shows licence AGPL-3.0 and does not show archived. https://github.com/kasper9n/cpc, checked 2026-12-02.
- cpc README: "128-bit decimal floating points are used for high accuracy", "Inexact results are always indicated with `≈`", unit types include Currency, and an example is `10% of abs(sin(pi)) horsepower to watts`. https://raw.githubusercontent.com/kasper9n/cpc/HEAD/README.md, checked 2026-12-02.
- cpc CHANGELOG entries: 4.1.0 (2026 Jun 29) "Add currency units"; 4.2.0 (Jul 1) "ambiguous unit resolution depending on context and user locale", `$`/`kr`/`€`, `as`/`into`; 5.0.0 (Aug 2) "Default `degree` to angle instead of temperature" (breaking). https://github.com/kasper9n/cpc/blob/main/CHANGELOG.md (copy fetched as raw; also inside the 5.0.0 crate), checked 2026-12-02.
- cpc 5.0.0 source `src/currency.rs` fetches `https://api.frankfurter.dev/v2/rates?base=EUR` via blocking reqwest, and also exposes `set_currency_cache(rates)` so you can supply your own rates. Its Cargo.toml has native-only deps reqwest 0.13 (blocking), rustyline and sys-locale. Source: the crate download above, checked 2026-12-02.
- meval 0.2.0 (2018-09-30), licence `Unlicense/MIT`. https://crates.io/api/v1/crates/meval, checked 2026-12-02. Last commits were 2021-10-11 ("Add a link to evalexpr crate") and 2019-04-10 before that. https://github.com/rekka/meval-rs/commits/master, checked 2026-12-02. The repo page shows 4 open issues and 5 open PRs, and the README says "Currently works only with `f64` types" and lists custom `Context::func/func2/func3/funcn`. https://github.com/rekka/meval-rs, checked 2026-12-02.
- rust_decimal 1.43.0 (2026-09-02), `MIT`. Its features include `alloc`-style no_std support, `maths`, `maths-nopanic`, `wasm`, `macros` and serde variants. https://crates.io/api/v1/crates/rust_decimal, checked 2026-12-02. README: "96 bit integer number, a scaling factor … and a 1 bit sign". It says the `main` branch is "now considered _unstable_", that stable 1.x lives on the `v1` branch, and that the `maths` feature adds `pow`, `ln`, `exp`. https://raw.githubusercontent.com/paupino/rust-decimal/HEAD/README.md, checked 2026-12-02. Repo: 42 open issues, 14 PRs, newest commits 2026-11-30. https://github.com/paupino/rust-decimal/commits/master, checked 2026-12-02.
- astro-float 0.9.6 (2026-08-07), `MIT`. Features are `std`, `random` and `serde` (all default). https://crates.io/api/v1/crates/astro-float, checked 2026-12-02. README: "arbitrary precision floating-point numbers library … implemented purely in Rust" and "can work without the standard library provided there is a memory allocator". https://raw.githubusercontent.com/stencillogic/astro-float/HEAD/README.md, checked 2026-12-02. Repo: 13 open issues, 1 PR, last commit 2026-08-07. https://github.com/stencillogic/astro-float/commits/main, checked 2026-12-02.
- rug 1.30.0 (2026-04-27), `LGPL-3.0+`. https://crates.io/api/v1/crates/rug, checked 2026-12-02. Its docs list Integer and Rational (GMP), Float (MPFR) and Complex (MPC), with default features integer, rational, float, complex, rand and std. They say rug depends on gmp-mpfr-sys, which "needs some setup to build". https://docs.rs/rug/latest/rug/, checked 2026-12-02.
- gmp-mpfr-sys 1.7.1 (2026-04-25), `LGPL-3.0+`. https://crates.io/api/v1/crates/gmp-mpfr-sys, checked 2026-12-02. Its docs say: "You can build on Windows with the Rust GNU toolchain and an up-to-date MSYS2 installation". MSVC is not offered. https://docs.rs/gmp-mpfr-sys/latest/gmp_mpfr_sys/, checked 2026-12-02. The build script has `panic!("Windows MSVC target is not supported (linking would fail)")` and the comment "use-system-libs feature is not supported on this target" for MSVC. https://gitlab.com/tspiteri/gmp-mpfr-sys/-/raw/master/build.rs, checked 2026-12-02.
- LGPL implication (interpretation, not legal advice): gmp-mpfr-sys builds GMP/MPFR from source and links them **statically** into the Rust binary. LGPL-3.0 §4(d) gives two options. Option 0: ship the "Corresponding Application Code" "in a form suitable for, and under terms that permit, the user to recombine or relink the Application with a modified version". Option 1: "Use a suitable shared library mechanism". A static Rust binary therefore needs option 0, which means shipping relinkable objects or the source. That is awkward for a closed-source launcher, and it adds compliance work even for an open one. Neither the rug nor the gmp-mpfr-sys docs discuss static linking. https://www.gnu.org/licenses/lgpl-3.0.en.html, checked 2026-12-02.

**Gaps**
- kalk: I found no built-in physical-unit or currency database, judging by the website reference and a source grep. This is not proven absent. kalk's no_std status is not stated. I did not measure kalk's f64-mode accuracy.
- cpc: I could not confirm whether crates.io metadata will be corrected. The licence conflict (metadata MIT, shipped file AGPL) is documented above. Ask the author, or treat it as AGPL. I did not see cpc's open-issue count (the repo page did not render it).
- rug repo last-commit date is not checked (GitLab not fetched). The LGPL reading above is my interpretation of §4(d), not legal advice.
- astro-float has no "latest release" on GitHub. The crates.io date is used instead.

## C2. Rust bindings to libqalculate

**Takeaway.** There is **no maintained Rust binding** to libqalculate. The only FFI crate, `qalculate-rs` 0.1.0, is a one-release toy. It exposes `calculate()` → f64 and `calculate_string()`, finds libqalculate via pkg-config, compiles with `-std=c++23`, is licensed GPL-2.0-only, and its GitHub repo now returns 404. libqalculate itself is **GPL-2.0-or-later**, so linking it in-process (statically or dynamically) makes the launcher a derivative work that must be distributed under GPL-compatible terms. The existing Rust launcher on crates.io that uses Qalculate (`jump-core`) avoids linking: it shells out to the `qalc` CLI with a timeout. That is the only licence-clean option for a non-GPL launcher, and it needs Qalculate installed separately on each OS.

**Cited findings**
- crates.io search `q=qalculate` returns 5 crates; only `qalculate-rs` is a binding. The others are numbat-cli, tcal_rs, jump-core and excalc. https://crates.io/api/v1/crates?q=qalculate, checked 2026-12-02. `q=libqalculate` returns 2: tcal_rs and an unrelated Arch helper. https://crates.io/api/v1/crates?q=libqalculate, checked 2026-12-02. `q=qalc` returns 7: qalculate-rs, jump-core, launchers (pal, rustcast-linux, covey-schema) and unrelated crates. https://crates.io/api/v1/crates?q=qalc, checked 2026-12-02.
- These exact crate names do not exist: `qalculate`, `qalculate-sys`, `libqalculate`, `libqalculate-sys`, `qalc`, `qalc-sys` (crates.io returns "does not exist"). Source: https://crates.io/api/v1/crates/qalculate-sys and siblings, checked 2026-12-02.
- `qalculate-rs` 0.1.0 is the only version (2026-02-02), licence `GPL-2.0-only`, 43 downloads in total. https://crates.io/api/v1/crates/qalculate-rs, checked 2026-12-02. Its build.rs calls `pkg_config::probe_library("libqalculate")`, gives only Linux install hints, compiles a C++ wrapper with `-std=c++23`, and links `qalculate` and `stdc++`. The public API is `Calculator::new()`, `calculate(&str) -> Result<f64,String>` and `calculate_string(&str) -> Result<String,String>`. Source: the crate download, https://crates.io/api/v1/crates/qalculate-rs/0.1.0/download, checked 2026-12-02. Its repository URL https://github.com/maxim-palshin/qalculate-rs returns HTTP 404, checked 2026-12-02.
- `tcal_rs` 0.2.0 (2026-04-11), `GPL-2.0-or-later`, is described as a "Rust port of libqalculate number theory module". It is a partial port, not a binding. https://crates.io/api/v1/crates/tcal_rs, checked 2026-12-02.
- `jump-core` 2.1.5 (MPL-2.0) documents "Calculator and unit conversion, over Qalculate's `qalc`", using `qalc -t` with `-m 500` as "qalc's *own* millisecond budget". It notes that qalc's "exit status is `0` even for" inputs it merely restates. Sources: crate source `src/calc.rs` via https://crates.io/api/v1/crates/jump-core/2.1.5/download and the search result https://crates.io/api/v1/crates?q=qalc, checked 2026-12-02.
- A web search found no other Rust binding: "libqalculate Rust bindings github". The results were the upstream repo, tcal_rs and unrelated crates. Search done 2026-12-02 (see https://docs.rs/crate/tcal_rs/0.2.0/source/README.md).
- libqalculate licence: COPYING is the "GNU GENERAL PUBLIC LICENSE Version 2, June 1991". https://raw.githubusercontent.com/Qalculate/libqalculate/master/COPYING, checked 2026-12-02. The source headers say "either version 2 of the License, or (at your option) any later version", which makes it **GPL-2.0-or-later**. https://raw.githubusercontent.com/Qalculate/libqalculate/master/libqalculate/Calculator.h, checked 2026-12-02.
- The latest libqalculate release is v5.13.2, a Windows-only rebuild dated "10 Oct" (year not shown on the page; presumably 2026). Its notes say the Windows build moved from MSYS2 UCRT64 to CLANG64. https://github.com/Qalculate/libqalculate/releases, checked 2026-12-02.

**Gaps**
- I could not get maintainer, commit or issue data for qalculate-rs because the repo is gone (404). I did not search GitLab or Codeberg for bindings.
- Whether libqalculate builds with MSVC is not verified. The official Windows binaries use MSYS2 CLANG64. The year of v5.13.2 is not shown on the releases page.
- "Subprocess to a GPL CLI is not a derivative work" is the usual FSF reading ("arm's length"), but it is not legal advice.

## C3. fend-core embedding API, `%` handling and the `sin(pi/4)^2` parse

**Takeaway.** fend-core 1.5.9 (2026-10-21, MIT) has no dependencies and uses std; it is not no_std. Its API is a good fit for a launcher. `evaluate_preview_with_interrupt(&str, &Context, &impl Interrupt) -> FendResult` is non-mutating and RNG-free, and filters out long, multi-line, echo-only and unit-type results. `ExchangeRateFnV2` receives `options.is_preview()` so we can serve cached rates only while the user types. The `%` behaviour measured in C5 is by design: `%` is a unit (0.01), so `120 + 15%` = 120.15. "Add 15 % of the left operand" has been requested repeatedly (issues #264 open, #361 closed not-planned, #379 open) with no maintainer commitment, so if we want `120 + 15%` = 138 we must rewrite the input ourselves before passing it to fend. `sin(pi/4)^2` = sin((pi/4)^2) follows the documented precedence table: function application sits in the `*` tier, below `^`. The maintainer calls this an "incorrect operator precedence handling" bug (issue #221, a duplicate of open issue #76). Our pre-processor, or a hint in the UI, should handle it (e.g. rewrite `f(x)^n` to `(f(x))^n`).

**Embedding API (fend-core 1.5.9; signatures from docs.rs, matching the on-disk source)**

| Item | Signature / notes |
|---|---|
| `evaluate` | `pub fn evaluate(input: &str, context: &mut Context) -> Result<FendResult, String>` ("cannot be interrupted") |
| `evaluate_with_interrupt` | `pub fn evaluate_with_interrupt(input: &str, context: &mut Context, int: &impl Interrupt) -> Result<FendResult, String>` |
| `evaluate_preview_with_interrupt` | `pub fn evaluate_preview_with_interrupt(input: &str, context: &Context, int: &impl Interrupt) -> FendResult`. Clones the context, disables the RNG, sets is_preview, and returns an empty result on error, when output > 50 bytes, when output equals the input, or when output contains control chars or is empty |
| `Interrupt` trait | `pub trait Interrupt: Sync { fn should_interrupt(&self) -> bool; }`. On `true` the evaluation errors with "Interrupted" |
| `ExchangeRateFnV2` | `fn relative_to_base_currency(&self, currency: &str, options: &ExchangeRateFnV2Options) -> Result<f64, Box<dyn Error + Send + Sync + 'static>>`. `ExchangeRateFnV2Options::is_preview(&self) -> bool` |
| `ExchangeRateFn` (deprecated) | `fn relative_to_base_currency(&self, currency: &str) -> Result<f64, Box<dyn Error+Send+Sync>>`, blanket-implemented for `Fn(&str) -> Result<f64, …>`. The V1 compat wrapper returns `NoExchangeRatesAvailable` during preview |
| RNG | `Context::set_random_u32_fn(&mut self, fn() -> u32)`, `Context::set_random_u32_trait(&mut self, impl random::RandomSource + 'static)` (trait `RandomSource: Send + Sync { fn get_random_u32(&mut self) -> u32; }`), `Context::disable_rng(&mut self)` |
| Context | `new()`, `set_current_time_v1(u64, i64)` ("This method currently has no effect!"), `use_coulomb_and_farad()`, `set_echo_result(bool)`, `set_output_mode_terminal()`, `serialize_variables(&self, &mut impl Write) -> Result<(), String>` (format "NOT stable … can change with any minor update"), `deserialize_variables(&mut self, &mut impl Read) -> Result<(), String>`, `set_exchange_rate_handler_v1` (deprecated), `set_exchange_rate_handler_v2<T: ExchangeRateFnV2 + 'static + Send + Sync>(&mut self, T)`, `define_custom_unit_v1(&mut self, singular: &str, plural: &str, definition: &str, attribute: &CustomUnitAttribute)`, `set_decimal_separator_style(&mut self, DecimalSeparatorStyle)` |
| Enums | `DecimalSeparatorStyle { Dot (default), Comma }` (non_exhaustive). `CustomUnitAttribute { None, AllowLongPrefix, AllowShortPrefix, IsLongPrefix, Alias }`. `SpanKind { Number, BuiltInFunction, Keyword, String, Date, Whitespace, Ident, Boolean, Other }` (non_exhaustive) |
| FendResult | `get_main_result(&self) -> &str`, `get_main_result_spans(&self) -> impl Iterator<Item = SpanRef<'_>>` (`SpanRef::kind()`, `::string()`), `output_is_empty(&self) -> bool`, `is_unit_type()` (**deprecated**, use `output_is_empty`), `has_trailing_newline(&self) -> bool`. **No public `attrs` accessor** |
| Other | `get_completions_for_prefix(&str) -> (usize, Vec<Completion>)` (unit names; `\alpha` → α), `substitute_inline_fend_expressions` (Markdown mode), `get_version() -> String` |

**Cited findings**
- fend-core 1.5.9 was published 2026-10-21, licence `MIT`. The previous releases were 1.5.8 (2026-01-24) and 1.5.7 (2025-07-14). https://crates.io/api/v1/crates/fend-core, checked 2026-12-02.
- The fend-core README says "It requires no dependencies and can easily be used by other Rust programs". https://docs.rs/crate/fend-core/1.5.9/source/README.md, checked 2026-12-02. The crate root has `#![forbid(unsafe_code)]` and uses `std::…` imports, with no `#![no_std]` or features table. Source: on-disk fend-core-1.5.9/src/lib.rs and Cargo.toml, which match docs.rs. docs.rs does not mention no_std. https://docs.rs/fend-core/latest/fend_core/, checked 2026-12-02.
- The item list (traits `ExchangeRateFn` [deprecated], `ExchangeRateFnV2`, `Interrupt`; module `random`; functions `evaluate`, `evaluate_with_interrupt`, `evaluate_preview_with_interrupt`, `get_completions_for_prefix`, `get_version`, `substitute_inline_fend_expressions`) is from https://docs.rs/fend-core/latest/fend_core/, checked 2026-12-02.
- The Context method signatures above, including the "currently has no effect" note on `set_current_time_v1` and the unstable serialisation format, are from https://docs.rs/fend-core/latest/fend_core/struct.Context.html, checked 2026-12-02.
- The `ExchangeRateFnV2` docs say: "If `options.is_preview()` returns true, implementors are encouraged to only return cached or pre-fetched results." https://docs.rs/fend-core/latest/fend_core/trait.ExchangeRateFnV2.html, checked 2026-12-02.
- FendResult methods, including the deprecation of `is_unit_type` in favour of `output_is_empty()` and the absence of an `attrs` accessor, are from https://docs.rs/fend-core/latest/fend_core/struct.FendResult.html, checked 2026-12-02.
- The fend changelog gives the history of `%`. v1.0.5: "Improve behaviour of percentages … `5% * 80kg` is now `4 kg`". v1.3.x: "You can now use the `of` operator to write e.g. `5% of 100`". v1.4.0: "Units like `%` and `million` are now simplified unless you explicitly convert your result to one of those units" (example `> 5%` → `0.05`, `> 0.5 to %` → `50%`). v1.4.8: `%` is modulo in `5 % 2` but "`5%` or `5% + 3` continues to be treated as a percentage". It also says v1.5.3 added comma decimal separators and v1.5.8 fixed "currency conversions if the decimal separator is set to comma". https://raw.githubusercontent.com/printfn/fend/main/CHANGELOG.md, checked 2026-12-02.
- The fend manual has no section on `%` outside the changelog; `%` is absent from the precedence table. The precedence table runs, highest to lowest: literals/parentheses; `of` (right); `!`; `^`, `**` (right); "`*`, `/`, `per`, function application (e.g. `sin 2`), `mod`" (left); mixed fractions/implicit sums; `+ - to as in`; `<< >>`; `& and`; `xor`; `| or`; `choose`; `permute`; lambdas; `=`; `;`. The manual also documents bitwise operators: "`&` is used for bitwise AND, `|` for bitwise OR, and `xor` for bitwise XOR", plus `0b`/`0o`/`0x` and `<base>#<number>`. https://printfn.github.io/fend/documentation/, checked 2026-12-02.
- Issue #264, "Adding percentages gives counterintuitive results", is **open**. It was opened by printfn on 2024-01-21, quoting `fend 90+10%` = `90.1` versus 99 in qalc, kalker and WolframAlpha. The only maintainer activity is the "enhancement" label. https://github.com/printfn/fend/issues/264, checked 2026-12-02.
- Issue #361, "Support percentage operations in expressions" (`299 + 21%` expected 361.79), was closed "as not planned" by the reporter on 2025-10-25, with no maintainer reply. https://github.com/printfn/fend/issues/361, checked 2026-12-02.
- Issue #379, "% should be treated as division by 100 instead of a unit", is open (2026-03-17) with no replies. https://github.com/printfn/fend/issues/379, checked 2026-12-02. Other percent issues: #227 "Feature Request: Percentages" (closed 2023-11-02), #166 "Overload `of` operator for percentages" (closed 2023-11-11), #164 (closed 2022-08-13). https://github.com/printfn/fend/issues?q=is%3Aissue+percent, checked 2026-12-02.
- Issue #221, "Exponentiation seems broken?": `sin(x)^2 + cos(x)^2` ≠ 1. printfn (owner) replied 2023-07-14: "This bug is caused by incorrect operator precedence handling", noted that `(sin x)**2 + (cos x)**2` is correct, and linked #76. It was closed as a duplicate of #76. https://github.com/printfn/fend/issues/221, checked 2026-12-02.
- Issue #76, "Rethink order of operations (multiplication/division)", is **open**, opened by printfn 2021-05-20 with examples "`sin pi/2` (parsed as `(sin pi)/2`)" and "`3sin 5`". It has no fix timeline. https://github.com/printfn/fend/issues/76, checked 2026-12-02.

**Gaps**
- The changelog does not say in which version `ExchangeRateFnV2` / `is_preview` appeared (only "Change the internal implementation of exchange rate handlers", v1.1.6). I did not search the git history.
- I did not check whether `Interrupt` is polled often enough for a hard deadline (e.g. in big-number exponentiation). Measure with a timer-based `Interrupt`.
- The 50-byte preview filter is from source (lib.rs), not from the prose docs.

## C4. Numbat: hex/binary literals and bitwise operations

**Takeaway.** The docs match the measurements in C5. Numbat documents `0x`/`0o`/`0b` literals, `bin`/`oct`/`dec`/`hex` (both as functions and as `->` targets), and `base(b, n)`. It documents **no bitwise operators or functions**. Bitwise support appears only as an unchecked "Bitwise? and, or, … / shl, shr" item in the open umbrella issue #144 (2023), with no implementation. If the launcher needs programmer-calculator bit ops, use fend (which documents `&`, `|`, `xor`, `<<`, `>>`) or handle them in our own pre-parser. Note that the old docs path `numbat.dev/doc/…` now returns 404; the docs live under `numbat.dev/docs/`.

**Cited findings**
- The Number notation page lists "`0x2A` — Hexadecimal", "`0o52` — Octal" and "`0b101010` — Binary". It says: "You can use the `bin`, `oct`, `dec` and `hex` functions to convert numbers to binary, octal, decimal and hexadecimal bases, respectively" and that they "are also available as targets of the conversion operator `->`/`to`" (e.g. `0xffee -> bin`, `2^16 - 1 -> hex`). It adds "You can also use `base(b, n)`" (e.g. `273 |> base(3)`). There is no mention of bitwise operators. https://numbat.dev/docs/basics/number-notation/, checked 2026-12-02.
- The string-functions reference gives the signatures `fn bin(x: Scalar) -> String`, `fn oct(x: Scalar) -> String`, `fn dec(x: Scalar) -> String`, `fn hex(x: Scalar) -> String`, `fn base(b: Scalar, x: Scalar) -> String` ("Convert a number to the given base."), plus `chr`/`ord`. There are no bitwise functions. https://numbat.dev/docs/prelude/functions/strings/, checked 2026-12-02.
- The Conversions page lists `42 -> bin`, `42 -> oct` and `2^31-1 -> hex` as conversion targets, alongside `-> human`, `-> DMS`, `-> tz(...)`, `-> chr`/`ord` and so on. https://numbat.dev/docs/basics/conversions/, checked 2026-12-02.
- The Operations precedence table, from high to low: postfix powers `x²`; factorial; `^`/`**`; implicit multiplication; unary minus; `per`; `/`; `*`; `+ -`; comparisons; logical `!`/`and`/`or`; `->`/`to`; `if then else`; `|>`. There are **no bitwise operators**, and `%` is absent. https://numbat.dev/docs/basics/operations/, checked 2026-12-02.
- The "Other functions" reference has no bitwise functions. https://numbat.dev/docs/prelude/functions/other/, checked 2026-12-02. The doc navigation (no operators/bitwise page) is at https://numbat.dev/docs/, checked 2026-12-02.
- Issue #144, "Support more mathematical functions" (open, opened by sharkdp 2023-09-08), has a "Bitwise?" section with "and, or, …" and "shl, shr" unchecked. On 2024-02-27 a contributor wrote "I'm interested in working on bit-wise operations", and sharkdp replied: "We could still look into getting bit-wise operations working with what we have at the moment." A 2024-04-01 comment asks for "bitwise operations on standard rust integer types". There is no linked PR. https://github.com/sharkdp/numbat/issues/144, checked 2026-12-02. An issue search for "bitwise" returns only #144 and #261 (lists, closed). https://github.com/sharkdp/numbat/issues?q=is%3Aissue+bitwise, checked 2026-12-02.
- Related open issue #792, "Live result preview in the interactive session" (2026-01-07). https://github.com/sharkdp/numbat/issues?q=is%3Aissue+xor+OR+shift+OR+%22bit%22, checked 2026-12-02.
- Old URLs https://numbat.dev/doc/ and https://numbat.dev/doc/number-notation.html return 404, while https://numbat.dev/docs/ returns 200 (curl, checked 2026-12-02).

**Gaps**
- I found no closed or merged PR adding bitwise ops, but I did not search PRs exhaustively (issues only).
- The Operations page does not state where ordinary function calls `f(x)` bind relative to `^`. The measurement in C5 fills this in: Numbat 1.24.0 evaluates `sin(pi/4)^2` as 0.5, so a call binds tighter than `^`.

## C5. Measured binary size and evaluation speed: fend-core, numbat, rink-core

**Takeaway**

fend-core is the cheapest engine to embed: zero dependencies, about 0.8 MB added to a stripped fat-LTO binary, and no start-up cost. rink-core is the fastest per evaluation (11–32 µs) but costs about 23–27 ms to build its context and 1.6 MB. Numbat is the heaviest on every axis measured: about 2.0 MB without default features (4.0 MB with them), a 29–33 ms prelude load, and 1–2 ms per evaluation. All three are fast enough to evaluate on every keystroke, provided the Numbat and rink contexts are built once off the UI thread.

**Cited findings**

All numbers below were measured in this session on 2026-12-02. Versions are the newest stable on crates.io that day: fend-core 1.5.9 (https://crates.io/crates/fend-core/1.5.9), numbat 1.24.0 (https://crates.io/crates/numbat/1.24.0), rink-core 0.9.0 (https://crates.io/crates/rink-core/0.9.0). The harness and raw criterion output are in `bench/` next to this file.

Environment: rustc 1.97.0, x86_64 Linux (glibc 2.39), 4 vCPUs of an Intel Xeon @ 2.30 GHz in a shared cloud VM. Each test binary reads one expression from `argv`, evaluates it and prints the result. "Added" is the binary size minus an empty baseline binary built with the same profile.

Binary size (bytes, stripped ELF):

| Build profile | Baseline | fend-core | numbat (no default features) | rink-core (`bundle-files`) |
|---|---|---|---|---|
| `opt-level=3`, fat LTO, `codegen-units=1`, `panic=abort` | 306,680 | 1,111,448 (+0.80 MB) | 2,295,080 (+1.99 MB) | 1,951,600 (+1.64 MB) |
| Same with `opt-level="z"` | 290,384 | 848,784 (+0.56 MB) | 1,633,640 (+1.34 MB) | 1,490,656 (+1.20 MB) |
| Cargo default release (no LTO, unwind), then `strip` | 344,736 | 1,428,960 (+1.08 MB) | 3,136,416 (+2.79 MB) | 2,331,936 (+1.99 MB) |

- numbat with its default features (`fetch-exchangerates`, `plotting`) under the fat-LTO profile: 4,293,816 bytes (+3.99 MB).
- Dependency count (`cargo tree -e normal`, unique crates excluding the test binary): fend-core 1 (itself only), rink-core 18, numbat 70 without default features and 144 with them.
- `cargo bloat --crates` 0.12.1 on the no-LTO build attributes `.text` as follows. fend: `fend_core` 749 KiB, `std` 290 KiB. numbat: `numbat` 1.1 MiB, `std` 396 KiB, `jiff` 217 KiB, `num_bigint` 51 KiB. rink: `rink_core` 809 KiB, `std` 349 KiB, `jiff` 139 KiB, `num_bigint` 92 KiB. cargo-bloat labels its own attribution as approximate, and it counts code only, not the embedded unit-definition data.

Speed (criterion 0.5 point estimates, second of two runs; the first run agreed within about 25%):

| Case (expression in each engine's syntax) | fend-core | numbat | rink-core |
|---|---|---|---|
| Context creation | 15 ns (lazy) | 32.6 ms (`use prelude`) | 22.9 ms (`simple_context`) |
| First evaluation on a fresh context (`5 km to miles`) | 99 µs | not measured separately | not measured separately |
| Arithmetic `(2 + 3) * 4 / 7 - 1.5^2` | 41 µs | 1.58 ms | 11 µs |
| Unit conversion `5 km → miles` | 107 µs | 1.19 ms | 32 µs |
| Compound units `60 mph * 2.5 hours → km` | 159 µs | 1.22 ms | 25 µs |
| Functions `(sin(pi/4))^2 + sqrt(2)` | 108 µs | 1.85 ms | 27 µs |
| Rejecting non-maths input `hello world` | 43 µs | 0.75 ms | 0.35 ms |

- Whole-process wall time for one conversion (spawn, evaluate, print; median of 60 runs): baseline 1.4 ms, fend 1.6 ms, rink 24 ms, numbat 35 ms.
- Numbat keeps state between `interpret` calls. Evaluating on a clone of a pre-built context instead (so user input cannot leak definitions into later queries) costs 1.5–1.8 ms per query.
- rink-core 0.9.0 does not compile on its own with only `bundle-files` enabled: it declares `serde` with `default-features = false` but needs serde's `std` implementations (114 errors such as `String: serde::Deserialize is not satisfied`). It builds once anything else in the graph enables `serde/std`; the harness adds `serde = { version = "1", features = ["std"] }` for that reason. Manifest: https://docs.rs/crate/rink-core/0.9.0/source/Cargo.toml (checked 2026-12-02).

Behaviour observed while testing (same versions, run 2026-12-02):

| Input | fend-core 1.5.9 | numbat 1.24.0 | rink-core 0.9.0 |
|---|---|---|---|
| `120 + 15%` | 120.15 | 120.15 | 120.15 |
| `120 - 15%` | 119.85 | 119.85 | 119.85 |
| `15% of 120` | 18 | error (`of` unknown) | error |
| `120 * 15%` | `1800%` | 18 | 18 |
| `sin(pi/4)^2` | 0.578… (parsed as `sin((pi/4)^2)`) | 0.5 | 0.4999999 |
| `0xFF + 0b1010` | `0x109` | 265 | 265 |
| `255` to hex | `0xFF to binary` → `11111111` | `255 -> hex` → `"0xff"` | `255 -> hex` → `ff` |
| `5 & 3`, `5 \| 3`, `5 xor 3`, `1 << 4` | 1, 7, 6, 16 | all four rejected | `xor` → 6, `<<` → 16, `&` rejected, `\|` read as division |
| `1,000 + 1` | 1001 | error | 1 (wrong) |
| `3d` | `3 d` | `3 day` | `3 day, 0 second` |
| `2026-12-02` | 2012 | 2012 | 2012 |
| `42` | 42 | 42 | 42 |
| `1password`, `v1.2.3`, `hello world` | error | error | error |
| `10 USD to EUR` with no rates loaded | error "exchange rates are not available" | error (`USD` unknown; the currency module is not in the prelude build tested) | returns the text `USD: ` with no value |

- None of the three engines treats `120 + 15%` as "add 15 percent" (138). Each reads `%` as the number 0.01. A launcher that wants the Soulver-style result has to rewrite the expression before evaluation.
- The last five rows are the false-positive risk: a lone number, a date and `3d` all evaluate successfully, so "the engine returned Ok" is not a sufficient test for showing a calculator row.

**Gaps**

- Measured on Linux x86_64 only. Sizes for macOS (Mach-O, arm64) and Windows (PE, MSVC) were not measured and will differ.
- The VM is shared and was under load from other jobs (load average 1.5–3 on 4 vCPUs), so treat timings as order-of-magnitude. They were not repeated on laptop-class hardware.
- Numbat's cost with the currency module loaded, and each engine's cost with live exchange rates, were not measured.
- Peak memory per engine was not measured.

## C6. Does Raycast's calculator use SoulverCore?

**Takeaway.** I found **no primary statement** from Raycast or Soulver/Acqualia that Raycast's calculator runs on SoulverCore. The Raycast manual and changelogs never name an engine, and Soulver's own Raycast page only says Raycast "supports many of the natural language phrases you're familiar with from Soulver". The "Raycast uses Soulver's engine" claim exists only in secondary sources. The question is now partly moot: on 2026-11-13 Raycast shipped "a brand new Calculator… rebuilt from scratch" on macOS **and** Windows the same day. That points to one shared cross-platform engine, but it is still unnamed. SoulverCore itself is source-unavailable binary Swift, commercially licensed. Windows, Linux and Android builds exist on request, so a non-Apple app can licence it, but only through a direct deal with Soulver.

**Cited findings**
- Raycast manual, Calculator: always available in Root Search (type an expression, the answer shows on the right). It handles units, CSS units and currency "including crypto", with a refresh-rates action. Some features need keyword prefixes (`weather in`, `flight`, `time in`, `diff`, `contrast`/`lighten`). "Available on: Mac, Windows, iOS." No engine is named. https://manual.raycast.com/calculator.md (checked 2026-12-02)
- Raycast macOS v2.12 changelog (dated November 13, 2026): "A brand new Calculator. We rebuilt the calculator from scratch." "It's 60x faster and uses 65% less memory, and it understands a lot more." It adds weather, flights, travel times, places, dates/time, functions, money and units. "Discounts always subtract, tips always add." No engine, Soulver or Rust mention. https://www.raycast.com/changelog/macos/2-12 (checked 2026-12-02)
- Raycast Windows 2.12 changelog (2026-11-13): "We rebuilt the calculator from scratch. It's 60x faster and uses 65% less memory". The same release on both platforms, with no engine named. https://www.raycast.com/changelog/windows/2-12.md (checked 2026-12-02)
- Raycast for Windows blog: says nothing about the calculator engine. It says only "our API is designed to be cross-platform". https://www.raycast.com/blog/raycast-for-windows (checked 2026-12-02)
- Soulver documentation, "Alfred & Raycast" (primary, Soulver side): "Raycast is a modern launcher & productivity tool that ships with a powerful natural language calculator out-of-the-box. A dedicated Soulver extension would be redundant because you can invoke the Raycast calculator by simply typing a math expression. You'll be pleasantly surprised to find that Raycast supports many of the natural language phrases you're familiar with from Soulver." It does **not** say SoulverCore powers it. https://documentation.soulver.app/documentation/integrations/alfred-and-raycast (checked 2026-12-02)
- Wikipedia, Raycast (software) (secondary): no Soulver mention. It cites the Windows public beta from 20 Nov 2025. https://en.wikipedia.org/wiki/Raycast_(software) (checked 2026-12-02)
- Secondary: pane-app issue #472 says "Raycast documents its calculator only by example. It doesn't say it is built on SoulverCore", and calls Soulver-only features "likely but **unconfirmed** in Raycast". https://github.com/pane-app/pane/issues/472 (checked 2026-12-02)
- Secondary: the "Flare" Raycast-compatible Linux launcher blog: "For the calculator, I integrated SoulverCore via a Swift wrapper compiled for Linux… Shoutout to the Soulver team for helping with a custom build!" This proves SoulverCore can be licensed and built for Linux by third parties. https://byteatatime.dev/posts/recreating-raycast/ (checked 2026-12-02)
- SoulverCore README: "the same math library used inside the shipping version of Soulver". It "builds for macOS (universal), iOS/iPadOS & Mac Catalyst"; "Windows, Linux & Android builds are also available". Licence: "You may use SoulverCore in personal or private projects. Please email us if you wish to use SoulverCore in a publicly available, or commercial project. We have various options available depending on your user base size, including a free license (with attribution)." Requires Xcode 26+ / Swift 6.2. `soulver.app/core` redirects here. https://github.com/soulverteam/SoulverCore (checked 2026-12-02)
- SoulverCore latest release: 3.5.1, "23 Aug" (the page does not show the year). https://github.com/soulverteam/SoulverCore/releases (checked 2026-12-02)

**Gaps**
- There is no Raycast acknowledgements/credits page, staff X post or raycast/extensions issue tying the Raycast calculator to SoulverCore. I tried the manual, the macOS and Windows 2.12 changelogs, the Windows blog, Wikipedia, and two web searches (including site:x.com/twitter.com). X/Twitter itself was not fetched directly.
- The engine behind the rebuilt 2.12 calculator (in-house? Rust? still SoulverCore?) is not stated anywhere I could open.
- SoulverCore pricing is not published. Windows/Linux builds are "available" only on request; there is no public binary.
- I could not open the LICENSE.md text (the raw URL at /main/LICENSE returned 404). The terms quoted above come from the README.

## C7. Calculators in Alfred, Flow Launcher, KRunner, Albert, Numi and PowerToys

**Takeaway.** Every open-source launcher reuses an off-the-shelf expression engine:
- Flow Launcher and PowerToys Run use Mages (.NET).
- PowerToys Command Palette uses ExprTk, wrapped in C++/WinRT. The Windows Calculator engine is not reused.
- KRunner and Albert use libqalculate. Units and currency come "for free" there, but Albert turns units off in global (un-prefixed) queries by default.

Almost all of them run the calculator on **every** query, gated by character whitelists and "did it evaluate" checks rather than an explicit operator requirement. KRunner is the notable exception: it suppresses results equal to the input. Albert's split looks like a good model for us: global queries get plain maths only, and units/functions/unknowns are enabled only behind a trigger (`=`). Alfred's split is a similar two-mode idea. Numi is a closed-source commercial app with a mixed-licence repo and a stale changelog, so it is not a reusable engine.

| Launcher | Engine | Trigger behaviour | Units / currency | Key detail |
|---|---|---|---|---|
| Alfred (macOS) | Standard calculator (engine not named) + **GCMathParser** for advanced mode | Standard: always on, just type. Advanced: prefix `=`. Both are toggled in Features > Calculator | Not in the calculator page; currency symbols are *ignored* | In advanced mode `%` is modulo |
| Flow Launcher | **Mages** (`Mages.Core`) | `ActionKeyword: "*"` = global (every query) | None in this plugin | No plain-number or operator check: `5` gives `= 5` |
| PowerToys Run | **Mages** (`Mages.Core`) | Global by default; direct activation `=` | Separate Unit Converter plugin (`%%`), no currency | `InputValid` regex whitelist; plain numbers pass; trailing operator rejected |
| PowerToys Command Palette | **ExprTk** via C++/WinRT `CalculatorEngineCommon` | Type an expression, or `=` + space | Not stated | Same `InputValid` approach; no operator requirement |
| KRunner (Plasma) | **libqalculate** (`QalculateEngine`) | Global | libqalculate units/currency loaded (`loadExchangeRates`) | Rejects letters (except known functions/hex), needs ≥1 digit and ≥2 chars, and **only matches if result ≠ input** |
| Albert | **libqalculate** (`albert-plugin-calculator-qalculate`, MIT). The old muparser plugin is gone from the submodule list | Global **and** trigger `=` | Units/functions in global query off by default; enabled on trigger | Errors shown only with trigger; no result≠input check |
| Numi | Proprietary (not disclosed) | Notepad-style app; `numi-cli`; Alfred workflow needs the CLI | Yes (product feature, not verified here) | Download 3.35.743; repo changelog last entry 3.32 (Apr 2023) |

**Cited findings**
- Alfred: "The advanced calculator uses GCMathParser and can be used by prefixing your calculation with the equal sign =". Both Standard and Advanced are enabled under Features > Calculator, and input/output separators follow the locale. In advanced mode "% is used for the modulo operation". Currency symbols are ignored, and there is no mention of unit conversion. https://www.alfredapp.com/help/features/calculator/ (checked 2026-12-02)
- Flow Launcher Calculator `plugin.json`: `"ActionKeyword": "*"`, Version 1.0.0, C#. https://raw.githubusercontent.com/Flow-Launcher/Flow.Launcher/dev/Plugins/Flow.Launcher.Plugin.Calculator/plugin.json (checked 2026-12-02)
- Flow `Main.cs`: `using Mages.Core;` and `MagesEngine.Interpret(expression)`. It rejects only empty input, null/empty/NaN results, `Function` results and exceptions. There is no plain-number exclusion. https://raw.githubusercontent.com/Flow-Launcher/Flow.Launcher/dev/Plugins/Flow.Launcher.Plugin.Calculator/Main.cs (checked 2026-12-02)
- Flow `MainRegexHelper.cs`: number regex `-?[\d\.,'  ]+` plus a function-name whitelist regex. https://raw.githubusercontent.com/Flow-Launcher/Flow.Launcher/dev/Plugins/Flow.Launcher.Plugin.Calculator/MainRegexHelper.cs (checked 2026-12-02)
- PowerToys Run docs: Calculator direct activation `=`. Unit converter `%%` covers acceleration…volume, with no currency. The docs warn that activation characters such as `.`, `,`, `+`, `-`, `(` "may conflict with global queries". The calculator handles implied multiplication `2(3+4)` and respects system number format. https://learn.microsoft.com/en-us/windows/powertoys/run (checked 2026-12-02; page ms.date 2026-09-14)
- PowerToys Run `CalculateEngine.cs`: `using Mages.Core;` and `_magesEngine.Interpret(input)`. https://raw.githubusercontent.com/microsoft/PowerToys/main/src/modules/launcher/Plugins/Microsoft.PowerToys.Run.Plugin.Calculator/CalculateEngine.cs (checked 2026-12-02)
- PowerToys Run `CalculateHelper.InputValid`: an anchored whitelist regex `RegValidExpressChar` (digits, operators, `pi`, `e`, hex/bin/oct, named functions), a bracket-balance check and a trailing-operator rejection. A plain number such as `42` passes. https://raw.githubusercontent.com/microsoft/PowerToys/main/src/modules/launcher/Plugins/Microsoft.PowerToys.Run.Plugin.Calculator/CalculateHelper.cs (checked 2026-12-02)
- PowerToys Run `Main.cs`: `isGlobalQuery = string.IsNullOrEmpty(query.ActionKeyword)`. "Replace input" applies only when the query is not global and ends with `=`. https://raw.githubusercontent.com/microsoft/PowerToys/main/src/modules/launcher/Plugins/Microsoft.PowerToys.Run.Plugin.Calculator/Main.cs (checked 2026-12-02)
- Command Palette docs: "Type a math expression like `23*47` or `sqrt(256)`, or type `=` followed by a space. The calculator supports the same operations as the PowerToys Run Calculator plugin, including … `logn(x, base)` … `root(x, n)`." https://learn.microsoft.com/en-us/windows/powertoys/command-palette/overview (checked 2026-12-02; ms.date 2026-10-14)
- CmdPal Calc csproj references `common\CalculatorEngineCommon\CalculatorEngineCommon.vcxproj`, with no Mages package. https://raw.githubusercontent.com/microsoft/PowerToys/main/src/modules/cmdpal/ext/Microsoft.CmdPal.Ext.Calc/Microsoft.CmdPal.Ext.Calc.csproj (checked 2026-12-02)
- `CalculatorEngineCommon` readme: "This project wraps the exprtk expression parsing library with a C++/WinRT component… designed specifically to provide calculation support for the CmdPal calculator extension". The files include `exprtk.hpp` and `ExprtkEvaluator.cpp`. There is no Windows Calculator (calc.exe engine) reuse. https://github.com/microsoft/PowerToys/tree/main/src/common/CalculatorEngineCommon (checked 2026-12-02)
- CmdPal `CalculateEngine.cs`: `_calculator.EvaluateExpression(input)`. It rejects "ParseError", "NaN" and "inf" results, and a division-by-zero regex runs first. https://raw.githubusercontent.com/microsoft/PowerToys/main/src/modules/cmdpal/ext/Microsoft.CmdPal.Ext.Calc/Helper/CalculateEngine.cs (checked 2026-12-02)
- CmdPal `CalculateHelper.InputValid`: the same whitelist regex as Run, plus scientific notation. `EndsWithBinaryOperator` rejects a trailing `+ - * / % ^ = & | \ ( [`. A plain number passes. https://raw.githubusercontent.com/microsoft/PowerToys/main/src/modules/cmdpal/ext/Microsoft.CmdPal.Ext.Calc/Helper/CalculateHelper.cs (checked 2026-12-02)
- KRunner `calculatorrunner.cpp` (plasma-workspace master): it trims and removes spaces, rejects queries under 2 chars, and supports an `=` prefix for base prefixes and a trailing `=`. A function call is accepted only if the function is known. Otherwise any letter rejects the query ("not just numbers and symbols, so we return") and at least one digit is required. A match is added only when `(!result.isEmpty() && (foundPrefix || result != cmd))`, so a bare `42` produces no row. Easter egg: "universe"/"life" give 42. https://invent.kde.org/plasma/plasma-workspace/-/raw/master/runners/calculator/calculatorrunner.cpp (checked 2026-12-02)
- KRunner `qalculate_engine.cpp`: `#include <libqalculate/Calculator.h>` etc., plus `CALCULATOR->loadGlobalCurrencies(); CALCULATOR->loadExchangeRates();`. https://invent.kde.org/plasma/plasma-workspace/-/raw/master/runners/calculator/qalculate_engine.cpp (checked 2026-12-02)
- Albert `.gitmodules`: the calculator plugin is `plugins/calculator-qalculate`, from `https://github.com/albertlauncher/albert-plugin-calculator-qalculate.git`. There is no muparser plugin among the ~31 plugins. https://raw.githubusercontent.com/albertlauncher/albert/main/.gitmodules (checked 2026-12-02)
- Albert calculator repo: "Evaluate math expressions", MIT licence. https://github.com/albertlauncher/albert-plugin-calculator-qalculate (checked 2026-12-02)
- Albert `plugin.cpp`:
  - `defaultTrigger()` returns `"="`, and `rankItems()` also runs on global queries.
  - Errors are shown only `if (!ctx.trigger().isEmpty())`.
  - Settings `units_in_global_query` and `functions_in_global_query` both default to false.
  - With the trigger, it sets `functions_enabled`, `units_enabled` and `unknowns_enabled = true`.
  - It calls `loadExchangeRates()` and `loadGlobalCurrencies()` on a background thread.
  - There is no result≠input or operator check.

  https://raw.githubusercontent.com/albertlauncher/albert-plugin-calculator-qalculate/main/src/plugin.cpp (checked 2026-12-02)
- Secondary: the older AUR albert-git listed `muparser: Calculator plugin` and current AUR albert lists `libqalculate` (optional, calculator plugin). This confirms the muparser to libqalculate switch, date unknown. https://aur.archlinux.org/pkgbase/albert-git and https://aur.archlinux.org/packages/albert/ (search snippets only, not opened; secondary)
- Numi site: Mac download `updates/3.35.743/Numi.dmg`, Windows installer (Electron path "electron/latest"), "Numi for Linux" listed with no visible link, "Numi CLI" listed. https://numi.app/ (checked 2026-12-02)
- Numi buy page: no price shown. The licence unlocks "unlimited notes and iCloud sync". It is also on Setapp, with Paddle as seller of record. https://numi.app/buy/ (checked 2026-12-02)
- Numi GitHub repo: folders `alfred/` and `plugins/`; MIT `license.txt` (2018, Dmitry Nikolaev). It contains the Alfred workflow, plugins and docs, not the app engine. `numi-cli` installs via a shell script or Homebrew and lacks localization, dates, timezones, variables and plugins. The Alfred workflow requires the CLI. https://github.com/nikolaeu/numi and https://raw.githubusercontent.com/nikolaeu/numi/master/license.txt (checked 2026-12-02)
- Numi changelog: latest entries are 3.32 (Apr 04 2023), 3.31 (Dec 07 2022) and 3.30 (May 14 2022, "Disable engine cache via user defaults"). The changelog lags the 3.35 binary. https://raw.githubusercontent.com/nikolaeu/numi/master/changelog.md (checked 2026-12-02)

**Gaps**
- Alfred's *standard* calculator engine is not named on the help page (presumably in-house). Alfred's unit/currency conversion is not covered there.
- Flow Launcher and PowerToys Run Mages versions were not checked (I did not open csproj/Directory.Packages.props).
- KRunner unit conversion is a separate "Unit Converter" runner (KUnitConversion). I did not open it. Whether libqalculate's `loadExchangeRates` downloads automatically, and from which source, was not verified.
- Albert README body did not render. Global-query behaviour comes from reading plugin.cpp.
- Numi: price not visible; engine undisclosed (assumed proprietary); Linux build availability unclear; exact maintenance status unclear beyond the 3.35.743 download and the 2023 changelog.

## C8. False-positive calculator rows: complaints and fixes

**Takeaway**
- **What breaks.** Concrete reports cluster around four kinds of input:
  - non-Latin text or letters evaluating to garbage or `0`;
  - `NAME=` env-var strings parsed as equations;
  - numeric filenames being hidden behind a calculator row;
  - date-like and phone-like hyphenated strings (`2024-05`, `555-1234`) being read as subtraction.
- **What fixed it.** Maintainers repeatedly resolved these with the same handful of rules:
  - suppress the row when the expression is invalid or the result equals the input (KRunner);
  - require `=` for anything containing letters or units (KRunner 2013; Albert's "units/functions in global query" defaulting off);
  - never let the calculator row replace other results (ueli v9);
  - special-case date and phone patterns while keeping `=` as a force-evaluate escape hatch (fastlight).
- **Recommendation for us.** Global calculator rows should require an operator or function, suppress result==input, apply a letters/units whitelist, and add hyphen-pattern exclusions. `=` should be the explicit override.
- **Search coverage.** I did *not* find a filed issue for the specific examples "1password", "3d", version numbers or IP addresses in the listed trackers. Search engines surfaced mostly "wrong result" and precision bugs.

| # | Project / ref | Triggering input | Symptom | Resolution |
|---|---|---|---|---|
| 1 | KDE bug 454132 (krunner/calculator) | `SDL_VIDEODRIVER=`, `GNUPGHOME=` (env-var strings) | "Gibberish from calculator krunner", some crashes | Commit 4b35701 "runners/calculator: Do not show results when expression is invalid" (A. Lohnau, 25 Jul 2022, Plasma 5.26) |
| 2 | KDE bug 321803 | Greek text `ασδφ` | Calculator row showing `0` | Commit efbfaf6 "Replace regexp with explicit character category check… Fixes calculator appearing when entering non-latin characters" (4.11.5, 1 Jan 2014) |
| 3 | KDE bug 326059 | `ln(10)`, `1e10` (letters now *blocked* after #2) | Legit maths no longer evaluated | Commit ceb3114 "Fix krunner calculator letter check. To make it work, you have to start or end the calculator input with a '=' symbol again. For inputs not containing letters, you can still omit it." (4.11.3, 30 Oct 2013). This is the "require `=` for letters" rule |
| 4 | ueli #880 | Numeric filename `123456.png` (typing `123456`) | "the calculator plugin takes over for number inputs, hiding any further suggestions" | Closed completed 17 May 2024: "This should be fixed in the latest beta version of ueli v9" (other results are shown alongside) |
| 5 | elboletaire/fastlight PR #22 (merged 10 Oct 2026) | `2024-05`, `12-2025`, `2024-0` (mid-typing a date), `555-1234` | Shown as subtraction "Top Hits" | Patterns excluded in normal mode. "`10-3` still calculates, and `=` keyword mode still does the math." The same PR stops `todo.org` / `model.pt` from being treated as URLs |
| 6 | Albert changelog v0.26.3 (2024-09-07) | Words parsed as units/functions by libqalculate in global query | (no issue text found) | "Add option: Units in global query / Add option: Functions in global query". plugin.cpp defaults both to `false` and enables them only with the `=` trigger |
| 7 | Flow Launcher PR #4454 (merged 1 Nov 2026, milestone 2.2.0) | Typing `1+2+3+4+5` | Every keystroke's partial result (`1`, `1+2`…) saved to history, because results show without Enter | 800 ms debounce for "On Query" history, or save only "On Enter" |
| 8 | KRunner current code (not an issue) | Bare `42` | Not shown | `if (!result.isEmpty() && (foundPrefix \|\| result != cmd))`: the row appears only if the result differs from the input |

**Cited findings**
- KDE 454132: inputs "SDL_VIDEODRIVER= gibberish", "GNUPGHOME= gibberish". Fixed by commit 4b35701a "runners/calculator: Do not show results when expression is invalid", 2022-07-25, in 5.26. https://bugs.kde.org/show_bug.cgi?id=454132 (checked 2026-12-02)
- KDE 321803: "ασδφ" returned 0. Fixed by efbfaf68 "Replace regexp with explicit character category check… Fixes calculator appearing when entering non-latin characters", 4.11.5. https://bugs.kde.org/show_bug.cgi?id=321803 (checked 2026-12-02)
- KDE 326059: fixed by ceb3114f "Fix krunner calculator letter check", which says letters require a leading or trailing `=`, 4.11.3. https://bugs.kde.org/show_bug.cgi?id=326059 (checked 2026-12-02)
- KDE krunner calculator bug list: 77 bugs, none about dates, phone numbers, IPs or version strings. https://bugs.kde.org/buglist.cgi?product=krunner&component=calculator&query_format=advanced&bug_status=__all__ (checked 2026-12-02)
- ueli #880: "the calculator plugin takes over for number inputs, hiding any further suggestions". The maintainer says it is fixed in the v9 beta, and the issue was closed on 2024-05-17. https://github.com/oliverschwendener/ueli/issues/880 (checked 2026-12-02)
- fastlight PR #22: "Year-month and phone-like inputs: `2024-05`, `12-2025`, `2024-0`, `555-1234`. These stay plain searches in normal mode. `10-3` still calculates, and `=` keyword mode still does the math." Merged 2026-10-10. https://github.com/elboletaire/fastlight/pull/22 (checked 2026-12-02)
- Albert CHANGELOG: v0.26.3 (2024-09-07) "calculator_qalculate – Add option: Units in global query – Add option: Functions in global query". v0.22.5 (2023-09-22) "muparser Archive muparser. One calculator is enough." v0.19.4 (2023-01-22) "qalc v1.0 Prototype". https://raw.githubusercontent.com/albertlauncher/albert/main/CHANGELOG.md (checked 2026-12-02)
- Flow PR #4454: "Currently, the calculator plugin returns results even when the Enter key is not pressed… every partial expression can be added to the history". 800 ms debounce. Merged 2026-11-01. https://github.com/Flow-Launcher/Flow.Launcher/pull/4454 (checked 2026-12-02)
- Ulauncher calc mode (heuristic reference): `matches_query_str` uses an `ast` parse. A bare number literal counts as maths, but a lone constant name such as `pi` does not. Operands must be numbers, known constants or known functions. https://raw.githubusercontent.com/Ulauncher/Ulauncher/main/ulauncher/modes/calc/calc_mode.py (checked 2026-12-02)
- PowerToys Run docs warn that activation characters such as `.`, `,`, `+`, `-`, `(` "may conflict with global queries… using `(` breaks global calculation queries starting with an opening parenthesis". https://learn.microsoft.com/en-us/windows/powertoys/run (checked 2026-12-02)
- Secondary (search-result snippet, not opened; PR returned 404 on fetch): dkhlapov/gutter PR #73 reportedly notes "a lone number or constant (42, pi) is not a calculation, so app search is unchanged." https://github.com/dkhlapov/gutter/pull/73 (fetch 404, 2026-12-02)

**Gaps**
- I found no filed issue for the specific examples ("1password", "3d", version numbers like `1.2.3`, IP addresses, a lone number) in microsoft/PowerToys, Flow-Launcher, albertlauncher, raycast/extensions, Ulauncher, numbat, fend or cerebro. What I tried: about 10 web searches, plus GitHub issue searches on PowerToys ("calculator global", "single number", "only a number", "fallback cmdpal", calculator in:title), Flow (calculator, calculator in:title), ueli (calculator) and Ulauncher (calculator). The hits were precision, locale or crash bugs.
- I did not search numbat, fend or raycast/extensions issue trackers directly.
- Raycast's calculator is closed-source, and I found no public tracker entry on its trigger heuristics.
- Albert: I did not find the issue that motivated the v0.26.3 options.

## C9. Natural-language date crates and jiff 1.0

**Takeaway.** **jiff reached 1.0** on 2026-11-15, and 1.1.0 was published on crates.io today (2026-12-02T00:48Z; the changelog dates it 2026-12-01). The maintainer commits to "1.x.y" indefinitely, so it is safe to build on. The 1.0 release renamed `Zoned` to `ZonedDateTime`. For "next friday / in 3 days / 2 weeks ago" the best-maintained options are:
- **interim 0.2.3** (2026-11-24, MIT): a chrono-english rewrite with optional `jiff_1`, `chrono_0_4` and `time_0_3` back-ends, and no_std support. It is the most flexible fit if we standardise on jiff.
- **parse_datetime 0.18.0** (2026-11-22, MIT, uutils, built on jiff ^1.0): GNU `date -d` semantics ("+3 days", "next week", "2 days ago"). No weekday phrases are listed.
- **two_timer 3.0.0** (2026-11-21, MIT, chrono): returns time *ranges* and has the richest grammar ("2 weeks ago", "next weekend", "ten seconds from now").

jiff's own "friendly" format parses only *durations* ("2h 30m", "1 day ago"), not dates like "next friday". `dateparser` handles absolute formats only. `date_time_parser` (2022) and `human-date-parser` (2025-03) are stale.

| Crate | Licence | Latest (crates.io) | Date lib | Relative inputs documented | Maintenance signal |
|---|---|---|---|---|---|
| chrono-english | MIT | 0.2.1, 2026-08-26 | chrono 0.4 (no default features, `alloc`) | "next friday 8pm", "last Friday", "April 1", "2 days", "15m ago", "two days ago" (parse_duration), today/yesterday/tomorrow | Revived by the original author: 0.2.0 (2026-08-21), commits through 2026-08-26. 17 open issues, 3 PRs |
| interim | MIT | 0.2.3, 2026-11-24 | optional `chrono_0_4`, `time_0_3`, `jiff_0_1`, `jiff_0_2`, `jiff_1`. no_std | Same grammar as chrono-english plus now/today/yesterday/tomorrow/next/last/"ago". Error spans | Active (0.2.2 2026-11-05, 0.2.3 2026-11-24 added jiff 1) |
| parse_datetime (uutils) | MIT | 0.18.0, 2026-11-22 | jiff ^1.0 (+winnow) | "-1 hour", "+3 days", "next week", "last year", now/today/yesterday/tomorrow, "ago"/"hence", "@unix", chained "2 days 2 hours ago", absolute datetimes | Very active (0.15 → 0.18 between 2026-07 and 2026-11) |
| two_timer | MIT | 3.0.0, 2026-11-21 | chrono 0.4 (+pidgin) | today, tomorrow, last month, next weekend, "2 weeks ago", "ten seconds from now", "1 week after May first", "Monday through next Thursday", returns ranges | Revived: 2.3.0 and 3.0.0 both on 2026-11-21 after 2023 |
| fuzzydate | MIT | 0.4.1, 2026-04-05 | chrono 0.4 | "five days after this friday", "tomorrow at noon", "3 weeks ago", "<duration> ago/after/before/from". Grammar comment: "TODO: in <num> <duration>" | Moderate (0.3.0 2025-11 → 0.4.1 2026-04) |
| human-date-parser | MIT | 0.3.1, 2025-03-27 | chrono 0.4 (pest) | "In 3 days", "Last Friday at 19:45", "This Friday 17:00", "10 hours and 5 minutes ago", "Overmorrow" | Quiet since 2025-03. 2 open issues |
| dateparser | MIT | 0.3.1, 2026-03-25 | chrono 0.4 | **Absolute only** (unix ts, RFC 3339/2822, "May 6 at 9:24 PM", "6:15pm"). No "next friday" | 14 issues, 6 PRs |
| date_time_parser | MIT | 0.2.0, 2022-08-29 | chrono 0.4 + regex | "Lunch on June 5th" (NaiveDate/NaiveTime extraction) | Stale since 2022 |
| jiff `fmt::friendly` | Unlicense OR MIT | jiff 1.1.0, 2026-12-02 | jiff | Durations only: "40d", "2h 30m", "1 day", grammar allows a trailing `ago` | n/a |

**Cited findings**
- jiff versions: 1.1.0 (2026-12-02), 1.0.3 (2026-11-24), 1.0.2 (2026-11-21), 1.0.1 (2026-11-18), **1.0.0 (2026-11-15)**, last 0.2.x = 0.2.46. Licence `Unlicense OR MIT`. https://crates.io/api/v1/crates/jiff, checked 2026-12-02.
- The jiff CHANGELOG 1.0.0 (2026-11-15) entry says: "This marks the Jiff 1.0 release. Barring some unforeseen major problem with the API, this release marks an indefinite commitment to 1.x.y. Consumers of this library should feel confident about putting Jiff types into their public API. New major versions of Jiff will not be made lightly." It also says "the `Zoned` type has been renamed to `ZonedDateTime`" (with `Timestamp::to_zoned` → `to_zoned_datetime`), MSRV bumped to 1.85, and `Span::to_friendly` added. The 1.1.0 header reads "(2026-12-01)". https://raw.githubusercontent.com/BurntSushi/jiff/master/CHANGELOG.md, checked 2026-12-02.
- The jiff README MSRV policy: MSRV `1.85.0`; "Jiff will limit MSRV increases to minor version updates". https://raw.githubusercontent.com/BurntSushi/jiff/master/README.md, checked 2026-12-02.
- jiff friendly format docs (1.1.0): "A bespoke but easy to read format for Span and SignedDuration". Examples are "40d", "2h 30m" and "1 day", and the grammar includes `direction = ws 'ago'`. There are no weekday or "tomorrow" forms. https://docs.rs/jiff/latest/jiff/fmt/friendly/index.html, checked 2026-12-02.
- chrono-english 0.2.1 (2026-08-26), published by stevedonovan, depends on chrono ^0.4 and scanlex ^0.2. https://crates.io/api/v1/crates/chrono-english and https://crates.io/api/v1/crates/chrono-english/0.2.1/dependencies, checked 2026-12-02. The lib docs list the supported forms ("next friday 8pm", "last Friday", "2 days", "3h", `parse_duration("15m ago")`) and note that 'next Friday' means this coming Friday in `Dialect::Us` and +7 days otherwise. There is no "in N days" keyword in parser.rs. Source: the 0.2.1 crate download, https://crates.io/api/v1/crates/chrono-english/0.2.1/download, checked 2026-12-02. Recent commits: 2026-08-26 "Issue #38: regression with bare month names", 2026-07-28 "rework of parser to be more flexible". https://github.com/stevedonovan/chrono-english/commits/master, checked 2026-12-02. Repo: 17 open issues, 3 PRs, not archived. https://github.com/stevedonovan/chrono-english, checked 2026-12-02.
- The interim README says: "chrono-english is not actively maintained: …/issues/22", "supports `no_std`, as well as the `time` and `jiff` crates". It lists the features `chrono_0_4`, `time_0_3`, `jiff_0_1`, `jiff_0_2`, `jiff_1`, `fancy-diagnostics` and MSRV 1.81. https://raw.githubusercontent.com/conradludgate/interim/HEAD/README.md, checked 2026-12-02. That cited issue #22 is actually "Release 0.1.7 includes Cargo.lock", closed 2025-07-30, so the "not maintained" claim is stale given chrono-english's 2026 releases. https://github.com/stevedonovan/chrono-english/issues/22, checked 2026-12-02. interim CHANGELOG: "0.2.3 - 2026-11-24 … Optional `jiff_1` provider for Jiff 1.0 date, time and `ZonedDateTime` types". https://raw.githubusercontent.com/conradludgate/interim/HEAD/CHANGELOG.md, checked 2026-12-02. Its dependencies are logos ^0.15 plus optional chrono, time and jiff ^1/^0.2/^0.1. https://crates.io/api/v1/crates/interim/0.2.3/dependencies, checked 2026-12-02.
- The parse_datetime README: "Relies on Jiff". Supported forms: "`num` `unit` (e.g., "-1 hour", "+3 days")", "now" or "today", "yesterday", "tomorrow", "ago"/"hence", "next"/"last" with unit, "@0" unix timestamps, chaining "2 days 2 hours ago". Units: fortnight/week/day/hour/minute/second. https://raw.githubusercontent.com/uutils/parse_datetime/HEAD/README.md, checked 2026-12-02. 0.18.0 (2026-11-22) depends on jiff ^1.0.0, winnow ^1.0.0 and num-traits. https://crates.io/api/v1/crates/parse_datetime/0.18.0/dependencies, checked 2026-12-02.
- The two_timer README example list includes "2 weeks ago", "ten seconds from now", "next weekend" and "1 week after May first". https://raw.githubusercontent.com/dfhoughton/two-timer/HEAD/README.md, checked 2026-12-02. The CHANGES file says 3.0.0 (2026-11-21) is "BREAKING `parse` now returns a `TimeRange` struct", with edition 2024 and MSRV 1.85. https://raw.githubusercontent.com/dfhoughton/two-timer/HEAD/CHANGES.md, checked 2026-12-02. It depends on chrono ^0.4.31 and pidgin ^0.6. https://crates.io/api/v1/crates/two_timer/3.0.0/dependencies, checked 2026-12-02.
- The fuzzydate README: parses "five days after this Friday", "tomorrow at noon", "3 weeks ago" and "returns `chrono` datetimes". https://raw.githubusercontent.com/DevinVS/fuzzydate/HEAD/README.md, checked 2026-12-02. The crate-level grammar doc contains "; TODO: in <num> <duration>", although the lexer has an `in` keyword. Source: the 0.4.1 crate download, https://crates.io/api/v1/crates/fuzzydate/0.4.1/download, checked 2026-12-02. Version 0.4.1 is dated 2026-04-05 and depends on chrono ^0.4. https://crates.io/api/v1/crates/fuzzydate, checked 2026-12-02.
- human-date-parser 0.3.1 (2025-03-27) depends on chrono and pest. https://crates.io/api/v1/crates/human-date-parser, checked 2026-12-02. Its README formats include "In 3 days", "Last Friday at 19:45" and "10 hours and 5 minutes ago". Source: the 0.3.1 crate download, https://crates.io/api/v1/crates/human-date-parser/0.3.1/download, checked 2026-12-02. Repo: 2 open issues, not archived. https://github.com/technologicalMayhem/human-date-parser, checked 2026-12-02.
- dateparser 0.3.1 (2026-03-25) depends on chrono ^0.4.31 and regex. https://crates.io/api/v1/crates/dateparser/0.3.1/dependencies, checked 2026-12-02. Its README lists only absolute formats. https://raw.githubusercontent.com/waltzofpearls/dateparser/HEAD/README.md and https://github.com/waltzofpearls/dateparser, checked 2026-12-02.
- date_time_parser 0.2.0 (2022-08-29) depends on chrono and regex. https://crates.io/api/v1/crates/date_time_parser, checked 2026-12-02. README: "parse unstructered text into `NaiveDate` and `NaiveTime`". https://raw.githubusercontent.com/isaacrlee/event-parser/HEAD/README.md, checked 2026-12-02.

**Gaps**
- I did not run any of these parsers, so whether "in 3 days" and "next friday" work in chrono-english, interim, parse_datetime and fuzzydate is inferred from docs and source keywords, not tested. parse_datetime documents no weekday phrases ("next friday"), but GNU `date` accepts them; check its tests before relying on it.
- Last-commit dates were not obtained for interim, parse_datetime, two_timer, fuzzydate or human-date-parser. Publish dates are used as the activity signal.
- I found no separate GitHub issue or discussion with a "1.0 timeline" statement beyond the 1.0.0 changelog text. It is moot now that 1.0 has shipped.

## C10. Currency rate sources and terms

**Takeaway.** For a shipped desktop app, the safest no-key, no-cost default is the **ECB `eurofxref-daily.xml`**. Its terms are free reuse with an ECB source citation, but it covers only ~29 currencies and updates once a day around 16:00 CET on working days. Both fend (EU + UN sources) and Numbat (ECB) already use it. **Frankfurter** (MIT, self-hostable, ~219 currencies from ~112 central banks, no key, no caps) is the best wide-coverage complement. **fawazahmed0 currency-api** (CC0, jsDelivr CDN, includes crypto) is a convenience fallback with undisclosed sources. **exchangerate.host** is now an APILayer key-based product (free = 100 req/month, non-commercial), and **Open Exchange Rates** free (1,000 req/month, USD base) is for "personal, small-scale and open source" use. Neither suits a widely distributed client that would embed a shared key.

| Source | Key? | Free tier | Coverage / cadence | Licence / terms |
|---|---|---|---|---|
| ECB eurofxref | No | Unlimited (static XML) | 29 currencies vs EUR; ~16:00 CET on working days, not TARGET closing days | Free use; must cite ECB; "information purposes only" |
| Frankfurter | No | No monthly/daily caps (abuse rate-limit) | 219 currencies + 39 assets, 112 central banks; history to 1948 | MIT code; self-host via Docker; commercial use free |
| fawazahmed0 currency-api | No | "No Rate limits" | 200+ incl. crypto & metals; daily | CC0-1.0; sources undisclosed |
| exchangerate.host (APILayer) | Yes (`access_key`) | 100 req/mo, daily, **non-commercial** | — | Paid from $14.99/mo |
| Open Exchange Rates | Yes (App ID) | 1,000 req/mo, hourly, USD base only | — | Paid $12 / $47 / $97 per month; commercial apps should pay |

**Cited findings**
- **(a) exchangerate.host:**
  - "Exchangerates.host is a product built and maintained by APILayer". The free plan gives "100 Monthly Request" (sic). Paid plans run "From $14.99/monthly". Terms, privacy and imprint pages are hosted under ideracorp.com. https://exchangerate.host/ (checked 2026-12-02)
  - Plans: Free $0, 100 req, daily updates, "non-commercial only". Basic $14.99/mo ($161.99/yr), 10,000 req, hourly. Professional Plus $59.99/mo, 100,000 req, 10-min. Business $99.99/mo, 500,000 req, 60-second. Enterprise custom. https://exchangerate.host/product (checked 2026-12-02)
  - Docs: base URL `https://api.exchangerate.host/`. Every endpoint example carries `access_key=YOUR_KEY`. `/documentation` 301-redirects to docs.apilayer.com. https://docs.apilayer.com/exchangerate/docs/api-documentation (checked 2026-12-02)
- **(b) Open Exchange Rates:**
  - Free plan: "hourly updates (with base currency USD) and up to 1,000 requests/month".
  - Developer: $12/mo, 10,000 req, hourly, all base currencies.
  - Enterprise: $47/mo, 100,000 req, 30-min, time-series.
  - Unlimited: $97/mo, 5-min, conversion endpoint.
  - VIP: price on request, updates up to every second.
  - Annual billing gives "two months free".

  https://openexchangerates.org/signup (checked 2026-12-02)
- OXR FAQ: "forever free" for "personal, small-scale and open source use". It points "a commercial or ad-supported app" and "business software" to paid plans. No attribution is required (a link back is appreciated). Rates are "collected from various sources with public-facing APIs". BTC comes from the CoinDesk BPI. https://openexchangerates.org/faq (checked 2026-12-02)
- OXR Terms of website use: "You must not profit directly from the sale or provision of information obtained on or through our site… or by re-selling access to our site, without obtaining a licence". They grant a "non-transferable, non-exclusive, revocable, limited right". https://openexchangerates.org/terms (checked 2026-12-02)
- OXR Services Agreement (paid plans): the licence covers use "to such extent as is necessary to enable the Customer to make reasonable use". There is no explicit redistribution or display clause. https://openexchangerates.org/services-agreement (checked 2026-12-02). The /license page says the old licence was replaced on 30 July 2013. https://openexchangerates.org/license (checked 2026-12-02)
- **(c) ECB reference rates:**
  - "usually updated at around 16:00 CET" each working day, after a concertation "around 14:10 CET". There are no updates on TARGET closing days.
  - The page lists 29 currencies. RUB has been suspended since 1 March 2022.
  - The rates are "published for information purposes only" and use for transactions is "strongly discouraged".
  - Feeds: `eurofxref-daily.xml`, `eurofxref-hist.xml`, `eurofxref-hist-90d.xml`, SDMX, CSV zip.

  https://www.ecb.europa.eu/stats/policy_and_exchange_rates/euro_reference_exchange_rates/html/index.en.html (checked 2026-12-02)
- ECB Disclaimer & Copyright: users "may make free use of the information obtained directly from it". "When such information is distributed or reproduced, it must appear accurately and the ECB must be cited as the source." Modified data (e.g. derived calculations) must say so. Commercial resale must tell buyers it is free on the ECB site. There is no liability for decisions based on the reference rates. https://www.ecb.europa.eu/services/disclaimer/html/index.en.html (checked 2026-12-02)
- **(d) Frankfurter:** "112 central banks and other official sources", "219 currencies and 39 other assets", "Rates update throughout the day", history from 1948. "You don't need an API key." "no monthly or daily caps". Commercial use is free "in paid products". Base `https://api.frankfurter.dev`, `/v2/` current, v1 deprecated. https://frankfurter.dev/ (checked 2026-12-02)
- Frankfurter repo: MIT, Ruby, Docker `lineofflight/frankfurter` (`docker run -d --init -p 8080:8080 lineofflight/frankfurter`). Some providers (Banxico, BCCh, BoT, FRED, TCMB, Bank Al-Maghrib) need free optional keys when self-hosting. https://github.com/lineofflight/frankfurter (checked 2026-12-02)
- fawazahmed0 exchange-api: CC0-1.0. Primary URL `https://cdn.jsdelivr.net/npm/@fawazahmed0/currency-api@{date}/{apiVersion}/{endpoint}`, fallback `https://{date}.currency-api.pages.dev/{apiVersion}/{endpoint}`. "Daily Updated", "200+ Currencies, Including Common Cryptocurrencies & Metals", "No Rate limits". The data source is not stated. https://github.com/fawazahmed0/exchange-api (checked 2026-12-02)
- **fend:** `ExchangeRateSource::EuropeanUnion` = `https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml` and `UnitedNations` = `https://treasury.un.org/operationalrates/xsql2XML.php`. https://docs.rs/crate/fend/latest/source/src/exchange_rates.rs (checked 2026-12-02)
- fend default config: `exchange-rate-source = "auto"` ("retrieves data from both sources in parallel"; other options are `UN`, `EU` and `disabled`), `exchange-rate-max-age = 259200` (3 days) and `enable-internet-access = true`. https://raw.githubusercontent.com/printfn/fend/main/cli/src/default_config.toml (checked 2026-12-02). fend and fend-core 1.5.9 were updated 2026-10-21 (crates.io API, checked 2026-12-02).
- **Numbat:** the `numbat-exchange-rates` crate fetches `const ECB_XML_URL = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml"` with no cache in the crate. https://docs.rs/crate/numbat-exchange-rates/latest/source/src/lib.rs (checked 2026-12-02). Version 0.6.0, updated 2025-12-26 (crates.io API https://crates.io/api/v1/crates/numbat-exchange-rates, checked 2026-12-02).

**Gaps**
- exchangerate.host: the base-currency restriction on the free plan is not stated. I did not open the ideracorp.com ToS, so attribution and redistribution terms are unverified.
- OXR: no explicit clause found on embedding an App ID in a distributed client or on attribution in the paid tier. I did not open the Acceptable Use Policy.
- Frankfurter: the update cadence per provider and the exact public rate-limit numbers were not checked. Licence of the *data* (as opposed to the code) is not stated beyond "commercial use free".
- ECB currency count: 29 is as listed on the page. BGN removal after the euro switchover (2026-01-01) is mentioned only in a search snippet.

## C11. Dictionary data and licences

**Takeaway**
- **Open English WordNet** (CC BY 4.0, 2025 edition released 31 Dec 2025, ~108k–121k synsets, JSON/LMF/WNDB downloads) is the cleanest bundleable offline dictionary for a closed or permissively licensed app. It needs only attribution. The underlying Princeton-derived WNDB terms are BSD-like: use/copy/modify/distribute for any purpose, keep the notice, don't use Princeton's name.
- **Wiktionary** via kaikki.org is far richer: 1.4M English words, but a 3.2 GB JSONL for English, with the 24.8 GB raw all-language dump. Its text is CC BY-SA 4.0 / GFDL. Share-alike attaches to the *data* you ship (the derived dictionary file must stay CC BY-SA with attribution), not to your app code. In practice, ship it as a separate, clearly licensed data file or download it on demand.
- **macOS Dictionary Services:** the only public API is `DCSCopyTextDefinition` + `DCSGetTermRangeInString` (plain text, from all active dictionaries, Oxford by default in English). Everything richer is private. That makes it a macOS-only, no-redistribution path.
- **FreeDictionaryAPI** (dictionaryapi.dev) is alive (HTTP 200 today, 450-request rate-limit header) and serves Wiktionary data labelled CC BY-SA 3.0. However, its repo has had no commits since Jan 2023, so treat it as best-effort only.

| Source | Licence | Size / version | Bundle in closed app? |
|---|---|---|---|
| Open English WordNet 2025 / 2025+ | CC BY 4.0 (+ Princeton-style WNDB notice) | 107,519 / 120,564 synsets; 135,969 / 161,875 words | Yes, with attribution |
| Princeton WordNet 3.0/3.1 | Princeton licence (BSD-like). Page blocked, see Gaps | — | Yes, with notice |
| Wiktionary (kaikki/wiktextract) | CC BY-SA 4.0 + GFDL (text); wiktextract code MIT | English JSONL ~3.2 GB (marked DEPRECATED on page); raw 2.9 GB gz / 24.8 GB; extracted 2026-10-30 | Data file must stay CC BY-SA + attribution; app code unaffected (separate work), but legal review is advised |
| macOS Dictionary Services | Apple system API; dictionaries are Apple-licensed content | macOS 10.5+ | Call at runtime only; no redistribution |
| dictionaryapi.dev | Repo GPL-3.0; responses say CC BY-SA 3.0 + Wiktionary source URL | v2 API | Online only; unmaintained repo |

**Cited findings**
- Open English WordNet: "released under CC-BY 4.0". 2025 Edition and 2025 Plus were released 31 December 2025. 2025+: 161,875 words, 120,564 synsets, 419,226 relations. Core 2025: 135,969 words, 107,519 synsets. Formats: WN-LMF XML, WNDB, RDF, JSON. Downloads include e.g. `https://en-word.net/static/english-wordnet-2025-json.zip`. https://github.com/globalwordnet/english-wordnet (checked 2026-12-02)
- OEWN LICENSE.md: the resource is derived from Princeton WordNet and further developed under CC BY 4.0. The underlying data's original terms are in `/WNDB_License.txt`. https://raw.githubusercontent.com/globalwordnet/english-wordnet/main/LICENSE.md (checked 2026-12-02)
- OEWN WNDB_License.txt (Princeton-style terms): "Permission to use, copy, modify and distribute this software and database and its documentation for any purpose… provided that you agree to comply with the following copyright notice and statements, including the disclaimer". "PROVIDED "AS IS"". "The name of Princeton University or Princeton may not be used in advertising or publicity". https://raw.githubusercontent.com/globalwordnet/english-wordnet/main/WNDB_License.txt (checked 2026-12-02)
- Wikimedia Terms of Use §7: text is dual-licensed CC BY-SA 4.0 and unversioned GFDL, and reusers may choose either. Attribution can be a link to the page, a link to a stable copy crediting authors, or an author list. Modified text must be CC BY-SA 4.0 "or later", marked as changed, with a licence notice in each copy. Text imported under CC BY-SA only cannot use the GFDL option. https://foundation.wikimedia.org/wiki/Policy:Terms_of_Use (checked 2026-12-02)
- Wiktionary:Copyrights: CC BY-SA 4.0 + GFDL 1.1+ with no invariant sections. A conspicuous link back can satisfy attribution. Share-alike applies: published material must be under the same or a compatible licence. The page itself is flagged as outdated. https://en.wiktionary.org/wiki/Wiktionary:Copyrights (checked 2026-12-02)
- kaikki.org raw data: `raw-wiktextract-data.jsonl.gz` is 2.9 GB (24.8 GB uncompressed). Extracted 2026-10-30 from the enwiktionary dump of 2026-10-01. The page names no licence and asks for citation of Ylonen (LREC 2022) and links to kaikki.org. https://kaikki.org/dictionary/rawdata.html (checked 2026-12-02)
- kaikki.org English: `kaikki.org-dictionary-English.jsonl` is ~3.2 GB and marked "DEPRECATED… will be removed in the near future". 1,396,111 distinct words; nouns 970,758 and verbs 263,983 senses or entries. https://kaikki.org/dictionary/English/index.html (checked 2026-12-02)
- wiktextract code: "It is licensed under the MIT license" ("Certain files have different open source licenses"). https://github.com/tatuylonen/wiktextract (checked 2026-12-02)
- Apple `DCSCopyTextDefinition(_:_:_:)`: macOS 10.5+ and Mac Catalyst 13.1+. "Returns the definition associated with the provided text range". The dictionary parameter is "reserved for future use, so pass NULL". It returns plain text from "the first matching record found in the active dictionaries… first in the default word definition dictionary which, in the English environment, is the Oxford dictionary". JSON: https://developer.apple.com/tutorials/data/documentation/coreservices/1446842-dcscopytextdefinition.json (human page: https://developer.apple.com/documentation/coreservices/1446842-dcscopytextdefinition) (checked 2026-12-02)
- Apple Dictionary Services topic page: "Look for words and phrases in system dictionaries". Its only documented symbols are `DCSGetTermRangeInString`, `DCSCopyTextDefinition` and `DCSDictionary`. https://developer.apple.com/tutorials/data/documentation/coreservices/dictionary_services.json (checked 2026-12-02)
- Secondary (NSHipster): there is no public way to create a `DCSDictionaryRef`. Other functions are "Not publicly exposed but still available through Core Services", and using them means "don't try submitting this to the App Store". https://nshipster.com/dictionary-services/ (checked 2026-12-02)
- dictionaryapi.dev: endpoint `https://api.dictionaryapi.dev/api/v2/entries/en/<word>`; donation-supported; GitHub meetDeveloper. https://dictionaryapi.dev/ (checked 2026-12-02)
- Live probe of `GET https://api.dictionaryapi.dev/api/v2/entries/en/hello`: HTTP 200 via Cloudflare. Headers `x-ratelimit-limit: 450`, `x-ratelimit-remaining: 449`. The body carries `"license": {"name": "CC BY-SA 3.0"}` and `"sourceUrls": ["https://en.wiktionary.org/wiki/hello"]`, so the data source is Wiktionary. Audio comes from Wikimedia Commons with per-file licences. https://api.dictionaryapi.dev/api/v2/entries/en/hello (checked 2026-12-02)
- freeDictionaryAPI repo: GPL-3.0. The README says ">10 million requests per month" and cites AWS costs. 99 open issues. https://github.com/meetDeveloper/freeDictionaryAPI (checked 2026-12-02). The last commit was **Jan 1, 2023** (the previous ones date from 2022). https://github.com/meetDeveloper/freeDictionaryAPI/commits/master (checked 2026-12-02)
- Rust WordNet crates (crates.io API, checked 2026-12-02):

  | Crate | Version | Updated | Licence | Note |
  |---|---|---|---|---|
  | `wordnet-db` | 0.1.3 | 2026-01-01 | MIT OR Apache-2.0 | "Memory-mapped reader for prebuilt WordNet database files" |
  | `wordnet-types` | 0.1.3 | 2026-01-01 | — | Companion types crate |
  | `wordnet-morphy` | 0.1.3 | 2026-01-01 | — | Companion morphology crate |
  | `wordnet-lemmatizer` | 0.1.0 | 2026-06-26 | — | NLTK morphy port |
  | `verbora-wordnet` | 0.3.0 | 2026-08-21 | MIT | — |
  | `wn` | 0.4.0 | 2021-05-18 | MIT/Apache-2.0 | — |
  | `wordnet-lmf` | 0.1.0 | 2021-04-16 | MIT/Apache-2.0 | LMF XML parser, usable with OEWN XML |
  | `thesaurus-wordnet` | 0.2.0 | 2022-08-13 | MIT | — |
  | `wordnet` | 0.1.2 | 2017-10-22 | BSD-2-Clause | — |

  Sources: https://crates.io/api/v1/crates?q=wordnet, https://crates.io/api/v1/crates/wordnet-db, https://crates.io/api/v1/crates/verbora-wordnet, https://crates.io/api/v1/crates/wn, https://crates.io/api/v1/crates/wordnet-lmf

**Gaps**
- I could not open the Princeton WordNet licence page or the download page: wordnet.princeton.edu returns 403 behind Cloudflare to both WebFetch and curl. Princeton terms were verified only via the OEWN-redistributed `WNDB_License.txt`. Princeton 3.1 vs 3.0 status is not re-verified.
- The `dict://` URL scheme is **not** documented by Apple in anything I opened. Search snippets (secondary: Apple StackExchange, Alfred docs) say `dict://word` opens Dictionary.app, but I did not open those pages.
- Licence restrictions on the bundled macOS dictionaries (Oxford etc.) under the macOS SLA were not verified.
- No current size figure for an English-only *filtered* Wiktionary extract (e.g. definitions-only). The 3.2 GB figure is for the full English JSONL.
- Licences of `wordnet-types`, `wordnet-morphy` and `wordnet-lemmatizer` were not individually pulled. I did not check which WordNet data `wordnet-db` expects, or whether it bundles any.
- The share-alike interpretation (data vs. app code) is my reading of CC BY-SA, not legal advice.

## C12. Emoji data crates and keyword data

**Takeaway.** Use **`emojis` 0.9.1** for the emoji table. It covers Unicode 18.0, has O(1) lookup by char or GitHub shortcode (gemoji 4.1.0), skin-tone variants, groups and CLDR ordering, and is licensed (MIT OR Apache-2.0) AND Unicode-3.0. It has **no keyword search**, so pair it with keyword data:
- **CLDR annotations** (Unicode License v3; `cldr-annotations-full` 49.0.0, English `annotations.json` ≈ 441 KB with 1,975 entries; the derived file ≈ 786 KB adds skin-tone and sequence names);
- or **emojibase-data** 18.0.0 (MIT), whose `en/data.json` (≈ 786 KB, 1,958 emoji) already merges CLDR-style `tags`, labels, groups, versions and skin variants into one file, plus separate shortcode files (github, cldr, emojibase, joypixels).

The older `emoji` crate bundles CLDR annotations for 143 languages plus fuzzy search, but it is stuck at CLDR 38 (2021). Treat it as stale.

| Crate / dataset | Version (date) | Licence | Unicode/emoji | Shortcodes | Skin tones | Keyword search |
|---|---|---|---|---|---|---|
| `emojis` | 0.9.1 (2026-10-17) | (MIT OR Apache-2.0) AND Unicode-3.0 | Unicode 18.0 | GitHub/gemoji 4.1.0 | `skin_tones()`, `SkinTone` | No (exact char/shortcode, `Group`, `iter`) |
| `emoji` | 0.2.1 (2021-05-17) | MIT OR Apache-2.0 | CLDR release 38 | — | variants | Yes: fuzzy `search` module, CLDR annotations in 143 langs (English default, others via feature flags) |
| `gh-emoji` | 1.0.9 (2026-08-26) | MIT | — | GitHub `:name:` to Unicode | — | No |
| `emojic` | 0.5.1 (2025-09-12) | MIT | — | constants | — | No |
| `unic-emoji-char` | 0.9.0 (2019-03-03) | MIT/Apache-2.0 | char properties only | — | — | No |
| `unicode-emoji` | not on crates.io | — | — | — | — | — |
| CLDR `cldr-annotations-full` (npm/JSON) | 49.0.0 (2026-10-22) | Unicode-3.0 | — | — | derived pkg | Per-locale `default` keywords + `tts` name |
| `emojibase-data` (npm) | 18.0.0 (2026-10-16) | MIT | `version` field per emoji | github/cldr/emojibase/joypixels files | `skins` arrays | `tags` (CLDR-derived) in ~30 locales |

**Cited findings**
- crates.io `emojis`: 0.9.1, created 2026-10-17. Licence "(MIT OR Apache-2.0) AND Unicode-3.0". About 6.1M downloads. Description: "Lookup emoji in O(1) time, access metadata and GitHub shortcodes, iterate over all emoji". https://crates.io/api/v1/crates/emojis (checked 2026-12-02)
- docs.rs `emojis`: it "Uses Unicode v18.0 emoji specification" and recommends filtering by `unicode_version()`. `get()` looks up by value and `get_by_shortcode()` by shortcode, using gemoji v4.1.0. `skin_tones()` returns the variants, typed by the `SkinTone` enum. `iter()` yields default-tone emoji, and `Group` enables category iteration. https://docs.rs/emojis/latest/emojis/ (checked 2026-12-02)
- `emojis` README: lookup is by Unicode value or GitHub shortcode, and iteration is "in Unicode CLDR order". There is no keyword search. On redistribution, generated files with Unicode data "must comply with the terms of both the Unicode License and either the MIT or Apache-2.0 license". MSRV is 1.66. https://github.com/rossmacarthur/emojis (checked 2026-12-02)
- docs.rs `emoji`: annotations cover 3,511 emojis and 4,580 variants in 143 languages. "By default, only English annotations are compiled in" (other languages need feature flags such as `fi`). It has a fuzzy `search` module and is based on the CLDR emoji-test file for release 38. crates.io: 0.2.1, 2021-05-17, MIT OR Apache-2.0. https://docs.rs/emoji/latest/emoji/ and https://crates.io/api/v1/crates/emoji (checked 2026-12-02)
- crates.io:
  - `gh-emoji`: 1.0.9, 2026-08-26, MIT, "Convert `:emoji:` to Unicode using GitHub's emoji names". https://crates.io/api/v1/crates/gh-emoji
  - `emojic`: 0.5.1, 2025-09-12, MIT, "Emoji constants". https://crates.io/api/v1/crates/emojic
  - `unic-emoji-char`: 0.9.0, 2019-03-03. https://crates.io/api/v1/crates/unic-emoji-char
  - `unicode-emoji`: the API returns no crate. https://crates.io/api/v1/crates/unicode-emoji

  (all checked 2026-12-02)
- CLDR JSON repo: "The contents of this repository are governed by the Unicode Terms of Use" and released under the LICENSE file. Packages are on npm. https://github.com/unicode-org/cldr-json (checked 2026-12-02)
- The CLDR JSON LICENSE header reads "UNICODE LICENSE V3… Copyright © 2015-2024 Unicode, Inc.". It permits use, copy, modify, distribute and sell "provided that either (a) this copyright and permission notice appear with all copies… or (b) … appear in associated Documentation". https://raw.githubusercontent.com/unicode-org/cldr-json/main/LICENSE (checked 2026-12-02)
- npm `cldr-annotations-full` 49.0.0: licence Unicode-3.0, published 2026-10-22, unpacked 58.0 MB across 170 files (all locales). `cldr-annotations-derived-full` 49.0.0 is 102.5 MB unpacked. https://registry.npmjs.org/cldr-annotations-full/latest and https://registry.npmjs.org/cldr-annotations-derived-full/latest (checked 2026-12-02)
- The English CLDR annotations file is 440,667 bytes with 1,975 entries. Example: 😀 has `default: [cheerful, cheery, face, grin, grinning, happy, laugh, nice, smile, smiling, teeth]` and `tts: [grinning face]`. The derived English file is 785,793 bytes. https://raw.githubusercontent.com/unicode-org/cldr-json/main/cldr-json/cldr-annotations-full/annotations/en/annotations.json and https://raw.githubusercontent.com/unicode-org/cldr-json/main/cldr-json/cldr-annotations-derived-full/annotationsDerived/en/annotations.json (downloaded 2026-12-02)
- npm `emojibase-data` 18.0.0: licence MIT, published 2026-10-16, unpacked 52.4 MB across 324 files, with about 30 locale folders (bn…zh-hant). `emojibase` 18.0.0 is MIT. https://registry.npmjs.org/emojibase-data/latest and https://cdn.jsdelivr.net/npm/emojibase-data@18.0.0/ (checked 2026-12-02)
- emojibase-data English file sizes: `en/data.json` 785,573 B (1,958 emoji, 332 with `skins`); `en/compact.json` 573,628 B; shortcode files `github.json` 45,309 B, `cldr.json` 159,885 B, `emojibase.json` 171,040 B, `joypixels.json` 242,807 B. A sample entry: 👍 has `tags: ['+1','good','hand','like','thumb','up','yes']`, `version: 0.6` and 5 skins. https://cdn.jsdelivr.net/npm/emojibase-data@18.0.0/en/data.json (downloaded 2026-12-02)

**Gaps**
- The `emojis` crate's on-disk and binary size impact was not measured. Its feature flags were not listed.
- The emojibase JoyPixels shortcode set may carry JoyPixels-specific terms despite the package-level MIT licence. I did not verify this; prefer the github/cldr/emojibase shortcode files.
- I did not check emojibase's Unicode/emoji version coverage (whether 18.0.0 equals Emoji 17/18) against Unicode's site.
- The exact CLDR 49 release date comes from the npm publish time (2026-10-22), not the CLDR release notes.

---

# Part 2: AI side

## A1. Gemini API prices: Gemini 4, Gemini 2.5 Flash, search grounding

**Takeaway.** "Gemini 4" exists, but not as Pro/Flash/Flash-Lite: the four Gemini 4 models are named **Carbon, Argon, Neon, Hydrogen** (`gemini-4-carbon`, `gemini-4-argon`, `gemini-4-neon`, `gemini-4-hydrogen`). Only **Gemini 4 Hydrogen** ($1.50 / $7.50 per 1M in/out) has a free tier, and Grounding with Google Search is **not available on the free tier for any Gemini 3+ model**. On the paid tier, grounding for Gemini 3+ is billed **per search query the model executes**: 5,000 free/month (shared across all Gemini 3+ models), then **$14 / 1,000**, with a default cap of 1,500 grounded requests/day/project. **`gemini-2.5-flash` was shut down on 2026-12-01** (requests now auto-route to `gemini-3.5-flash-lite` at its rates); `gemini-2.5-flash-lite` remains (no shutdown date) but is only accessible to projects with prior Gemini 2.5 usage — so for a new launcher, the cheapest grounded option is Gemini 3.5 Flash-Lite ($0.30/$2.50) + $14/1k searches, and the cheapest free-tier grounded option is effectively none on Gemini 3+.

**Cited findings**

Sources: https://ai.google.dev/gemini-api/docs/pricing (markdown variant https://ai.google.dev/gemini-api/docs/pricing.md.txt); https://ai.google.dev/pricing returns HTTP 301 to https://aistudio.google.com/docs/pricing (same pricing doc). All checked 2026-12-02. Standard (non-batch) paid-tier prices, USD per 1M tokens:

| Model (API id) | Free tier | Input | Output (incl. thinking) | Cached input | Notes | Source |
|---|---|---|---|---|---|---|
| Gemini 4 Carbon (`gemini-4-carbon`) | Not available | $4.00 | $20.00 | $0.20 (implicit caching only) | "Our most capable reasoning model". Batch/Flex $2/$10; Priority $7.20/$36 | pricing page, checked 2026-12-02 |
| Gemini 4 Argon (`gemini-4-argon`) | Not available | $4.00 | $20.00 | $0.20 (implicit only) | "Our efficient Gemini 4 frontier reasoning model" | pricing page, checked 2026-12-02 |
| Gemini 4 Neon (`gemini-4-neon`) | Not available | $3.00 | $15.00 | $0.15 (implicit only) | 1M context | pricing page, checked 2026-12-02 |
| Gemini 4 Hydrogen (`gemini-4-hydrogen`) | Free of charge (tokens); grounding "Not available" on free tier; free-tier content "used to improve our products: Yes" | $1.50 | $7.50 | $0.075 (implicit only) | "cutting-edge intelligence to everyone" | pricing page, checked 2026-12-02 |
| Gemini 3.8 Flash (`gemini-3.8-flash`) | Free (tokens) | $0.75 through 2026-12-31; **$1.50 from 2027-01-01** | $3.75 → **$7.50 from 2027-01-01** | $0.075 → $0.15 | Same schedule for Gemini 3.6 Flash | pricing page, checked 2026-12-02 |
| Gemini 3.5 Flash-Lite (`gemini-3.5-flash-lite`) | Free (tokens) | $0.30 | $2.50 | $0.03 (+$1.00/1M tok/hr storage) | Replacement target for 2.5 Flash | pricing page, checked 2026-12-02 |
| Gemini 2.5 Flash-Lite (`gemini-2.5-flash-lite`) | Free (tokens); grounding free up to 500 RPD | $0.10 (text/image/video), $0.30 audio | $0.40 | $0.01 | Grounding (paid): 1,500 RPD free (shared with Flash), then **$35 / 1,000 grounded prompts** | pricing page, checked 2026-12-02 |
| Gemini 2.5 Flash (`gemini-2.5-flash`) | — | — | — | — | **Not listed on the pricing page any more** (shut down, see below) | pricing page, checked 2026-12-02 |

Other generations listed on the same page (names only): Gemini 3.1 Pro Preview, Gemini 3.1 Flash-Lite, Gemini 3 Flash Preview, Gemini 3.6 Flash, plus Live/TTS/Image/Embedding variants (pricing page, checked 2026-12-02).

Grounding with Google Search (pricing page "Pricing for tools", checked 2026-12-02):
- Gemini 3 and newer: "5,000 free search requests per month (shared across all Gemini 3 and newer models), then $14 per 1,000 requests. (Subject to a default daily cap of 1,500 requests per day (RPD) per project on the Gemini Developer API.)" Free tier: "Not available" in every Gemini 3+/4 model table.
- Gemini 2.5: free tier "500 RPD free (limit shared for Flash and Flash-Lite). Not available for Pro."; paid "1,500 RPD free (limit shared for Flash and Flash-Lite). Then $35 / 1,000 grounded prompts".
- Model tables footnote: "A customer-submitted request to Gemini may result in one or more queries to Google Search. You will be charged for each individual search query performed."
- Notes: Vertex AI "provides a default quota of 1,000,000 search queries per day" vs the 1,500 RPD Developer API cap.
- https://ai.google.dev/gemini-api/docs/google-search (markdown variant `.md.txt`), "Pricing", checked 2026-12-02: "your project is billed for **each** search query that the model decides to execute ... includes 5,000 free search requests per month shared across all Gemini 3 and newer models, and then costs **$14 per 1,000 search requests**." and "if the model decides to execute multiple search queries to answer a single prompt ... this counts as two billable uses". Default limit "1,500 requests per day (RPD) per project on Gemini 3 and newer models in the Paid Tier"; increase requestable in AI Studio.
- Every Gemini 4 table: "Every token the model processes is counted and billed, including thinking tokens and internal tool system instructions and function declarations when using grounding."

Deprecation status — https://ai.google.dev/gemini-api/docs/deprecations (markdown variant `.md.txt`), checked 2026-12-02:
- Gemini 4 release dates: `gemini-4-argon` Oct 13 2026, `gemini-4-carbon` Nov 10 2026, `gemini-4-hydrogen` Nov 12 2026, `gemini-4-neon` Nov 18 2026; all "No shutdown date announced".
- Quote: "`gemini-2.5-flash` is deprecated and is no longer available to select in Google AI Studio. API requests to `gemini-2.5-flash` automatically route to the replacement model, `gemini-3.5-flash-lite`, at Gemini 3.5 Flash-Lite rates. ... Access to `gemini-2.5-flash-lite` requires prior Gemini 2.5 model usage. `gemini-2.5-flash-lite` is not deprecated and remains available through the API until further notice."
- Table row: `gemini-2.5-flash` — released June 17, 2025 — **shutdown December 1, 2026** — replacement `gemini-3.5-flash-lite` ("Effective December 1, 2026, the endpoint automatically routes API requests to `gemini-3.5-flash-lite`.")
- `gemini-2.5-flash-lite` — released July 22, 2025 — "No shutdown date announced".

**Gaps**
- I did not separately render https://aistudio.google.com/docs/pricing (the redirect target of ai.google.dev/pricing) in a browser; assumed identical to the ai.google.dev pricing doc it redirects from.
- Long-context (>200k) price tiers, if any, were not extracted for Gemini 4 models (none shown in the Standard tab text I read).
- Free-tier rate limits (RPM/RPD) for Gemini 4 Hydrogen not checked (rate-limits page not opened).

## A2. Perplexity Sonar: pricing and retirement

**Takeaway.** **Sonar Chat Completions is retired**: Perplexity's docs state "Sonar Chat Completions support ended on September 27, 2026"; sync/streaming Sonar requests still work only because they are being "reformulated as Agent API requests", and async Sonar requests are no longer supported. The old Sonar/Sonar Pro rate cards (per-request fees by search context size, citation tokens) are **no longer published** anywhere in the current docs — do not build against `/chat/completions` + `sonar`/`sonar-pro`. The replacement is the **Agent API** (`POST /responses`, `effort="fast"` is Perplexity's recommended substitute for both Sonar and Sonar Pro; ~$0.0014/request on their BrowseComp benchmark), where `perplexity/sonar` survives as a model at $0.25 in / $2.50 out per 1M plus `web_search` at $2.50/1k (standard) or $1.00/1k (Fast Search). The raw **Search API is $5 per 1k requests (standard) / $1 per 1k (Fast Search)**, no token charges.

**Cited findings**
- Retirement — https://docs.perplexity.ai/docs/agent-api/migrate-from-sonar/overview (rendered with headless Chromium), checked 2026-12-02: "Sonar Chat Completions support ended on September 27, 2026. Synchronous and streaming requests keep working: they are being reformulated as Agent API requests, rolling out gradually by model. Asynchronous Sonar requests are not reformulated and are no longer supported; move them to background mode." Also: "We recommend: Migrating existing Sonar Chat Completions usage to the Agent API. Using the Agent API for all new projects."
- Changelog — https://docs.perplexity.ai/docs/resources/changelog (rendered), checked 2026-12-02: entry "July 2026 · Agent API · Deprecation — Sonar Chat Completions migration: More models, tools, and research-backed presets: Sonar Chat Completions is now Agent API." Earlier: December 2025 "As of December 15, 2025, the sonar-reasoning model has been deprecated and removed from the API." March 2025: "After April 18, 2025, Sonar Pro and Sonar Reasoning Pro will not return Citation tokens". The changelog entry itself gives no end date; the Sept 27 2026 date comes from the migration overview page above.
- https://docs.perplexity.ai/docs/agent-api/migrate-from-sonar/benchmarks (rendered), checked 2026-12-02: "Sonar is retired and has migrated to the Agent API." Recommended mapping: Sonar → `fast`; Sonar Pro → `fast`; Sonar Reasoning Pro → `low`; Sonar Deep Research → `high`. Measured cost per request on BrowseComp: Sonar $0.00700, Sonar Pro $0.01560, Sonar Reasoning Pro $0.01630, Sonar Deep Research $0.6110; Agent API fast $0.0014, low $0.0060, medium $0.0160, high $0.1360, xhigh $0.7800 (these are benchmark averages, not list prices).
- `perplexity/sonar` on the Agent API — https://docs.perplexity.ai/docs/agent-api/models (rendered + `.md` via WebFetch), checked 2026-12-02: input $0.25 / output $2.50 / cache read $0.0625 per 1M tokens, default tier only; described as "Perplexity's grounded search model". No `sonar-pro` row exists in the current model list.
- Agent API tool prices — https://docs.perplexity.ai/docs/getting-started/pricing (rendered), checked 2026-12-02: `web_search` (standard) "$0.0025 per invocation ... $2.50 per 1,000 invocations"; `web_search` (Fast Search) "$0.001 per invocation ... $1.00 per 1,000"; `fetch_url` $0.0005/invocation (+ model tokens if a model extracts); `people_search`/`finance_search` $5/1k; sandbox $0.03 per started 20-minute block. Changelog (Sept/Oct 2026) says the `fast`, `low`, `medium`, `high`, `xhigh` presets now use Fast Search, i.e. $1.00/1k web_search invocations.
- Search API — same pricing page, checked 2026-12-02: "Search API $5.00 [per 1K requests] — Ranked web results as JSON, with page text extracted into each result's snippet. No model, no generated answer, no token billing." "Search API with Fast Search $1.00 ... Set search_type: \"fast\"". "A successful request containing an array of up to five queries is one billing unit. Invalid requests, rate-limited requests, and upstream failures are not billed."
- Note: Agent API also resells Gemini 4 at Google list prices (e.g. `google/gemini-4-hydrogen` $1.50/$7.50) — same models page, checked 2026-12-02.

**Gaps**
- The historic Sonar / Sonar Pro token prices, per-1k-request fees by `search_context_size` (low/medium/high) and citation-token pricing are **not on any current docs page** (pricing page, models page, llms.txt index all checked); I could not verify them from a primary source today and did not fill them in. If needed, only an archived copy (e.g. Wayback) would show them — not attempted.
- Whether `sonar`/`sonar-pro` model IDs on `/chat/completions` will stop being reformulated (hard shutdown date) is not stated; only "support ended" + gradual reformulation.
- Exact model/tool configuration of the `fast` effort level (which model it currently uses) was not extracted.

## A3. Search and reader API prices: SerpAPI, Jina Reader, Linkup, You.com, Kagi

**Takeaway.** For a per-query BYO-key launcher, the cheapest "search + page text in one call" options are **You.com Web Search ($5/1k, highlights included; $100 total free credit after verification)**, **Linkup fast/standard ($5/1k results, $6/1k with LLM answer; $20 free credit refilled monthly for professional-email accounts)**, and **Perplexity Search ($5/1k, or $1/1k Fast)**. **Kagi Search API is now public pay-per-use at $12/1k** (v1; no invite wording on current pages), FastGPT is $15/1k, Summarizer $0.030/1k tokens (consumer engines) or $1/summary (Muriel). **Jina's 10M free tokens are "Non-commercial use only (CC-BY-NC)"**, and `s.jina.ai` is blocked without a key and costs ≥10,000 tokens per request (~$0.0005 at the $0.050/1M paid rate). SerpAPI is the priciest per query ($25/mo for 1,000 = $0.025/search; free 250/mo).

**Cited findings**

SerpAPI — https://serpapi.com/pricing (rendered), checked 2026-12-02:

| Plan | Searches/month | Throughput/hour | Price/month |
|---|---|---|---|
| Free | 250 | 50 | $0 |
| Starter | 1,000 | 200 | $25 |
| Developer | 5,000 | 1,000 | $75 |
| Production | 15,000 | 3,000 | $150 |
| Big Data | 30,000 | 6,000 | $275 |
| Searcher | 100,000 | 20,000 | $725 |
| Volume | 250,000 | 50,000 | $1,475 |
| Infrastructure | 500,000 | 100,000 | $2,750 |
| Cloud 1M … Cloud 54M | 1M … 54M | 110k … 640k | $3,750 … $106,050 |

"Month-to-month. Cancel anytime." ZeroTrace Mode: "we don't store your search parameters, files, or data" (plan availability shown as checkmarks I could not read from text).

Jina Reader — https://jina.ai/reader/ (rendered), checked 2026-12-02:
- Rate limits (w/o key / free key / paid key / premium key): `r.jina.ai` 20 RPM / 500 RPM / 500 RPM / 5,000 RPM, token usage = "Count the number of tokens in the output response."; `s.jina.ai` **block** / 100 RPM / 100 RPM / 1,000 RPM, "Every request costs a fixed number of tokens, starting from 10,000 tokens".
- "Every new API key comes with 10M free tokens!"; package table: "Toy Experiment — 10 Million tokens — Non-commercial use only (CC-BY-NC). Free"; "Prototype Development — 1 Billion tokens — $50 — 0.050 / 1M tokens"; "Production Deployment — 11 Billion tokens — Premium key with much higher rate limits — $500 — 0.045 / 1M tokens". "We introduced a new pricing model on May 6th, 2025."
- `X-Respond-With` jina-ocr-v1 "Costs 40× more tokens!"

Linkup — https://www.linkup.so/pricing (rendered, tabs clicked) and https://docs.linkup.so/pages/documentation/development/pricing (WebFetch), checked 2026-12-02:

| Endpoint / depth | searchResults | sourcedAnswer / structured |
|---|---|---|
| Search `flash` / `fast` / `standard` | $0.005 | $0.006 |
| Search `deep` | $0.05 | $0.055 |
| Fetch `standard` (no JS / JS) | $0.001 / $0.005 (+$0.001 with schema) | |
| Fetch `pro` (no JS / JS) | $0.005 / $0.01 (+$0.001 with schema) | |
| Research (async) | $0.25 – $2.50 per request (pricing page) | |

- Free: pricing page "Run 4,000 queries for free."; docs: "Professional-email accounts start with $20. Eligible accounts are topped back up to $20 each month." (WebFetch summary of docs; $20 / $0.005 = 4,000, consistent). "ZDR available with the Enterprise plan." Startup programme: "Apply for $20,000 in free credits for startups".

You.com — https://you.com/docs/administration/billing.md and https://you.com/docs/choose-the-right-api.md (vendor markdown), https://you.com/llms.txt, checked 2026-12-02:
- Web Search API (`POST https://ydc-index.io/v1/search`): "$5.00 per 1,000 calls (up to 100 results per call)"; `highlights` extraction "at no extra charge"; full-page extraction "$1.00 per 1,000 pages fetched live" (cache hits free).
- Answer API: $5.00 per 1,000 calls (p50 2.67s).
- Research API per 1k: `lite` $12, `standard` $50, `deep` $100, `exhaustive` $450, `frontier` $1,200. Finance Research: `deep` $110, `exhaustive` $500.
- Extract API: $0.90 per 1,000 URLs (+$0.50/1k PDF pages for `standard` parse). "Contents API (Deprecated) — The Contents API still works, but it will not receive new features." $1.00 per 1,000 pages.
- Free credit: "New accounts get $10 in free API credit at signup, plus $90 more when you verify your account. No credit card required." Also a keyless free MCP endpoint `https://api.you.com/mcp/free` (https://you.com/api, rendered).

Kagi — checked 2026-12-02:
- https://kagi.com/api/pricing (rendered): "Search — Real-time search results from Kagi — $12 /1k requests — Pay only for what you use"; "Extract — $4 /1k pages"; "We will invoice every 30 days or as soon as your usage reaches $100."
- https://help.kagi.com/kagi/api/overview.html (rendered): "v0 API users can switch to v1 and continue using any remaining v0 API credit. v1 runs on a pay-per-use model"; "The summarizer endpoint is not yet available in v1. It will be available in the next few weeks."; "On Family and Team plans, only the account owner can access the API portal." No invite-only / closed-beta wording on any current Kagi API page I opened (overview, search, legacy, pricing, api/docs).
- https://help.kagi.com/kagi/api/search-legacy.html (rendered): legacy v0 "The Kagi Search API is priced at $25 for 1000 queries (2.5 cents per search)." — superseded by v1 $12/1k.
- https://help.kagi.com/kagi/api/summarizer.html (rendered): "Price for our consumer-grade models (Cecil and Agnes) is $0.030 USD per 1,000 tokens processed ... Kagi Ultimate plan, discounted pricing at $0.025 per 1,000 tokens"; "Any request over 10,000 tokens is billed as 10,000 tokens"; "Muriel usage is a flat rate of $1 USD per summary". Requires a Kagi account + pre-paid API credits.
- https://help.kagi.com/kagi/api/fastgpt.html (rendered): "1.5¢ per query ($15 USD per 1000 queries) when web_search is enabled." (web_search=false variant "Out of service"). "Cached responses, as with all other Kagi APIs, are free."

**Gaps**
- SerpAPI: which plans include ZeroTrace Mode (checkmark icons not captured in text).
- Jina: exact per-request token cost of `s.jina.ai` beyond "starting from 10,000 tokens"; whether paid tokens expire ("Tokens valid for:" value not captured).
- Linkup: free-credit statement taken from WebFetch's summary of the docs page (not a raw-text quote); the pricing page itself says "4,000 queries for free".
- Kagi: whether a paid Kagi *search subscription* is required to obtain an API key (pages only say "requires a Kagi account"); Summarizer/FastGPT pricing on the v1 pricing page not shown (only Search and Extract listed there).
- You.com rate limits for free-credit accounts not checked.

## A4. Brave Search API: LLM Context endpoint and the $5 vs $20 credit

**Takeaway.** The endpoint is **"LLM Context"** at `GET|POST https://api.search.brave.com/res/v1/llm/context` (header `X-Subscription-Token`); it runs one web search and returns ranked, pre-extracted page chunks (text, tables, code, JSON) plus source metadata, with a configurable token budget (1,024–32,768, default 8,192). It is billed inside the **Search plan at $5 per 1,000 requests** (same price as Web/News/Images). **Discrepancy resolved: both figures are Brave's own** — every plan gets **$5/month** free credit, and there are four plans (Search, Answers, Spellcheck, Autocomplete/Autosuggest), so "$20" is the sum across all plans ("Up to $20"). For a launcher only the Search plan's $5 (≈1,000 LLM Context calls/month) matters, and Brave's announcement conditions the free credit on **attributing the Brave Search API on your project's website / about pages**. The old "2,000 queries/month free" tier (2023 launch post) is no longer offered on any current pricing page; the Feb 12, 2026 re-plan replaced it.

**Cited findings**
- https://brave.com/search/api/ (rendered), checked 2026-12-02: hero "Up to $20 in free calls every month · Prepaid credits, no subscription"; Search plan "$5 per 1,000 requests ... Includes $5 in free credits every month ... Credits are automatically applied to your account ... CAPACITY 50 queries per second"; Answers plan "$4 per 1,000 requests + $5 per million input/output tokens ... Includes $5 in free credits every month ... CAPACITY 2 queries per second". Also: "Google's Custom Search JSON API shuts down Jan 1, 2027." and "Architectural ZDR ... Your queries never leave Brave." (marketing claim).
- https://api-dashboard.search.brave.com/documentation/pricing and https://api-dashboard.search.brave.com/app/plans (rendered; identical content), checked 2026-12-02: Search "$5.00 per 1,000 requests ... Includes free $5 in credits every month ... Capacity: 50 requests per second — Features: Web search ...; LLM context: Results optimized for models & agents; News, videos, images, and more". Answers "$4.00 per 1,000 queries + $5.00 per 1,000,000 input tokens + $5.00 per 1,000,000 output tokens ... Includes free $5 in credits every month ... 2 requests per second". Autosuggest "$5.00 per 10,000 requests ... free $5 in credits every month ... 100 requests per second"; Spellcheck same. Enterprise: "Need custom terms, capacity, or ZDR? ... Full-funnel Zero Data Retention".
- Brave blog, "Brave launches most powerful search API for AI to date", https://brave.com/blog/most-powerful-search-api-for-ai/ (rendered), "PUBLISHED FEB 12, 2026", checked 2026-12-02: "We are arranging all existing API capabilities under the following public plans: Search, Answers, Spellcheck, and Autocomplete. Every plan gets $5 of free credit that renews every month (that would be $20 across all plans) ... To take advantage of this free credit, all you need to do is attribute the Brave Search API in your project's website / about pages." and "Search contains all the different types of Search: Web, LLM Context (newly released today), Images, News, Videos, and more, all priced at $5 per 1k requests."
- LLM Context docs — https://api-dashboard.search.brave.com/documentation/services/llm-context (rendered), checked 2026-12-02: "LLM Context runs a single Web search, then ranks and returns the most relevant chunks of page content in a compact format for your model to reason over." "LLM Context answers a query; it does not fetch a URL you name." Endpoint "GET https://api.search.brave.com/res/v1/llm/context / POST ...". Params: `maximum_number_of_urls` default 20 (1–50); `maximum_number_of_tokens` default 8192 (1024–32768); `maximum_number_of_tokens_per_url` default 4096; `context_threshold_mode` strict/balanced/lenient(default)/disabled; `goggles` (up to 3); `enable_source_metadata`. "The response contains extracted web content organized into grounding data (by content type) and sources metadata" (`grounding.generic` array, optional `poi`/map for local).
- Old free tier — Brave blog https://brave.com/blog/search-api-launch/ (rendered), "PUBLISHED MAY 30, 2023 (Last updated Aug 22, 2025)", checked 2026-12-02: "All users can get started for free for up to 1 query per second, and 2,000 queries per month." This is the source of the 2,000/month figure; no current Brave pricing page offers it.
- Secondary (not Brave): implicator.ai, published 2026-06-08, https://www.implicator.ai/brave-drops-free-search-api-tier-puts-all-developers-on-metered-billing.md (WebFetch), checked 2026-12-02 — says Brave "replaced the zero-cost plan available since May 2023" in February 2026 and that the credit is lost without attribution.

**Gaps**
- Brave's own text never says in so many words "the 2,000-query free plan ended on <date>"; the end of the free plan is inferred from the Feb 12, 2026 re-plan + current pricing pages (and stated by a secondary source). Whether legacy free-plan keys were grandfathered is unverified.
- The attribution condition appears in the Feb 2026 blog; I did not find it restated on the current pricing page or in the Terms of Service (ToS page not opened).
- Brave data-retention terms for non-Enterprise plans (what "Architectural ZDR" means contractually) not verified from the ToS.

## A5. Latency of web-grounded answers

**Takeaway.** No one publishes a rigorous **search + answer time-to-first-token** for a one-shot, launcher-style query: Artificial Analysis has stopped measuring Perplexity Sonar (all Sonar models marked deprecated, no numbers), Groq Compound was decommissioned 2026-09-21, and Google/OpenAI/Anthropic publish no grounded-answer latency. What *does* exist is (a) independent per-call search-API latency from Artificial Analysis (mean 0.17–3.3 s; fast tiers 0.17–0.5 s), (b) vendor p50 claims of 160–500 ms for "fast" search tiers, and (c) AA time-to-first-answer-token for small models (~1.7 s for the fastest non-reasoning/fast-provider entries, measured from us-central1 under load and averaged with long-context/agentic workloads, so an upper bound). A launcher should therefore budget **~1.5–2.5 s to first answer token** for a web-grounded row (fast search tier + small non-reasoning model, streamed), show the plain-LLM/local results immediately, and treat "search API mean latency" from AA — not vendor p50s — as the planning number. Measure it yourself before committing.

**Cited findings**

**A. Independent: Artificial Analysis Search API benchmark** — https://artificialanalysis.ai/agents/search-api ("Latest data: Nov 27, 2026"; checked 2026-12-02). Method: same agent harness and answer model for every provider (GPT-5.6 Luna, medium), up to 10 results per call, up to 25 tool turns; "Time per Task" = model time + measured time inside `web_search` calls; values are **averages**, not p50/p95; for OpenAI Web Search "search time is an upper limit. It includes OpenAI processing time." Per-query search latency below was extracted from the page's embedded chart data (`searchQueryLatencyS`) — mean seconds per search call:

| Provider (config) | Mean s / search call | Searches per task | Measured |
|---|---|---|---|
| Octen (fast, dynamic) | 0.169 | 9.3 | 2026-11-19 |
| Keenable (realtime) | 0.327 | 8.0 | 2026-11-09 |
| Linkup (flash, alpha) | 0.387 | 16.6 | 2026-09-16 |
| Keenable (pro) | 0.394 | 8.0 | 2026-11-09 |
| Brave (LLM context) | 0.444 | 12.4 | 2026-08-27 |
| Parallel (turbo) | 0.509 | 13.6 | 2026-08-17 |
| DeepSeek Search (summary) | 0.520 | 11.3 | 2026-10-19 |
| Octen (premier, dynamic) | 0.584 | 8.0 | 2026-11-27 |
| OpenAI Web Search (medium) — upper bound | 0.718 | 9.5 | 2026-08-22 |
| Parallel (fast, objective) | 0.828 | 4.6 | 2026-11-19 |
| Exa (lite, dynamic highlights) | 0.848 | 7.8 | 2026-10-19 |
| Nimble (standard) | 0.968 | 9.2 | 2026-09-22 |
| Parallel (basic) | 1.032 | 9.0 | 2026-08-17 |
| Perplexity Search (low / medium / high) | 1.054 / 1.069 / 1.106 | 15.4 / 12.5 / 11.4 | 2026-08-27 |
| Linkup (fast) | 1.060 | 12.3 | 2026-09-17 |
| Brave (web) | 1.150 | 14.3 | 2026-08-17 |
| Nimble (lite) | 1.227 | 18.8 | 2026-09-18 |
| Tavily (basic) | 1.403 | 15.8 | 2026-08-17 |
| You.com (snippets) | 1.469 | 13.8 | 2026-08-17 |
| Linkup (standard) | 1.633 | 12.2 | 2026-09-17 |
| TinyFish (web) | 1.833 | 19.0 | 2026-08-31 |
| Parallel (advanced, objective) | 2.674 | 4.6 | 2026-11-19 |
| Firecrawl Search | 2.907 | 15.4 | 2026-08-17 |
| Exa (auto, dynamic highlights) | 3.270 | 7.6 | 2026-10-19 |

Average time per *agentic research task* (multi-search, not a launcher one-shot): model-only 25.0 s; Octen fast 14.1 s; Parallel fast 15.0 s; Exa lite 18.7 s; Brave LLM context 21.7 s; Perplexity high 28.3 s; OpenAI Web Search medium 32.4 s; Linkup standard 36.7 s (same URL). Client location of AA's measurements not stated on the page.

**B. Vendor-stated search-API latency (self-reported; all checked 2026-12-02)**

| Vendor / tier | Claim | Who/what/when | URL |
|---|---|---|---|
| Perplexity Search API "Fast" preset (Photon) | p50 160 ms, p95 230 ms per single search call; Photon internal p99 ~65 ms (excludes higher stack) | Perplexity, self-reported, 2026-09-24; location not stated; Fast scores 0.24 lower relevance (DCG 2.45→2.21), answer availability 59.6%→56.7% | https://perplexity.ai/hub/blog/photon |
| Perplexity Search API (default), Brave, Exa, Tavily-SERP | p50/p95: Perplexity 358/763 ms; Brave 513/808 ms; Exa 1375/2188 ms; SERP (Tavily) 1342/1790 ms | Perplexity benchmark, requests from AWS us-east-1, 2025-09-25; sample size not stated | https://www.perplexity.ai/hub/blog/architecting-and-evaluating-an-ai-first-search-api |
| Brave LLM Context API | "total latency under 500ms at p90" (was "under 600ms at p90", "<130ms overhead" in Feb 2026 text) | Brave, updated 2026-09-17; method not stated | https://brave.com/blog/most-powerful-search-api-for-ai/ |
| Exa Instant / Fast / Deep | Instant "sub-150ms" (2026-02-05); Fast "p50 latency below 425ms" (2025-07-29); deep 4–12 s; deep-reasoning 12–50 s. 2026-10-19: Instant/Fast now **legacy**, replaced by "Lite" (cache-only, no live fetch, no latency number given) | Exa changelog | https://exa.ai/docs/changelog/instant-search-launch |
| Linkup Flash (alpha) | "190 milliseconds at the median", "295 milliseconds at the 90th percentile", client-side, best of 4 GCP regions | Linkup, 2026-09-09 | https://www.linkup.so/blog/introducing-linkup-flash |
| Parallel Search Turbo | "median latency of 200ms (p50)", $1/1k; categories: fast search APIs 200–350 ms, SERP APIs ~1 s; method not described | Parallel, undated / Oct 2026 update | https://parallel.ai/blog/parallel-search-turbo |
| Tavily fast / ultra-fast | "sub-second results" — no ms figures published | Tavily blog 2026-01-05 | https://www.tavily.com/blog/how-we-built-the-fastest-web-search-in-the-world |

**C. Third-party (competitor-published) board** — Parallel's article (self-declared "We're biased") citing "Openbenchmarks": factual-lookup board (300 questions, one search each, re-measured 2026-10-21) mean latency: Exa Instant 398 ms, Exa Fast 652 ms, Brave LLM context 601 ms, Brave web 630 ms, Tavily basic 1.88 s, Tavily advanced 4.29 s; coding-agent board (2026-09-26): Parallel Turbo 333 ms, Parallel Fast 953 ms. Client location not stated. — https://parallel.ai/ai/articles/best-fast-search-apis (checked 2026-12-02; **secondary/vendor-biased**)

**D. Small/fast model latency (Artificial Analysis; checked 2026-12-02)** — Method: runs every 6 h from Google Cloud Run us-central1, under concurrent load, averaging 5 days; workloads ~1k/10k/100k-token single requests plus multi-turn agentic; TTFT/TTFAT include network latency; TTFAT includes reasoning time. — https://artificialanalysis.ai/methodology/performance-benchmarking
- GPT-5.5 Instant (June 2026), OpenAI: time to first answer token **1.70 s** (output speed: no data). — https://artificialanalysis.ai/models/gpt-5-5-instant-06-26/providers
- gpt-oss-120b (high): Cerebras **1.70 s** TTFAT, SambaNova 4.84 s, Groq 5.01 s, Google Vertex 5.92 s … DeepInfra 68.45 s (includes reasoning). — https://artificialanalysis.ai/models/gpt-oss-120b/providers
- Gemini 3.5 Flash-Lite (Google AI Studio): TTFAT 4.65 s (reasoning on by AA's config). — https://artificialanalysis.ai/models/gemini-3-5-flash-lite/providers
- Claude Haiku 5.5 (Max effort): TTFAT 190.85 s — AA benchmarks the highest-effort setting, irrelevant for a launcher row. — https://artificialanalysis.ai/models/claude-haiku-5-5/providers
- Perplexity Sonar / Sonar Pro / Sonar Reasoning Pro: marked **deprecated** on AA; Sonar page shows TTFT/speed "N/A" ("benchmarks it every 18 hours instead of every 6"). — https://artificialanalysis.ai/models/sonar and embedded data on https://artificialanalysis.ai/models/sonar/providers

**E. Grounded-answer systems with no published TTFT**
- Groq Compound / Compound Mini: "Both systems will be decommissioned on September 21, 2026." No latency figures on the page. — https://console.groq.com/docs/compound (checked 2026-12-02)
- Gemini + Grounding with Google Search: Google only says grounding adds "additional cost and latency"; no figures (search snippet of https://developers.googleblog.com/en/gemini-api-and-ai-studio-now-offer-grounding-with-google-search/ — not opened).
- OpenAI web search tool: only AA's agentic per-task average (32.4 s; per-call 0.718 s as an upper bound incl. OpenAI processing) — table A above.
- Anthropic web search tool: no published latency found.
- Cerebras: no own search-latency claim; its docs quote Exa fast at 450 ms (search snippet of https://inference-docs.cerebras.ai/integrations/exa — not opened).

**F. Latency budget for a launcher answer row (built only from the numbers above)**

| Step | Optimistic (vendor p50) | Planning (independent mean) |
|---|---|---|
| Search API, fast tier, 1 call | 0.16–0.20 s (Perplexity Fast, Linkup Flash, Parallel Turbo; vendor p50) | 0.33–0.51 s (AA mean: Keenable realtime 0.327, Linkup flash 0.387, Brave LLM ctx 0.444, Parallel turbo 0.509) |
| Small model, time to first answer token (prompt incl. ~several k tokens of snippets) | — (no short-prompt-only figure published) | ~1.70 s (AA: GPT-5.5 Instant; gpt-oss-120b on Cerebras) — an upper bound, as AA averages in 10k/100k and agentic workloads |
| **Time to first answer token** | **≈ 0.2 s + <1.7 s → realistically ~1.2–1.9 s** | **≈ 0.4–0.5 s + 1.7 s → ~2.1–2.2 s** |
| Total time | TTFAT + answer_tokens ÷ output speed (no current AA tokens/s figure captured for these models; e.g. a 150-token answer adds 150/speed) | same |

Add client↔region network RTT (AA measures from us-central1; Perplexity from us-east-1). A second search call (query rewrite or follow-up) adds another 0.2–1 s. Non-fast tiers (Tavily basic 1.4 s, Perplexity default ~1.05 s mean on AA, Exa auto 3.3 s) push TTFAT to ~3–5 s, which is too slow for an inline row.

**Gaps**
- No rigorous measurement of full search+answer TTFT exists for: Perplexity Sonar/Sonar Pro (AA deprecated, no data), Gemini with Google Search grounding, OpenAI web search tool with small models, Anthropic web search tool, Groq Compound (decommissioned), Cerebras. Stated explicitly.
- AA search table values are means (not p50/p95) and client location is not stated on the page; extracted from embedded chart JSON (`searchQueryLatencyS`) rather than visible text.
- AA small-model TTFAT is averaged across 1k/10k/100k and agentic workloads; a short-prompt-only TTFT for current small models (e.g. Gemini Flash-Lite non-reasoning, GPT nano/mini, Haiku at low effort) was not obtained (AA pages became blocked by a Vercel checkpoint to curl; WebFetch summaries gave TTFAT only, no tokens/s).
- Perplexity "Search API median 358 ms" and Fast-preset numbers are self-reported; Openbenchmarks' operator/independence not verified.

## A6. Local inference runtimes: burn, ONNX Runtime GenAI, mlx-rs, wgpu, llama.cpp bindings

**Takeaway.** For a shipping cross-platform launcher, llama.cpp through `llama-cpp-2` is still the most practical local path. It is dual MIT/Apache-2.0, released monthly or faster, and has cargo features for `vulkan`, `metal`, `cuda`, `rocm`, `opencl` and `webgpu`. llama.cpp also publishes prebuilt Vulkan builds for Windows and Linux on x64 and arm64, which makes Vulkan the realistic cross-vendor GPU route. `burn` is moving quickly: in 2026 it added KV-cache attention, sliding-window attention, LoRA/QLoRA and native Metal. However, tracel-ai has no maintained official LLM runtime, because `burn-lm` was archived in Sep 2026, so burn is not yet a drop-in LLM engine. ONNX Runtime GenAI (MIT, 0.20.0) is the strongest route to Windows NPUs and DirectML, but there is no first-party Rust binding: you would wrap its C API yourself. `mlx-rs` is active, but it is Apple-only by nature. `wonnx` is archived, and `candle` has no wgpu/WebGPU backend.

**Cited findings**

| Runtime / crate | Latest version (date) | Licence | Notes | Source (checked 2026-12-02) |
|---|---|---|---|---|
| `burn` (tracel-ai) | 0.22.1 stable (2026-10-20); 0.23.0-pre.3 (2026-11-30). 2.56M downloads | MIT OR Apache-2.0 | Cargo features include `wgpu`, `webgpu`, `vulkan`, `metal`, `cuda`, `rocm`, `cubecl`, `flex` (CPU) and `fusion`. **v0.22.0 (6 Oct)**: backend generic removed in favour of `Device::cuda(0)`/`Device::wgpu(..)`; LoRA/QLoRA added; LLVM-based CUDA/AMD codegen via CubeCL; Candle backend removed; NdArray/LibTorch deprecated. **v0.23.0-pre.1 (29 Oct)**: FP8/FP4 symmetric quant; ndarray/LibTorch removed. **pre.2 (9 Nov)**: KV-cache attention and sliding-window masking; native Metal through CubeCL; Vulkan atomics fix. | https://crates.io/api/v1/crates/burn ; https://github.com/tracel-ai/burn/releases |
| `burn-wgpu` / `cubecl` | 0.22.1 / 0.11.4 (0.12.0-pre.3 on 2026-11-30) | MIT OR Apache-2.0 | CubeCL is burn's kernel layer for wgpu, Vulkan, Metal, CUDA and ROCm. | https://crates.io/api/v1/crates/burn-wgpu ; https://crates.io/api/v1/crates/cubecl |
| `burn-lm` (tracel-ai) | archived, read-only since **4 Sep 2026** | n/a | README says it is "no longer maintained", making way for "a new Burn-powered AI engine" (no details yet). | https://github.com/tracel-ai/burn-lm |
| tracel-ai/models | — | Official models: MIT + Apache-2.0 | The only LLMs listed are community ports: Llama 2 (Gadersd/llama2-burn) and RWKV v7 (dymat/rwkv-burn). No official maintained Llama 3/Qwen example is listed. | https://github.com/tracel-ai/models |
| ONNX Runtime GenAI (microsoft/onnxruntime-genai) | PyPI `onnxruntime-genai` **0.20.0 (2026-11-14)** | MIT | The "generate() API" is described as "in preview and subject to change". It provides the generation loop, KV cache, sampling and grammar/structured output for tool calling. Official API docs exist for Python, C#, C, C++ and Java, but **not Rust**. Install channels documented: pip packages for CPU, `-directml` and `-cuda`; NuGet packages for CPU, `.Cuda`, `.DirectML` and `.WinML`. Windows ML uses the `Microsoft.ML.OnnxRuntimeGenAI.WinML` NuGet package, and the Windows ML page says the GenAI libraries are "0.x preview releases". There is a tutorial for Snapdragon (QNN). | https://pypi.org/project/onnxruntime-genai/ ; https://onnxruntime.ai/docs/genai/ ; https://onnxruntime.ai/docs/genai/howto/install.html ; https://learn.microsoft.com/en-us/windows/ai/new-windows-ml/run-genai-onnx-models |
| `ort` (pykeio) | 2.0.0-rc.15 (2026-10-19); 28.7M downloads | MIT OR Apache-2.0 | Binds core ONNX Runtime (badge shows ORT v1.31.0) and supports "other pure-Rust runtimes" as alternative backends. **No GenAI/generate() wrapper** is mentioned. | https://crates.io/api/v1/crates/ort ; https://github.com/pykeio/ort |
| Rust GenAI bindings | — | — | crates.io has no `onnxruntime-genai` or `ort-genai` crate (both return 404). A third-party `onnx-genai` 0.1.0 (MIT, justinchuby/onnx-genai, 167 downloads) is a separate Rust runtime built on ONNX Runtime, not a binding of Microsoft's library. | https://crates.io/api/v1/crates/onnx-genai |
| `mlx-rs` (now at github.com/oxiglade/mlx-rs) | 0.34.0 (2026-11-04); 303k downloads | MIT OR Apache-2.0 | "In active development". Builds against MLX 0.32.2; MSRV 1.88. Has `mlx-lm`, `mlx-lm-cli` and `mlx-lm-server` dirs plus a Mistral example. Features `metal`/`accelerate`. MLX is "optimized for Apple Silicon", so treat it as macOS-only for this product. | https://crates.io/api/v1/crates/mlx-rs ; https://github.com/oxiglade/mlx-rs |
| `wonnx` | 0.5.1 (2023-09-30) | MIT OR Apache-2.0 | **Archived 7 May 2025**, read-only. | https://github.com/webonnx/wonnx ; https://crates.io/api/v1/crates/wonnx |
| `candle-core` (huggingface) | 0.11.1 (2026-10-31); 12.9M downloads | MIT OR Apache-2.0 | Cargo features: `accelerate`, `cuda`, `cudnn`, `cutile`, `metal`, `mkl`, `nccl`. **No wgpu/WebGPU/Vulkan/ROCm feature.** The README lists CPU, CUDA and WASM (CPU in the browser). | https://crates.io/api/v1/crates/candle-core/0.11.1 ; https://github.com/huggingface/candle |
| `mistralrs` (EricLBuehler/mistral.rs) | crates.io **0.8.1 (2026-04-02)**; GitHub "Latest" is **v0.9.5**, so crates.io lags GitHub | MIT | CUDA and Metal; `mistralrs serve` exposes OpenAI-compatible `/v1` and Anthropic-compatible Messages endpoints. Vulkan is not mentioned. Model families listed include LFM3, Gemma 4 and Qwen3. | https://crates.io/api/v1/crates/mistralrs ; https://github.com/EricLBuehler/mistral.rs |
| `llama-cpp-2` (utilityai/llama-cpp-rs) | 0.1.161 (2026-11-03); 2.19M downloads, 987k recent | MIT OR Apache-2.0 | llama.cpp is vendored as a git submodule; the crate does not follow semver strictly. Cargo features include `vulkan`, `metal`, `cuda`, `rocm`, `opencl`, `webgpu`, `openmp`, `dynamic-link`, `dynamic-backends`, `system-ggml`, `llguidance` and `mtmd` (multimodal). | https://crates.io/api/v1/crates/llama-cpp-2/0.1.161 ; https://github.com/utilityai/llama-cpp-rs |
| `llama_cpp` (edgenai) | 0.3.2 (2024-04-29) | MIT OR Apache-2.0 | No release for over 2.5 years, so effectively unmaintained. | https://crates.io/api/v1/crates/llama_cpp |
| llama.cpp (ggml-org) | Release **b12921**, published 2 Dec (pre-release) | MIT | Prebuilt assets include **win-vulkan-x64/arm64** and **ubuntu-vulkan-x64/arm64**; Windows and Ubuntu ROCm 10.0 x64; CUDA 12.x/13.5; OpenVINO 2026.4.1; SYCL; Windows OpenCL-Adreno arm64; a Linux/Android Snapdragon build (CPU + Adreno + Hexagon NPU); macOS arm64/x64; and an iOS XCFramework. | https://github.com/ggml-org/llama.cpp/releases ; https://raw.githubusercontent.com/ggml-org/llama.cpp/master/README.md |
| web-llm (mlc-ai) | version not shown on the page | Apache-2.0 | Browser-only and WebGPU-accelerated. Claims an OpenAI-compatible API (streaming and JSON mode); function calling is "work in progress". Relevant only if the launcher embeds a webview. | https://github.com/mlc-ai/web-llm |

**Gaps**
- `github.com/microsoft/onnxruntime-genai`, its `/releases` page and its raw README all returned HTTP 404 to WebFetch during this session (the repo may have been renamed or moved, or it may be a fetch problem). As a result, I could not verify the full execution-provider list for GenAI 0.20 (QNN, WebGPU, CoreML, OpenVINO, NvTensorRtRtx) from a primary source. The install page shows only CPU, CUDA, DirectML and WinML packages, and the version comes from PyPI only.
- The `ort` docs site (ort.pyke.io) returned 403, so I could not read its list of alternative backends.
- llama.cpp: the README no longer embeds a backend table, and I did not open docs/build.md. The backend list above is inferred from the release assets plus `llama-cpp-2` feature flags.
- I did not run a burn LLM inference benchmark and found no official tracel-ai Llama-3-class example, so burn's "LLM readiness" is inferred from release notes only.
- For candle WebGPU, I found no PR or roadmap evidence either way beyond the absent feature flag.

## A7. Ollama and LM Studio: OpenAI-compatible APIs and licences

**Takeaway.** Both servers can be supported with one OpenAI-compatible client that has a configurable base URL: Ollama at `http://localhost:11434/v1`, LM Studio at `http://localhost:1234/v1`. Both also expose an Anthropic-style `/v1/messages`. Ollama's source repo is MIT-licensed, so redistributing its binaries is legally possible under MIT notice terms. However, Ollama Inc.'s Terms (Aug 2026) cover its "software" too: they forbid reverse engineering and using the service to build competing products, and they grant no trademark rights. The safest pattern is therefore to **detect** an existing install (or have the user install it) and not to rebrand or bundle it. LM Studio's app terms explicitly forbid distributing, sublicensing or transferring the Software and allow integration only through published interfaces. LM Studio, and very likely llmster, can therefore only be **detected and called** over its HTTP API, never bundled. Its SDKs (`lmstudio-js`, `lmstudio-python`) and the `lms` CLI source are MIT.

**Cited findings**

| Item | Ollama | LM Studio |
|---|---|---|
| Latest version | v0.40.19 stable (26 Nov); v0.40.20-rc1 (28 Nov) — https://github.com/ollama/ollama/releases (checked 2026-12-02) | not checked |
| Default base URL | `http://localhost:11434/v1/`. Cloud: `https://ollama.com/v1` with `OLLAMA_API_KEY`. The local server ignores the key, but clients must send one. — https://docs.ollama.com/api/openai-compatibility (checked 2026-12-02) | `http://localhost:1234/v1`. "it listens on http://localhost:1234" after `lms server start`. — https://lmstudio.ai/docs/developer/openai-compat ; https://lmstudio.ai/docs/app/basics/lmstudio-vs-llmster-vs-lms (checked 2026-12-02) |
| `/v1/chat/completions` | Yes. Streaming, JSON mode, `response_format`, seed, vision (base64 only), tools, reasoning control; no logprobs. | Yes |
| `/v1/responses` | Yes. Streaming, function tools and reasoning summaries. **Stateless only**: `previous_response_id`/`conversation` are unsupported. | Yes |
| `/v1/embeddings` | Yes (string or array input, `encoding_format`, `dimensions`) | Yes |
| `/v1/models` | Yes (`/v1/models` and `/v1/models/{model}`) | Yes |
| Other | `/v1/completions`; `/v1/audio/speech`, `/v1/audio/transcriptions`, `/v1/audio/translations` | `/v1/completions`; `/v1/decisions` (listed, not investigated) |
| Structured output | Native `/api/chat` `format` accepts a JSON schema. The docs say "Structured outputs work through the OpenAI-compatible API via `response_format`", but do not state that `type: json_schema` works. Not supported on Ollama cloud. — https://docs.ollama.com/capabilities/structured-outputs (checked 2026-12-02) | `response_format: {type: "json_schema", json_schema: {name, schema}}` on `/v1/chat/completions`. Enforced with llama.cpp grammars (GGUF) or Outlines (MLX). Docs warn that many models under 7B handle it poorly. — https://lmstudio.ai/docs/developer/openai-compat/structured-output (checked 2026-12-02) |
| Anthropic-compatible | **Yes, `/v1/messages`**: a subset with streaming, system prompts, base64 vision, tools (incl. `defer_loading`), thinking and `output_config.effort`. Not supported: `tool_choice`, `count_tokens`, prompt caching, batches, citations, PDFs. `budget_tokens` is not enforced. Release version not stated. — https://docs.ollama.com/api/anthropic-compatibility (checked 2026-12-02) | **Yes, `POST /v1/messages`**. Accepts `x-api-key` or `Authorization: Bearer` when auth is enabled. Streaming and tools are not described on that page. — https://lmstudio.ai/docs/developer/anthropic-compat (checked 2026-12-02) |
| Licence of the code | Repo: **MIT** — https://github.com/ollama/ollama (checked 2026-12-02) | App: proprietary (see terms). `lms` CLI: **MIT**, part of the lmstudio.js monorepo and "cannot be built standalone" — https://github.com/lmstudio-ai/lms. `lmstudio-js` (`@lmstudio/sdk`): **MIT** — https://github.com/lmstudio-ai/lmstudio-js. `lmstudio-python` (PyPI `lmstudio`): **MIT** — https://github.com/lmstudio-ai/lmstudio-python (all checked 2026-12-02) |
| Terms | Ollama Terms, "Last updated: August 2026". They cover website, software, APIs and services as one "Service". Ollama keeps all rights and trademarks. They prohibit reverse engineering "our software (except as permitted by law)", developing competing products, and automated access without permission. Paid subscriptions are billed via Stripe. They do not address redistribution. — https://ollama.com/terms (checked 2026-12-02) | App Terms, last updated **August 23, 2026**. The licence covers "personal and / or internal business purposes" (so work use is allowed with no separate enterprise licence mentioned). Some features may be paid (subscriptions, usage-based charges, credits). **Prohibited**: sublicensing, distributing, selling or transferring the Software; service-bureau or SaaS use; modification; and integration other than through Company-published interfaces. — https://lmstudio.ai/app-terms (checked 2026-12-02) |
| Headless | `ollama serve` (the MIT server) | **llmster** is the "headless daemon … core of the LM Studio desktop app, packaged to be server-native". Linux install is `curl -fsSL https://lmstudio.ai/install.sh \| bash`; start with `lms daemon up`. Its docs state no licence. — https://lmstudio.ai/docs/app/basics/lmstudio-vs-llmster-vs-lms ; https://lmstudio.ai/docs/developer/core/headless_llmster (checked 2026-12-02) |
| Bundle vs detect | Bundling the MIT binary is legally possible (keep the notice, do not use the trademark). Detecting it and deferring to the user's install is simpler and avoids the ToS questions. | **Detect only.** The terms forbid distribution, and integration must go through published interfaces (the HTTP API and SDKs qualify). |

**Gaps**
- Ollama: I did not confirm that `response_format.type = "json_schema"` is honoured on `/v1/chat/completions` (docs are ambiguous), and I did not find the release in which `/v1/messages` and `/v1/responses` first shipped.
- Ollama: I did not read the desktop app's own licence or EULA. The GitHub repo shows MIT; the Terms cover "software" generally. Whether the macOS/Windows GUI app contains non-MIT components is unverified.
- LM Studio: I did not check the current app version. I did not open the Tool Use and Messages pages, so tool-calling and streaming details on `/v1/messages` are unverified. llmster's own licence is unstated in its docs; I assume the app terms apply, but that is an inference.
- The LM Studio `/v1/decisions` endpoint was listed but not investigated.

## A8. Small-model cards: SmolLM3, LFM2/LFM3, Llama, Mistral and others

**Takeaway.** For a model the launcher can **download or bundle with no field-of-use or revenue strings**, the cleanest choices are the Apache-2.0 and MIT ones: **Qwen3.5 0.8B/2B/4B** (Apache-2.0, 262K context), **Gemma 4 E2B/E4B** (Gemma 4 is now **Apache-2.0**, unlike Gemma 3's custom terms), **Ministral 3 3B/8B** (Apache-2.0, unlike the 2024 Ministral 8B's Mistral Research Licence), **SmolLM3-3B** (Apache-2.0), **Phi-4-mini** (MIT) and **Aion-1.0-Instruct 2.3B** (MIT; see A9). Liquid's **LFM2/LFM3** are excellent at about 1-2B with 256K context (LFM3) and tool use, but the **LFM Open License v1.0 removes commercial rights for entities with annual revenue of $10M or more**. Llama 3.2 1B/3B adds "Built with Llama" attribution, a 700M-MAU clause and an AUP. Its EU carve-out applies only to the multimodal (Vision) models, not the 1B/3B text models. Meta has published no newer small (<10B) text model on HF since Llama 3.2.

**Cited findings** (all checked 2026-12-02. HF metadata from `https://huggingface.co/api/models/<id>`; Q4 GGUF sizes from `https://huggingface.co/api/models/<repo>/tree/main`; GB = 10^9 bytes.)

| Model | Params | Licence | Context | Languages / notes | Tools / reasoning | Q4 GGUF size | Source |
|---|---|---|---|---|---|---|---|
| **SmolLM3-3B** (HuggingFaceTB) | 3.08B | Apache-2.0 | 64K native; 128K with YaRN ×2 | EN, FR, ES, DE, IT, PT (plus some AR, ZH, RU) | `xml_tools` and `python_tools`; hybrid reasoning with `/think` / `/no_think` (thinking on by default) | Q4_K_M 1.92 GB (ggml-org/SmolLM3-3B-GGUF; unsloth Q4_0 1.81 GB) | https://huggingface.co/HuggingFaceTB/SmolLM3-3B |
| **LFM2** 350M / 700M / 1.2B / 2.6B (+ LFM2-8B-A1B MoE, 8.34B total) | 0.354 / 0.742 / 1.17 / 2.57B | **LFM Open License v1.0** (`lfm1.0`) | 32,768 | EN, AR, ZH, FR, DE, JA, KO, ES | Tool use: JSON tool list, Python-style calls | LFM2-1.2B: Q4_0 0.70 GB, Q4_K_M 0.73 GB (official LiquidAI/LFM2-1.2B-GGUF) | https://huggingface.co/LiquidAI/LFM2-1.2B |
| **LFM3-1.7B** (released about 27 Oct 2026; family also has LFM3-VL-2B, LFM3-Audio-2B, LFM3-Omni-2B and d1-2B) | 1.73B | LFM Open License v1.0 | **256K** | 16 languages (EN, AR, ZH, FR, DE, IT, JA, KO, PT, ES, VI, TH, ID, HI, RU, PL) | XML tool calls, deferred tools / tool search, structured outputs; thinking on by default (`enable_thinking=False` "can be inconsistent"). "Designed for the edge". Not recommended for agentic coding. Official GGUF, MLX, ONNX and OpenVINO builds. | Q4_K_M 1.10 GB; QAD-Q4_0 1.05 GB (official LiquidAI/LFM3-1.7B-GGUF) | https://huggingface.co/LiquidAI/LFM3-1.7B ; https://huggingface.co/api/models?author=LiquidAI&search=LFM3 |
| LFM Open License v1.0 terms | — | Commercial rights only while the entity is under the "Threshold", defined as "**annual revenue of 10 million United States dollars ($10,000,000) or more**". Non-profits are exempt for non-commercial or research use. Redistribution is allowed with the licence copy and notices. No trade-name use. Automatic termination on breach. | — | — | — | — | https://huggingface.co/LiquidAI/LFM3-1.7B/blob/main/LICENSE |
| **Llama 3.2 1B / 3B Instruct** (Meta) | 1.24B / 3.21B | Llama 3.2 Community License (gated) | 128K (quantized variants 8K) | EN, DE, FR, IT, PT, HI, ES, TH | No explicit tool-calling statement on the card (BFCL V2 25.7 for 1B) | 1B: Q4_K_M 0.81 GB; 3B: Q4_K_M 2.02 GB (unsloth). Meta's own SpinQuant 1B is 1,083 MB (ExecuTorch). | https://huggingface.co/meta-llama/Llama-3.2-1B-Instruct ; https://huggingface.co/api/models/unsloth/Llama-3.2-1B-Instruct-GGUF/tree/main |
| Llama 3.2 licence terms | — | Users with more than 700M MAU must request a licence. Must display "**Built with Llama**". Derived distributed models must have names starting "Llama". Ship a Notice file. **EU**: Section 1(a) rights are "not being granted" to EU-domiciled individuals or companies **for the multimodal models**; this does not apply to end users of products that incorporate them. AUP: https://www.llama.com/llama3_2/use-policy | — | — | — | — | https://huggingface.co/meta-llama/Llama-3.2-1B-Instruct |
| Newer Meta small models | — | — | — | Newest meta-llama HF repos are Llama 4 Scout/Maverick (17B active, Apr 2025) and Prompt Guard 2 22M/86M. **No sub-10B Llama text model after 3.2.** | — | — | https://huggingface.co/api/models?author=meta-llama&sort=createdAt&direction=-1&limit=25 |
| **Ministral 3** 3B / 8B / 14B (2512; Base, Instruct, Reasoning) | 3B ≈ 3.4B LM + 0.4B vision (3.85B total); 8B 8.92B; 14B 13.95B | **Apache-2.0** | 256K | EN, FR, ES, DE, IT, PT, NL, ZH, JA, KO, AR ("dozens") | Native function calling and JSON output; vision input. 3B Instruct fits about 8 GB VRAM at FP8. | 3B: Q4_K_M 2.15 GB; 8B: Q4_K_M 5.20 GB (official mistralai/*-GGUF) | https://huggingface.co/mistralai/Ministral-3-3B-Instruct-2512 ; https://huggingface.co/api/models/mistralai/Ministral-3-8B-Instruct-2512 |
| Ministral-8B-Instruct-2410 (old) | 8.02B | **Mistral Research Licence** (`mrl`) | — | — | — | — | https://huggingface.co/api/models/mistralai/Ministral-8B-Instruct-2410 |
| Newer Mistral small models | — | — | — | No Ministral successor after 2512 among the 25 newest mistralai repos (newest small ones: Shieldstral-1.0-3B, Voxtral-Mini-4B, Mistral-Multimodal-Embed-1B) | — | — | https://huggingface.co/api/models?author=mistralai&sort=createdAt&direction=-1&limit=25 |
| **Gemma 4 E2B / E4B** (Google; family also has 12B, 26B-A4B MoE and 31B) | E2B 2.3B effective (5.1B with embeddings); E4B 4.5B effective (8B) | **Apache-2.0** (gemma.ai licence page is the Apache 2.0 text; a separate "Prohibited use" page exists but was not read) | 128K (E2B/E4B) | Text, image and audio in; "35+ languages" out of the box | Native function calling; thinking toggled with `<|think|>` | Official QAT: E2B q4_0 3.35 GB; E4B q4_0 5.15 GB | https://huggingface.co/google/gemma-4-E2B-it ; https://gemma.ai/resources/apache-2/ |
| Gemma 3 1B / 4B; Gemma 3n E2B / E4B | 1.00B / 4.30B; 3n: 5.44B / 7.85B raw | **Gemma** licence (custom terms; gated) | — | — | — | Official QAT q4_0: 1B 1.00 GB; 4B 3.16 GB | https://huggingface.co/api/models/google/gemma-3-1b-it ; https://huggingface.co/api/models/google/gemma-3n-E2B-it |
| **Phi-4-mini-instruct** | 3.84B | MIT | — | — | — | Q4_K_M 2.49 GB (unsloth) | https://huggingface.co/api/models/microsoft/Phi-4-mini-instruct |
| **Qwen3** 0.6B / 1.7B / 4B | 0.75 / 2.03 / 4.02B | Apache-2.0 | — | — | — | 4B: Q4_K_M 2.50 GB (official Qwen/Qwen3-4B-GGUF) | https://huggingface.co/api/models/Qwen/Qwen3-4B |
| **Qwen3.5** 0.8B / 2B / 4B / 9B (Feb 2026) | 0.87 / 2.27 / 4.66 / 9.65B | Apache-2.0 | 262,144 native | Image (and video) input | Thinking off by default on 2B (prone to thinking loops); strong tool calling (`qwen3_coder` parser) | not checked | https://huggingface.co/Qwen/Qwen3.5-2B |

**Gaps**
- Q4 GGUF sizes for Qwen3.5 small models, Gemma 3n, LFM2-350M/700M/2.6B and Aion were not checked. Qwen/Qwen3-1.7B-GGUF showed no Q4 file, and no `unsloth/Aion-1.0-Instruct-2.3B-GGUF` repo was found.
- I did not read the Gemma 4 "Prohibited use" page, so whether it binds Apache-licensed users is unverified. I did not re-read the Gemma 3 Terms of Use.
- I did not read the Ministral 3 8B/14B cards individually (licence and params come from HF API metadata). The 3B card describes the whole family.
- Llama 3.2 native tool-calling format: the card gives only benchmarks. I did not open Meta's prompt-format docs.
- Qwen3.8 exists (27B, Flash-Next, 2.4T MoE; Aug 2026), but no small Qwen3.8 size appeared on HF.

## A9. Aion Instruct, Phi Silica and Mu

**Takeaway.** **Aion Instruct is real.** It is Microsoft's new on-device Windows SLM, **Aion-1.0-Instruct, about 2.3B parameters, MIT-licensed, 32K context**. It replaces Phi Silica (3.8B, about 3.5K context) behind the Windows AI APIs (`Microsoft.Windows.AI.Text.LanguageModel`) and also powers Edge's Prompt API. The open weights are on Hugging Face, and a 4-bit ONNX/WebGPU build is about 1.3 GB, so a cross-platform launcher could **ship or download Aion itself** through llama.cpp or ONNX Runtime GenAI on macOS and Linux too. The Windows system copy needs package identity (MSIX or a sparse package) plus the `systemAIModels` capability. Rollout: Windows Insider in early Dec 2026; retail and Phi Silica removal in Jan 2027. The Limited Access Feature (LAF) token is gone (Windows App SDK ≥ 2.6.4 for Phi Silica; Aion needs no LAF).

**Cited findings**

| Model | Facts | Source (checked 2026-12-02) |
|---|---|---|
| **Aion-1.0-Instruct-2.3B** (HF card) | "the foundational Small Language Model (SLM) in the Windows ecosystem", from the Windows Applied Sciences Group. **~2.29B params** with tied embeddings; 28 layers; GQA (24 query heads / 8 KV heads); hybrid attention (21 sliding-window layers with window 2048, 7 full); **32,768-token context**; vocabulary 200,029; bf16. Languages: EN, DE, ES, PT, IT, FR, ZH, JA (multilingual is about 6% of training data). **Licence MIT.** **Tool calling** through the chat template's `tools` parameter (`<|tool_call|>` / `<|tool_response|>`). Runs with Transformers (`trust_remote_code`), vLLM, SGLang, Docker Model Runner; llama.cpp/Ollama/LM Studio via community quants (the hub lists 17 quantized derivatives). Knowledge cutoff 2025-12. The card says "a further optimized version, paired with a content moderation model" becomes the Windows OS SLM, GA by end of Jan 2027. Benchmarks: MMLU 55.15, GSM8K 74.91, IFEval 83.90, MATH-500 48.0. HF createdAt 2026-11-18. | https://huggingface.co/microsoft/Aion-1.0-Instruct-2.3B ; https://huggingface.co/api/models?author=microsoft&sort=createdAt&direction=-1&limit=25 |
| **Aion-1.0-Instruct-2.3B-ONNX-WebGPU** | 4-bit symmetric block-wise weights (QAT checkpoint), FP16 activations and KV cache. **~1.3 GB** (`model.onnx.data`). Runs on ONNX Runtime GenAI 0.14.1 with `onnxruntime-webgpu` 1.27.0, or ONNX Runtime Web with the WebGPU EP; CPU fallback possible. Default `max_length` 4,096 (max 32,768); the KV cache is pre-allocated, so memory grows with `max_length`. No explicit VRAM figure. MIT. | https://huggingface.co/microsoft/Aion-1.0-Instruct-2.3B-ONNX-WebGPU |
| Aion rollout (Microsoft Foundry on Windows dev blog, 13 Nov 2026) | 2.3B vs 3.8B for Phi Silica; **32K input context vs 3.5K** for Phi Silica. Expanding to GPUs (NVIDIA RTX, AMD RDNA4). Standalone package at aka.ms/tryaion since Oct 2026. Insider rollout planned **12/4**; retail in **late Jan 2027**. Removes the LAF token. Adds invisible watermarking. Custom LoRAs must be retrained. **No tokens/s, memory or disk figures.** | https://devblogs.microsoft.com/foundry-on-windows/aion-instruct-local-ai-windows-gpu/ |
| Aion in Edge (Edge blog, 2 Jun 2026) | Aion powers the Edge **Prompt API** and **Writing Assistance APIs**, replacing Phi-4-mini there. Described as "smaller, faster, and more efficient" than Phi-4-mini, extending to weaker GPUs and to CPU-only devices. Preview in Canary/Dev. Open-source HF release was planned for July (the HF repo shows createdAt 2026-11-18). | https://blogs.windows.com/msedgedev/2026/06/02/expanding-on-device-ai-in-microsoft-edge-new-models-and-apis-for-the-web/ |
| **Phi Silica** (Learn page, updated 2026-11-25) | "**Phi Silica is being replaced by Aion Instruct**". **Dec 2026**: Insider rollout, with the active model chosen by Controlled Feature Rollout and a registry key for side-by-side testing. **Jan 2027**: retail; Phi Silica removed. **Hardware**: Copilot+ NPU (pre-installed); NVIDIA RTX 30+ with ≥6 GB VRAM; AMD RX 9060+ with ≥6 GB VRAM. The GPU path needs Developer Mode, Insider Experimental build 26300.8553+, Windows App SDK 2.2.2-experimental9+, and an IHV driver. The GPU model downloads on demand ("several gigabytes", via Windows Update). Prompt compression and speculative decoding are NPU-only. **Not available in China.** **No LAF token from Windows App SDK 2.6.4**, but "does not remove the requirements for **package identity**, the `systemAIModels` capability, supported hardware, model availability, or the user's Windows AI settings". Text-API output is watermarked from Oct 2026. API: `LanguageModel.GetReadyState/EnsureReadyAsync/CreateAsync/GenerateResponseAsync`, plus `TextSummarizer`, rewrite and text-to-table. | https://learn.microsoft.com/en-us/windows/ai/apis/phi-silica |
| Windows AI APIs setup | Apps need the `systemai:Capability Name="systemAIModels"` manifest entry and `MaxVersionTested` ≥ 10.0.26226.0. Stable Windows App SDK 2.5.1+. Ready states: `Ready`, `NotReady`, `DisabledByUser`, `NotSupportedOnCurrentSystem`. "Most APIs require a Copilot+ PC with an NPU." | https://learn.microsoft.com/en-us/windows/ai/apis/get-started |
| Phi Silica performance (Windows Experience blog, Dec 2024; vendor) | Derived from Phi-3.5-mini. 4-bit weights (QuaRot + GPTQ). **TTFT ~230 ms** for short prompts; **up to 20 tok/s**; 2K context at launch; Snapdragon X Elite NPU (>40 TOPS); context processing 4.8 mWh. | https://blogs.windows.com/windowsexperience/2024/12/06/phi-silica-small-but-mighty-on-device-slm/ |
| **Mu** (Windows Experience blog, 23 Jun 2025; vendor) | **330M encoder-decoder**; PTQ to int8/int16; ">100 tokens/second", and ">200 tokens/second" on Surface Laptop 7. On Hexagon NPU: 47% lower first-token latency and 4.7x faster decoding than a comparable decoder-only model. Powers the Settings agent only, with **no third-party API mentioned**. | https://blogs.windows.com/windowsexperience/2025/06/23/introducing-mu-language-model-and-how-it-enabled-the-agent-in-windows-settings/ |

**Gaps**
- Aion system-model tokens/s, TTFT, RAM and disk footprint are not published in any source I opened. The 1.3 GB ONNX size is the only size figure; GGUF Q4 sizes come from community quants and were not checked.
- Dates conflict: the dev blog says Insider rollout is planned for 12/4; the Learn page says "December 2026". I did not verify whether it has started.
- I did not open a page that says whether a fully **unpackaged** Win32 app (no sparse package) can call `LanguageModel`. The Phi Silica page requires package identity, so a Rust launcher would need an MSIX or a sparse "packaging with external location" identity. The sparse-package route itself was not verified on a Learn page this session.
- I did not verify Aion's NPU support list (Snapdragon / Intel / AMD) or whether Aion keeps the "not available in China" restriction.

## A10. Token rates on CPU-only laptops, AMD GPUs and Copilot+ NPUs

**Takeaway.** For a launcher's "AI answer" row (about 50-150 output tokens), a 1-3B Q4 model is comfortably interactive on almost any 2023+ hardware:
- Modern laptop CPUs get **about 20-25 tok/s for Llama 3.2 3B**, but low-end N150-class CPUs only about 9.
- Mid-range AMD dGPUs via llama.cpp Vulkan reach **50-140 tok/s even on a 7B Q4_0**, so 1-3B models run faster still.
- Ryzen AI NPUs (FastFlowLM) reach **about 63 tok/s (Llama 3.2 1B)** and **about 26 tok/s (3B)**, with prefill of 700-1,400 tok/s.
- Phi Silica on the Snapdragon NPU was published at **~230 ms TTFT, ≤20 tok/s**.

Prefill speed matters more than decode for a launcher (short answers, possibly long context), and GPU or NPU prefill is roughly 10-50× faster than CPU.

**Cited findings** (all checked 2026-12-02)

(a) CPU-only

| Model / quant | Hardware | Decode tok/s | Source type | URL |
|---|---|---|---|---|
| Llama 3.2 3B (Ollama-style "eval rate"; quant not stated, Ollama default tag is likely Q4_K_M) | Framework 13, Ryzen AI 5 340, CPU | 23.81 | Secondary, reproducible community benchmark (Jeff Geerling) | https://raw.githubusercontent.com/geerlingguy/ai-benchmarks/master/README.md |
| same | GMKtec G3 Plus, Intel N150, 16 GB | 9.06 | Secondary | same |
| same | Raspberry Pi 5, 16 GB | 4.88 | Secondary | same |
| same | Dell Optiplex 780, Core 2 Quad Q8400 | 1.09 | Secondary | same |
| Llama 2 7B, Q4_K_M (relative only) | Ryzen 7 7840U (15 W) vs Core Ultra 7 155H (28 W) | 7840U "up to 14% faster"; no absolute numbers | Vendor (AMD) as quoted in search snippet; AMD page returned 503, so **not opened** | https://www.amd.com/en/blogs/2024/accelerating-llama-cpp-performance-in-consumer-llm.html |

(b) AMD GPUs / iGPUs: llama.cpp Vulkan scoreboard, **Llama 2 7B Q4_0**, pp512 / tg128 tok/s (community, reproducible with `llama-bench`; thread started 18 Dec 2024, rows carry their own commits)

| GPU | pp512 | tg128 | with FA: pp512 / tg128 |
|---|---|---|---|
| RX 6600 | 758.5 | 50.6 | 804.6 / 53.2 |
| RX 7600 | 1167.2 | 58.0 | 1353.5 / 60.9 |
| RX 7600 XT | 840.9 | 53.0 | 1024.4 / 56.1 |
| RX 7800 XT | 2017.3 | 118.3 | 2197.1 / 124.9 |
| RX 9060 XT | 2844.8 | 71.1 | 3228.2 / 74.0 |
| RX 9070 | 3164.1 | 119.7 | 2860.0 / 119.5 |
| RX 9070 XT | 5201.7 | 136.6 | 5603.6 / 142.0 |
| "AMD Ryzen AI 300 Series" iGPU (Radeon 880M/890M class, not named) | 479.1 | 22.4 | 532.6 / 23.9 |
| "AMD Ryzen 7000 Series" / "8000 Series" iGPU (780M class, not named) | 281.6 / 267.3 | 19.9 / 19.8 | — |
| "AMD Ryzen AI Max+ 300" (8060S class) | 1487.1 | 51.8 | 1704.3 / 54.4 |
| "Intel Core Ultra 200 Series" iGPU | 865.0 | 24.4 | — |
| "Intel Core Ultra 300 Series" iGPU | 1380.1 | 24.5 | — |
Source: https://github.com/ggml-org/llama.cpp/discussions/10879. Inference, not measured: decode is memory-bandwidth-bound, so a 3B Q4 model (about 2 GB, versus about 3.8 GB for 7B Q4_0) should decode roughly 1.7-1.9× faster than these tg128 numbers.

Llama 3.2 3B on AMD dGPUs (Geerling, secondary): RX 7600 48.47 tok/s and RX 6700 XT 49.01 tok/s (llama.cpp Vulkan, but **host was a Raspberry Pi 5**, so these understate a PC); RX 7900 XT on a Ryzen 9 9950X host 131.2 tok/s. — https://raw.githubusercontent.com/geerlingguy/ai-benchmarks/master/README.md

(c) NPUs

| Model | Hardware / runtime | Decode tok/s | Prefill / TTFT | Source type | URL |
|---|---|---|---|---|---|
| Llama 3.2 1B | Ryzen AI 7 350 (Krackan Point) NPU, FastFlowLM v0.9.21, 1K context | 62.7 (33.7 @16K, 10.6 @128K) | prefill 1,442 tok/s | Vendor (FastFlowLM docs) | https://fastflow-page.pages.dev/docs/benchmarks/llama3_results |
| Llama 3.2 3B | same | 26.2 | prefill 678 tok/s | Vendor | same |
| Llama 3.1 8B | same | 12.7 | prefill 384 tok/s | Vendor | same |
| Qwen3 0.6B / 1.7B / 4B / 8B | same, FLM v0.9.19, 1K context | 53.7 / 28.4 / 14.3 / 8.3 | prefill 1,280 / 939 / 509 / 357 tok/s | Vendor | https://fastflow-page.pages.dev/docs/benchmarks/qwen3_results |
| Phi Silica (Phi-3.5-mini-derived, 4-bit) | Snapdragon X Elite NPU | up to 20 | TTFT ~230 ms (short prompt) | Vendor (Microsoft, Dec 2024) | https://blogs.windows.com/windowsexperience/2024/12/06/phi-silica-small-but-mighty-on-device-slm/ |
| Mu (330M encoder-decoder) | Copilot+ NPU / Surface Laptop 7 | >100, and >200 on SL7 | — | Vendor (Microsoft, Jun 2025) | https://blogs.windows.com/windowsexperience/2025/06/23/introducing-mu-language-model-and-how-it-enabled-the-agent-in-windows-settings/ |
| Aion-1.0-Instruct 2.3B | — | **not published** | — | — | https://devblogs.microsoft.com/foundry-on-windows/aion-instruct-local-ai-windows-gpu/ |
| Ryzen AI Software 1.9.0 | NPU/hybrid via ONNX Runtime GenAI (OGA); Lemonade SDK sits on OGA or llama.cpp; NPU mode can use FastFlowLM | no performance table on the overview page | — | Vendor docs | https://ryzenai.docs.amd.com/en/latest/llm/overview.html |
| Llama 3.2 3B (w4a16) | Qualcomm AI Hub page lists Snapdragon X Elite / X2 Elite CRD as supported devices | **no tok/s shown on the page** | — | Vendor | https://aihub.qualcomm.com/models/llama_v3_2_3b_instruct |

**Gaps**
- No vendor or reproducible numbers found for: Intel Lunar Lake / Panther Lake **NPU** LLM tok/s (OpenVINO docs only note NPU static shapes with a 1,024-token default prompt limit — https://docs.openvino.ai/2026/openvino-workflow-generative/inference-with-genai/inference-with-genai-on-npu.html appeared in search but was not opened); Snapdragon X Elite / X2 NPU for Llama 3.2 or Qwen (AI Hub page shows no numbers, and the GitHub model README returned 404); Foundry Local throughput; AMD Lemonade NPU tables.
- No first-party CPU-only llama-bench numbers for 1-4B models on Core Ultra or Ryzen U. The only absolute CPU numbers are Geerling's (Ollama-style, quant not stated on the page). The AMD llama.cpp blog returned 503.
- AMD iGPU rows in the Vulkan scoreboard are labelled by CPU family, not by exact iGPU (780M/890M). All dGPU numbers are for 7B, not 1-4B.
- The Qualcomm 2026 QMX blog (Snapdragon 8 Elite Gen 5 phone CPU, llama.cpp) gives only relative speedups (Q4 decode about 1.2× vs NEON), no absolute tok/s — https://www.qualcomm.com/developer/blog/2026/04/llama-models-acceleration-on-cpu-qmx

## A11. Apple Foundation Models availability and Private Cloud Compute

**Takeaway.** On macOS 26+ on Apple silicon (and iOS/iPadOS/visionOS 26+), `SystemLanguageModel` gives a free, built-in on-device model with a **4,096-token** session context, guided generation (`@Generable`), tools and guardrails. Apple documents availability through three unavailable reasons (`deviceNotEligible`, `appleIntelligenceNotEnabled`, `modelNotReady`).

**New with the 27 releases** is `PrivateCloudComputeLanguageModel`, with a **32K-token** context and stronger reasoning. It is gated by the managed entitlement `com.apple.developer.private-cloud-compute`, which is **only for App Store Small Business Program developers with under 2M first-time downloads**. There is no cloud API cost to the developer, but there is a per-user daily quota (iCloud+ upsell). A launcher distributed outside the App Store probably cannot use PCC. The App Store/TestFlight/ad hoc wording is on Apple's page; the Developer ID case is not addressed.

The framework is **Swift-only**: no Objective-C or C API is documented. A Rust app needs a Swift shim, and community crates (`foundation-models`, `fm-rs`) already ship one.

**Cited findings** (all checked 2026-12-02)

- **Platforms.** Framework: iOS / iPadOS / Mac Catalyst / macOS / visionOS **26.0+**; watchOS **27.0+**. Docs exist only for interfaceLanguage `swift`. — https://developer.apple.com/tutorials/data/documentation/foundationmodels.json (JSON behind https://developer.apple.com/documentation/foundationmodels)
- **Model versions.** "Currently, there are 3 model versions": OS 26.0–26.3, 26.4, and 27.0. Apple updates the model in routine OS updates. Variants: **AFM Core** and **AFM Core Advanced** (one per device; apps cannot pick). PCC = **AFM Cloud**. "All AFM models are capable of text and image understanding". — https://developer.apple.com/documentation/foundationmodels/systemlanguagemodel ; https://developer.apple.com/documentation/foundationmodels/detecting-available-apple-foundation-models
- **Availability API.** `SystemLanguageModel.Availability` = `.available` or `.unavailable(UnavailableReason)` with `appleIntelligenceNotEnabled`, `deviceNotEligible`, `modelNotReady`. PCC adds `.unavailable(.systemNotReady)`. — https://developer.apple.com/documentation/foundationmodels/systemlanguagemodel/availability-swift.enum/unavailablereason ; https://developer.apple.com/documentation/foundationmodels/detecting-available-apple-foundation-models
- **Context window.** "Apple's on-device foundation model has a context window of **4096 tokens per session**", covering prompts, instructions, tool definitions and I/O, schemas and responses. Exceeding it throws `contextSizeExceeded`. Runtime `contextSize` and `tokenCount(for:)` exist. The detecting-models doc says context size "can vary, even within the same model variant and version", so query `contextSize`. — https://developer.apple.com/documentation/foundationmodels/managing-the-context-window ; https://developer.apple.com/documentation/foundationmodels/systemlanguagemodel/contextsize
- **Guardrails.** `SystemLanguageModel.Guardrails` has `.default` and `.permissiveContentTransformations`, and violations raise `guardrailViolation`. Guardrails only work for supported languages; unsupported input throws `unsupportedLanguageOrLocale`. — https://developer.apple.com/documentation/foundationmodels/systemlanguagemodel/guardrails ; https://developer.apple.com/documentation/foundationmodels/supporting-languages-and-locales-with-foundation-models
- **Languages (Apple Intelligence).** English, Danish, Dutch, French, German, Italian, Norwegian, Portuguese, Spanish, Swedish, Turkish, Vietnamese, Chinese (Simplified and Traditional), Japanese, Korean. Vision Pro supports a subset (EN, FR, DE, IT, ZH, JA, KO, ES). Use `supportsLocale(_:)` and `supportedLanguages` at runtime. — https://support.apple.com/en-us/121115 ; https://www.apple.com/apple-intelligence/
- **Devices.** iPhone 15 Pro/Pro Max, iPhone 16 and later, iPhone Air, iPhone Duo. iPad mini (A17 Pro, A20 Pro) and iPads with M1+. **Macs with M1 or later** plus MacBook Neo (A18 Pro). All Vision Pro models. Apple Watch S9+/Ultra 2+/SE 3 paired with an eligible iPhone. Storage up to 8 GB (14 GB on iPhone 17 Pro and later). Intel Macs are not eligible. — https://support.apple.com/en-us/121115
- **Regions.** **China mainland**: not available on devices bought there, or when the user is in mainland China or has a mainland Apple Account region. **EU**: available on iPhone/iPad/Mac/Vision Pro with the 27 releases bringing more features, but "Siri AI will not initially be available in the EU on iOS, iPadOS, and watchOS". — https://support.apple.com/en-us/121115 ; https://www.apple.com/apple-intelligence/
- **Apple Intelligence must be enabled.** This is the explicit `appleIntelligenceNotEnabled` case. — https://developer.apple.com/documentation/foundationmodels/detecting-available-apple-foundation-models
- **Private Cloud Compute for third parties (new in 27).** `PrivateCloudComputeLanguageModel` requires iOS/iPadOS/macOS/visionOS/watchOS **27.0+**. It is a one-line swap: `LanguageModelSession(model: PrivateCloudComputeLanguageModel())`. It provides a "larger **32K-token** context size and stronger reasoning". No API keys or authentication are needed in the app. Users get a **daily request limit** and "can upgrade their iCloud+ subscription to get more access". The `quotaUsage` API (`isLimitReached`, `isApproachingLimit`, `limitIncreaseSuggestion.show()`, `resetDate`) and the `quotaLimitReached` error exist. Without the entitlement, the app "crashes with a fatal error" on the first prompt. — https://developer.apple.com/documentation/foundationmodels/adding-server-side-intelligence-with-private-cloud-compute ; https://developer.apple.com/documentation/foundationmodels/privatecloudcomputelanguagemodel ; https://developer.apple.com/documentation/foundationmodels/detecting-available-apple-foundation-models
- **PCC entitlement.** `com.apple.developer.private-cloud-compute` (Boolean, managed, 27.0+). **Eligibility**: enrolled in the App Store Small Business Program; **fewer than 2 million first-time downloads** across all apps; entitlement assigned to the account. Usable in App Store apps and via TestFlight/ad hoc. If the threshold is exceeded or the developer leaves the program, they must **migrate within 6 months**. "No cloud API cost". Footnote: daily limits apply, and "Expanded access to such features will be available for a fee in the future." — https://developer.apple.com/documentation/bundleresources/entitlements/com.apple.developer.private-cloud-compute ; https://developer.apple.com/private-cloud-compute/
- **Other 27-era framework additions** (from the topic list): dynamic profiles (`DynamicProfile`, `Profile`), image attachments (multimodal prompts), a custom `LanguageModel` provider protocol ("running a Core AI model in a Foundation Models session") and `LanguageModelExecutor`. The framework now states it "provides access to any large language model". — https://developer.apple.com/tutorials/data/documentation/foundationmodels.json
- **Rust access.** No C or ObjC API is documented (the docs carry only the `swift` interface language), so a Swift shim is required. Community crates exist:
  - `foundation-models` 0.12.3 (2026-11-21, MIT OR Apache-2.0, 3,980 downloads; github.com/doom-fish/foundation-models-rs). Ships a `swift-bridge/` dir and `build.rs`; needs macOS 26, Xcode 26 SDK and Apple silicon; offers streaming, tools, JSON-schema structured output and sessions; PCC not mentioned.
  - `fm-rs` 0.3.0 (2026-08-16, MIT, 3,529 downloads).
  - `tauri-plugin-apple-intelligence` 0.14.0 (claims on-device and PCC).
  — https://crates.io/api/v1/crates/foundation-models ; https://github.com/doom-fish/foundation-models-rs ; https://crates.io/api/v1/crates?q=foundation-models&per_page=5

**Gaps**
- I did not determine whether PCC works for **Developer ID / non-App-Store macOS apps**. Apple's page names App Store, TestFlight and ad hoc only, so assume no.
- No price for "expanded access" has been announced. I did not find the exact daily request number.
- The on-device context size for the 27.0 model / AFM Core Advanced may exceed 4,096 tokens. The doc's "can vary" note suggests it might, but I found no number. The PCC context is documented as 32K.
- I did not open a WWDC 2026 session page or newsroom article. The PCC facts come from developer docs and the developer.apple.com/private-cloud-compute page.
- I did not verify the `foundation-models` crate's bridge internals or its maintenance beyond crates.io metadata.

## A12. UX: Raycast Quick AI

**Takeaway.** Raycast's pattern is the reference design to copy: type in root search, press **Tab** (or let an unmatched query fall through to Quick AI as a fallback command on Enter), the answer **streams in the same launcher window**, Enter pastes/copies, typing continues the conversation, and **Cmd/Ctrl+J** hands the whole thread (history, model, attachments) to a full chat window. Model choice is a per-surface default ("Auto" with Lightweight/Balanced/Flagship preference) plus a mid-conversation Change Model action — a launcher should expose one default fast model and a secondary picker, not a picker on every query. Note that Raycast moved AI fully behind a paywall (no free AI in 2026; credits-based), and citations render as favicon chips while streaming — but the exact citation layout isn't documented in the manual.

**Cited findings**
- Trigger: "Type your question, press `Tab`, and read the response… in the same window"; "Pressing `Tab` from Root Search always opens Quick AI, even with no text typed"; Quick AI can be set "as a fallback command in Settings → Launcher → Fallback Commands to send any unmatched Root Search text straight to Quick AI when you press `↵`"; Tab hint can be hidden ("the shortcut still works"). — https://manual.raycast.com/ai/quick-ai and full manual text https://manual.raycast.com/llms-full.txt (checked 2026-12-02)
- Rendering/streaming: "Quick AI streams the answer back in the same window." `↵` on the response "pastes the answer into the previously focused app by default" (configurable to copy). "Keep typing after a response to ask a follow-up. Quick AI is a full conversation." Auto-new chat after inactivity (default 5 min; options 5/10/15/30 min, 1 h, always, never). — https://manual.raycast.com/llms-full.txt (Quick AI section) (checked 2026-12-02)
- Continue in chat: "press `⌘ J`/`Ctrl J` to move the conversation into AI Chat. The full history, model, and any attachments come with it." — https://manual.raycast.com/ai/quick-ai (checked 2026-12-02)
- Model: default set per surface in Settings → AI → Models & Providers → Default Models ("Quick AI: The model used when you ask a quick question from Root Search"); "Auto" picks a model per request by preference Lightweight / Balanced (default) / Flagship (Flagship only on Pro+/Max); mid-conversation ⌘K/CtrlK → Change Model or Regenerate with Model…. The manual does **not** name a specific vendor model as the shipped default. — https://manual.raycast.com/llms-full.txt (checked 2026-12-02)
- v2.7 (Oct 9, 2026) fixed "new chats using the default model from the model list instead of the Quick AI default model"; added that custom-provider (BYO) models can use Raycast's Web Search, Read Page, Search Images and Chart tools, each routable "through Raycast, a company gateway, or a vendor API key such as Tavily or Exa". — https://raycast.com/changelog/macos/2-7 (checked 2026-12-02)
- Web search: AI Chat settings sidebar "Web Search: Let the model pull live results during the answer"; also a per-chat Tools toggle. Default on/off not stated. — https://manual.raycast.com/ai/chat (checked 2026-12-02)
- Citations: v1.96.0 (Apr 2025) "Type a question and press Tab to get instant answers with web citations"; at that time "50 free messages to use across AI Chat, Quick AI, and AI Commands" (historical, superseded). — https://raycast.com/changelog/1-96-0 (checked 2026-12-02). Windows v0.30 (Sep 2025): "Improved rendering of partial response while it is streaming in, especially for citations" and "Fix vertical alignment of citations without a favicon" → citations are rendered inline with favicons during streaming. — https://www.raycast.com/changelog/windows/0-30 (checked 2026-12-02)
- Gating (checked 2026-12-02): "AI isn't available on the Free plan" — https://www.raycast.com/pricing ; Pro $10/mo ($96/yr), Plus $20/mo ($192/yr), Max $50/mo ($480/yr) per pricing page; credits: Pro 500/mo, Pro+ 3,000/mo, Max 7,500/mo; trial credits expire after 7 days; BYOK requires a paid plan and doesn't consume credits — https://manual.raycast.com/ai/ai-credits . Note inconsistency: https://www.raycast.com/core-features/ai lists "Raycast Pro+: $16/month, or $192 billed annually" and a trial with "500 credits"; Quick AI page marks it "Pro Exclusive".
- Windows: Raycast's single manual documents Quick AI with Ctrl equivalents (Ctrl J, Ctrl K, Ctrl [ / ]) and the Windows changelog has Quick AI citation fixes, so Quick AI exists on Windows. Some adjacent features are tagged "(Only on Mac)" e.g. File Search "Send to Quick AI". — https://manual.raycast.com/llms-full.txt ; https://www.raycast.com/changelog/windows/0-30 (checked 2026-12-02)

**Gaps**
- Exact citation layout today (numbered inline refs vs. source chips vs. footer list) is not described in the current manual; only "citations … favicon" from changelog. A screenshot inspection was not possible.
- Which concrete model ships as the Quick AI default (likely "Auto/Balanced") is not stated explicitly.
- Whether Quick AI web search is on by default not stated. Pricing pages disagree ($16 vs $20 for Pro+/Plus).

## A13. UX: Alfred AI workflow

**Takeaway.** Alfred has no built-in AI; it ships an *official workflow* that renders answers in its generic **Text View** (a Markdown-preview text pane inside the Alfred window that a script updates by appending JSON responses — effectively pseudo-streaming). In Nov 2026 Alfred replaced the OpenAI-only "ChatGPT / DALL-E" workflow with a provider-agnostic "Brain Outsourcing" workflow (v26.1) that takes any OpenAI-compatible chat-completions endpoint + API key + model ID (OpenAI, Anthropic, Gemini, OpenRouter, Ollama, LM Studio, llama.cpp). Lesson for a launcher: a single "OpenAI-compatible endpoint + key + model id" config covers hosted and local models cheaply; no web search/citations are offered by Alfred's official workflow.

**Cited findings**
- Current official workflow: "Brain Outsourcing", Version 26.1, by the Alfred Team. Usage: "Launch a UI to query an LLM via the `chat` keyword"; "Configure the Hotkey for faster triggering" (no default hotkey). Config fields: API Endpoint, API Key ("For local LLMs this can generally be left empty and a dummy key is used"), Model ID ("the exact name of the model, which depends on your provider"); listed endpoints for OpenAI, Anthropic, Google Gemini, OpenRouter, Ollama, LM Studio, llama.cpp; example IDs e.g. `gpt-5.4-nano`, `llama3.2:1b`. — https://alfred.app/workflows/alfredapp/openai/ and https://github.com/alfredapp/brain-outsourcing-workflow (checked 2026-12-02)
- Legacy "ChatGPT / DALL-E Alfred Workflow": keyword `chatgpt` (also via Universal Action and Fallback Search), `dalle` for images; ⌥↩ shows chat history (title = first question, subtitle = last), ↩ archives current chat and loads selected, ⌘↩ clears/starts new, ⇧↩ stops generating; OpenAI API key required. Repo banner: "archived by the owner on Nov 18, 2026. It is now read-only." — https://github.com/alfredapp/openai-workflow (checked 2026-12-02)
- Alfred 5.5 introduced "the Grid, Text, Image and PDF views" and the ChatGPT/DALL-E workflow ("Have a conversation with ChatGPT and create images using DALL-E"). — https://www.alfredapp.com/blog/releases/alfred-5-5-released-exciting-workflow-views/ (checked 2026-12-02)
- Text View: "a plain text editor with markdown preview and image support"; Script source "must output a structured JSON format"; optional Footer Text. — https://www.alfredapp.com/help/workflows/user-interface/text/ . JSON: required `response`; `behaviour.response` = replace (default) / append / prepend / replacelast; `rerun` 0.1–5.0 s ("Reruns only trigger while the view remains active"); `footer`; `actionoutput` closes view and passes response on. — https://www.alfredapp.com/help/workflows/user-interface/text/json/ (checked 2026-12-02). Streaming is therefore implemented by polling reruns + append/replacelast, not native token streaming.
- Alfred 5.6 announced as a workflow-improvement release (changelog not read). — https://www.alfredapp.com/blog/releases/alfred-5-6-released-workflow-improvments/ (located via search, not opened in detail)

**Gaps**
- Whether "Brain Outsourcing" streams tokens, keeps chat history, or supports Universal Action/Fallback Search: not stated on its page/README.
- No evidence found of a native "Ask AI" feature in Alfred core (5.5/5.6); 5.6 full changelog not read. Alfred is macOS-only.
- No web search or citations in either official workflow.

## A14. UX: Windows Copilot and Click to Do

**Takeaway.** On Windows the OS vendor itself has been churning: the Copilot app's Alt+Space "quick view" (a floating, always-on-top, resizable window above the taskbar) collides with any launcher that wants Alt+Space ("Windows will register whichever app is launched first"), so a launcher should not default to Alt+Space on Windows (or must detect conflicts). Microsoft's taskbar "Ask Copilot" search-box replacement was **temporarily disabled in Aug 2026** pending a new Copilot app, so there is no stable OS-level "AI in search" surface to emulate right now. Click to Do (Win+Q / Win+click, Copilot+ PCs only) shows the value of *on-device* small-model text actions (Phi Silica, streamed) with explicit opt-in to cloud for web search — but it is hardware- and region-gated (key features absent in the EEA and China).

**Cited findings**
- Copilot quick view (native app, Dec 2024 Insider rollout, still the documented behaviour): "You can access the new quick view for Copilot by using the Alt + Space keyboard shortcut on Windows 10 and 11 PCs"; movable/resizable; same shortcut closes it; Alt+Space conflicts resolved by "whichever app is launched first"; "PCs with the dedicated Copilot key will open the Copilot app in the main window." — https://blogs.windows.com/windows-insider/?p=177474 (post dated 2024-12-10; checked 2026-12-02)
- Shortcut config (secondary): Alt+Space can be toggled off in Copilot Settings; later builds use Alt+Space "Press to talk"/"Press and hold to talk" for voice. — https://pureinfotech.com/enable-disable-copilots-alt-spacebar-shortcut-windows-11/ (secondary, located via search, not opened) ; https://www.theregister.com/2025/03/11/microsoft_voice_chat_copilot/ (secondary, not opened)
- Copilot key / Win+C: Settings → Personalization → Taskbar → "Ask Copilot toggle button"; "After that, Windows+C opens Copilot"; Copilot key options under Bluetooth & devices → Keyboard → "Customise Copilot key on keyboard": Search, Microsoft Copilot, Custom, Copilot; Taskbar Copilot setting overrides the key choice. — https://support.microsoft.com/en-us/accessibility/windows/copilot/use-a-screen-reader-to-manage-copilot-settings-in-windows (checked 2026-12-02). Copilot key can also be remapped to Context-menu/Right Ctrl. — https://support.microsoft.com/en-US/accessibility/windows/copilot/understand-updates-to-the-Copilot-key-on-Windows-devices (checked 2026-12-02)
- "Hey Copilot": "turned off by default"; enable "Listen for 'Hey Copilot'" in Settings → General; English wake word only, chat can continue in other languages; "only available in the Microsoft Copilot app on Windows desktop"; "Your PC detects the wake word locally" with an in-memory rolling buffer "never recorded or stored"; opens voice chat controls; offline → "the chat ends". — https://support.microsoft.com/en-us/microsoft-copilot/copilot-wake-word-hey-copilot (checked 2026-12-02)
- Ask Copilot on the taskbar: opt-in replacement for the Search box (Insiders, testing since Oct 2025); Copilot app release notes of 2026-08-14 (v152.0.4191.25) quoted: "we're temporarily disabling Ask Copilot on the taskbar to update the new experience"; new Copilot app unveiled 2026-09-25 (Chat/Cowork in Home, Code, Autopilot). — https://www.windowslatest.com/2026/10/07/nobody-wants-copilot-microsoft-pauses-copilot-on-windows-11s-taskbar-to-incorporate-your-feedback/ (**secondary**, checked 2026-12-02)
- Click to Do triggers: "Windows key + Q or with Windows key + mouse click"; also right swipe, Snipping Tool (≥11.2411.20.0), search results, Start. Screen analysis "always performed locally"; content leaves device only on actions like Search the web (Bing via Edge). — https://learn.microsoft.com/windows/client-management/manage-click-to-do (updated 2026-08-18; checked 2026-12-02)
- Click to Do actions: text — Copy, Open with, Search the web, Summarize, Create a bulleted list, Rewrite (Casual/Formal/Refine), Draft with Copilot in Word, Reading Coach, Immersive Reader; image — Copy, Save as, Share, Open with, Visual search with Bing, Blur background / Erase objects (Photos), Remove background (Paint); "Ask Copilot" opens Copilot "with your content in the prompt box". — https://support.microsoft.com/en-us/windows/click-to-do-do-more-with-what-s-on-your-screen-6848b7d5-7fb0-4c43-b08a-443d6d3f5955 (checked 2026-12-02)
- On-device model: Summarize/Rewrite/Bulleted list "powered by … Phi Silica. Phi Silica leverages the NPU and the language model runs locally on Copilot+ PCs"; it "streams back the response"; English full set, French/Spanish subset. Requirements: Copilot+ PC or eligible Cloud PC, 40 TOPS NPU, 16 GB RAM, 8 logical processors, 256 GB storage. — https://learn.microsoft.com/windows/client-management/manage-click-to-do (checked 2026-12-02). Intelligent text actions need ≥10 selected words and MSA/Entra sign-in. — support page above.
- Region: EEA lacks Ask Copilot, Visual search with Bing, Reading Coach/Immersive Reader, Draft with Copilot in Word, Teams actions; China lacks Ask Copilot, Draft in Word, Summarize, bulleted list, Rewrite Formal/Refine. — support page above (checked 2026-12-02)

**Gaps**
- No current (2026) Microsoft primary page found documenting Alt+Space behaviour in the *new* Copilot app (Sept 2026 redesign): whether quick view still exists or Alt+Space is now voice-only is unverified (microsoft.com "what's new in Copilot on Windows" returned HTTP 503).
- Ask Copilot pause sourced from Windows Latest (secondary); the Copilot app release notes themselves were not opened.
- How Copilot quick view displays web citations not verified from a primary source.

## A15. UX: PowerToys Advanced Paste and Command Palette

**Takeaway.** Advanced Paste is a good model for "BYO provider" AI in a utility: off by default, a provider list with one default plus per-action overrides, online (OpenAI, Azure OpenAI, Azure AI Inference, Mistral, Google) **and local** (Foundry Local, Ollama, Phi Silica) providers, saved custom prompts with their own hotkeys, and a **preview-before-paste** step (on by default). Anthropic is *not* a listed provider. Command Palette (PowerToys' launcher) has **no first-party AI chat**; AI exists only via third-party gallery extensions — i.e. Microsoft has not shipped an "AI answer row" in its own launcher.

**Cited findings**
- Trigger: Advanced Paste window "default: Win+Shift+V"; Paste with AI "is off by default"; "Show the AI paste input box" (on by default). — https://learn.microsoft.com/en-us/windows/powertoys/advanced-paste (ms.date 2026-11-17; checked 2026-12-02)
- Providers (table): OpenAI, Azure OpenAI, Mistral, Google, Azure AI Inference (online); Foundry Local, Ollama, Phi Silica (local; Phi Silica "on supported Copilot+ PCs with an NPU"). One provider is default; overrides per action. Anthropic not listed. — same URL (checked 2026-12-02)
- Preview: "Custom format preview — Preview the output of AI formats and Image to text before you paste. This setting is on by default." Fix spelling and grammar has optional "Coaching mode" preview explaining changes. Long AI operations are cancellable (X button). — same URL (checked 2026-12-02)
- Custom actions: name, description, prompt, optional model override, optional shortcut, show-in-window toggle. Semantic Kernel action-chaining "only available when using OpenAI as the model provider". CLI `PowerToys.AdvancedPaste.CLI.exe transform --action paste-with-ai --prompt …`. Group policy can block online models ("Allow using online AI models"). — same URL (checked 2026-12-02)
- Releases: v0.102.3290.0 (01 Dec, Latest): "Shows an AI compliance notice when Paste with AI is enabled"; v0.101.2362.0 (25 Aug): Advanced Paste "now supports on-device transformations with Phi Silica". — https://github.com/microsoft/PowerToys/releases (checked 2026-12-02)
- Command Palette: no AI items in the last three release notes (same URL). Third-party "LLM Extension" (publisher Lio Qing) in the official CmdPal extensions gallery: chat with Ollama, OpenAI-compatible, Azure OpenAI, Google, Mistral. — https://microsoft.github.io/CmdPal-Extensions/extensions/lioqing.llm-extension/ (checked 2026-12-02). Another: "Command Palette LLM" (maxnevans) — https://microsoft.github.io/CmdPal-Extensions/extensions/maxnevans.command-palette-llm/ (located via search, not opened).

**Gaps**
- Whether Paste with AI streams output into the preview (vs. showing it on completion) is not documented.
- Exact release that added Foundry Local/Ollama/Google/Mistral (reported as v0.96, Nov 2025, by secondary press) not confirmed from the release notes (BetaNews returned 403).

## A16. UX: ChatGPT, Claude and Perplexity desktop quick entry

**Takeaway.** All three vendors converge on a *global hotkey → small floating input → answer in a compact always-on-top window that can be promoted to the full app*. Hotkeys are all configurable and the defaults fight each other and launchers: ChatGPT Option+Space (mac) / Alt+Space (Win), Claude double-tap Option (mac only; Option+Space is an alternative), Perplexity both-Command-keys (mac). A cross-platform launcher should (a) never assume it owns Alt/Option+Space, (b) detect registration failure and prompt for a new hotkey (ChatGPT's Windows doc explicitly warns of this), and (c) for citations follow the de-facto standard: **numbered inline citations with hover preview + click-through, plus a "Sources" list/panel** (Perplexity, ChatGPT). Note product churn: OpenAI's July 2026 desktop rewrite made Option+Space open Codex for some users.

**Cited findings**
- **ChatGPT (mac, legacy/"Classic")**: Aug 6, 2024 — "side-by-side access to ChatGPT with the new companion window"; Option+Space can start a new chat / "Refocus the cursor to an open companion window" / reopen last; Nov 14, 2024 "Work with Apps": "ChatGPT can now read content from your coding apps"; Dec 19, 2024 added Apple Notes, Notion, Quip, Warp. Jul 9, 2026: "The previous ChatGPT macOS app is now called ChatGPT Classic." — https://help.openai.com/en/articles/9703738-desktop-app-release-notes (checked 2026-12-02)
- **New ChatGPT desktop app** (2026): "includes Chat and Work under ChatGPT, alongside Codex, on macOS and Windows"; article does not mention companion window/hotkeys/Work with Apps. — https://help.openai.com/en/articles/20001276-moving-to-the-new-chatgpt-desktop-app (checked 2026-12-02). User report (secondary, OpenAI community forum, 2026-07-10): "Now, pressing Option + Space opens Codex instead"; OpenAI Support only said it would pass feedback on. — https://community.openai.com/t/companion-window-should-stay-available-for-chatgpt-not-only-codex/1386295 (checked 2026-12-02)
- **ChatGPT (Windows)**: "press Alt+Space to open the companion window"; window "remembers where you placed it"; shortcut at "Settings > App > Companion window hotkey"; "will not work if it is already registered with another Windows application." — https://help-lb.openai.com/en/articles/9982051-using-the-chatgpt-windows-app (checked 2026-12-02; may describe pre-2026 app)
- **ChatGPT citations**: "Responses that use web search may include citations"; "On desktop web, you can also point to a citation to preview it"; sources via ••• → "View sources" or a Sources button; search is automatic or manual (+ → Web search, or @); available on Free, Go, Plus, Pro, Business, Enterprise, Edu and signed-out. — https://help.openai.com/en/articles/9237897-search-in-chatgpt (checked 2026-12-02)
- **Claude desktop quick entry (macOS only)**: "Double-tap the Option key to open Claude from any app" (default); alternatives "Option + Space" or a custom shortcut; after opening, "Drag to take a screenshot" or click a window to attach its contents; voice dictation on Caps Lock, "disabled by default because it takes over your Caps Lock key"; "Quick entry is currently only available for macOS users"; macOS 12+ (14+ for dictation); needs Screen Recording, Accessibility, Speech Recognition permissions; shows recent five conversations under "New chat". — https://support.claude.com/en/articles/12626668-use-quick-entry-with-claude-desktop-on-mac (checked 2026-12-02)
- **Perplexity desktop**: "The floating task bar opens Perplexity while you work in another app. It is available on Windows and Mac"; Mac default "pressing the left and right Command keys together"; Windows: "use Settings → Shortcuts to view or change the configured shortcut" (no default named); voice: Mac hold Fn, Windows Ctrl+Shift+X; open main app for "the full task, file, or history view". — https://www.perplexity.ai/help-center/en/articles/19800006-work-with-browsers-and-apps (checked 2026-12-02)
- **Perplexity citations**: each answer includes "numbered citations linking to the original sources" — https://www.perplexity.ai/help-center/en/articles/10352895-how-does-perplexity-work ; "Every Perplexity answer links to numbered citations: hover to preview it, or click through to read the full source", plus trust labels (Government, Academic, Trusted). — https://www.perplexity.ai/hub/getting-started (checked 2026-12-02)
- **Comet assistant**: "Quickly open Assistant panel by pressing Opt + A / Alt + A"; "Keeping Perplexity AI as your default is critical for agentic features." — https://www.perplexity.ai/help-center/comet/en/articles/11642841-key-settings-to-get-you-going ; Assistant "runs alongside your main browser window in a panel" and pulls visible text/metadata of the open page per request; @-mention other tabs. — https://www.perplexity.ai/help-center/comet/en/articles/11734688-assistant-panel (checked 2026-12-02)

**Gaps**
- New (2026) ChatGPT desktop app: current default quick-entry hotkey and whether a companion window still exists for chat (vs. Codex) — no primary source found.
- Claude desktop on Windows: no quick-entry; the asked-about "Ctrl+Alt+Space" was not found in any Anthropic source.
- Perplexity floating bar's shape/expansion and Windows default hotkey not documented; third-party cheat sheets list Cmd+Shift+P etc. (unverified, conflicting). Plan gating of the floating bar not stated.
- Overlay shapes (bar→window expansion) for all three were not verifiable without screenshots.

## A17. UX: Dia and Brave Leo

**Takeaway.** Both browsers put AI on the **same input the user already types into** (Dia's URL/command bar can send to Chat; Brave's address bar offers "Ask Leo" as a suggestion) plus a side panel opened by a hotkey (Dia ⌘E). That is the strongest precedent for a launcher "Ask AI" row: make AI a *suggestion row* inside the existing results list, not a mode switch. Brave Leo is the best privacy model to copy: anonymizing reverse proxy, no IP logging / no server-side retention, unlinkable subscription tokens, and BYOM (incl. local Ollama at `http://localhost:11434/v1/chat/completions`) that bypasses the vendor entirely. Leo's citation display evolved from "a link to a Brave Search results page" (2024) to "links to the sources used" (2025) — exact visual form is undocumented.

**Cited findings**
- **Dia status**: active, shipping weekly on both platforms — Mac 1.59.0 (2026-11-30), Windows 1.8.0 (2026-11-30), Windows 1.7.0 / Mac 1.58.0 (2026-11-19: "Connect a tool while Chat keeps working"; Morning Brief footer "shows roughly how many items Dia read and which tools contributed"); Mac 1.57.0 (2026-11-12) Atlassian integration "now uses their newly released MCP v2"; Windows 1.2.0 (Oct 15) "Skills Now Available"; Mac 1.59.0 "Peek opens links from Chat… in a quick preview". — https://www.diabrowser.com/changelog (checked 2026-12-02)
- **Dia Chat trigger**: "Press ⌘E to open Chat. Dia's ready."; "When using Chat, we send only what's needed to answer your request"; "Browsing context, chats, and history is used to provide you with better answers." — https://diabrowser.com/getting-started (checked 2026-12-02). Secondary (third-party cheat sheet): Ctrl+E on Windows; ⌘L command bar; ⌃⌘↩ sends command-bar text to Chat; ⇧⌘↩ Google search. — https://fastshortcuts.com/shortcuts/dia/ (located via search, not opened; secondary)
- **Dia skills**: built-in skills introduced in 0.43.0 as editable shortcuts in Chat (New Tab > Skills); 0.44.0 test skills from Skills Gallery without install; 0.45.0 skills use browsing history. — https://www.diabrowser.com/updates/0-43-0 , /0-44-0 , https://diabrowser.com/changelog/0-45-0 (located via search; summaries from search snippets, pages not individually opened)
- **Atlassian acquisition** of The Browser Company (~$610M cash, announced Sept 2025). — https://www.atlassian.com/blog/announcements/atlassian-acquires-the-browser-company (located via search, not opened)
- **Brave Leo trigger**: "Just start typing in the address bar and choose 'Ask Leo.'" or the toolbar Leo icon; mobile via menu. — https://brave.com/leo/ (checked 2026-12-02). Toolbar icon + full-page mode at brave://leo-ai — https://brave.com/blog/leo-roadmap-2025-update/ (2025-06-30; checked 2026-12-02)
- **Leo models**: free/Premium get "the latest models from Mixtral, Anthropic's Claude, and Meta's Llama" — https://brave.com/leo/ ; as of 2025-06-30: Llama 3.1 8B default, Claude Haiku, Qwen 3 14B; Premium reasoning models Claude Sonnet 4, DeepSeek R1; automatic model selection — https://brave.com/blog/leo-roadmap-2025-update/ (checked 2026-12-02)
- **BYOM**: GA for all desktop users from browser 1.69 (Aug 2024); "For Ollama, this is always `http://localhost:11434/v1/chat/completions`"; requests go "directly from the user's device to the specified model endpoint, bypassing Brave entirely"; for local models "no data is being transmitted to any third party." — https://brave.com/blog/byom-nightly/ (checked 2026-12-02)
- **Leo web search & citations**: 1.67 (2024-06-13) search-augmented answers using the Brave Search API, labeled, with "a link to a Brave Search results page"; individual source links promised for an upcoming release — https://brave.com/blog/leo-real-time-results/ ; 2025 update: responses include links to the sources used — https://brave.com/blog/leo-roadmap-2025-update/ ; "Leo uses Brave Search to enhance answers" — https://brave.com/leo/ (checked 2026-12-02)
- **Leo privacy**: "Leo doesn't retain or share chats, or use them for additional model training"; does "not collect identifiers that can be linked to you (such as IP Address)" — https://brave.com/leo/ ; "User inputs are always submitted anonymously through a reverse-proxy to our inference infrastructure" (2023) — https://brave.com/blog/leo-roadmap/ ; "We don't log your IP address or keep any server-side records"; chat history in local storage; Premium via unlinkable tokens — https://brave.com/blog/leo-roadmap-2025-update/ (checked 2026-12-02)
- **Leo pricing**: free (no account needed; access "may be more or less accessible depending on traffic levels"); Premium $14.99/month or $149.99/year, 7-day trial, higher rate limits — https://brave.com/premium/ (checked 2026-12-02)

**Gaps**
- Dia: how citations/sources are displayed in Chat, which models it uses, and Dia Pro pricing — not found on official pages. Whether the Atlassian deal closed was not verified from a primary source.
- Leo: exact citation UI (numbered vs. link list) and the current late-2026 model lineup not documented on pages opened; Leo keyboard shortcut not documented. Anthropic 30-day retention claim came from a search snippet (brave.com post not opened).

## A18. Rust LLM client crates

**Takeaway.** For a launcher that talks to OpenAI, Ollama, LM Studio and other OpenAI-compatible servers, **`async-openai`** fits best. It is MIT-licensed, 0.43.0 (Nov 2026) with 3.9M recent downloads, and supports a custom base URL, SSE streaming, the Responses API (feature flag), WASM and BYOT. **`genai`** (MIT/Apache-2.0, 0.7.6, released 2026-11-28) is a strong multi-provider option that speaks native Anthropic, Gemini and Ollama as well as arbitrary OpenAI-compatible endpoints. **`rig-core`** (MIT, 0.47.1) is heavier agent tooling: pre-1.0, frequent breaking changes, with MCP through `rig-rmcp`.

**Anthropic still publishes no official Rust SDK.** Its official SDKs are Python, TypeScript, C#, Go, Java, PHP and Ruby, plus the `ant` CLI. The community Anthropic crates are small and lightly used, so a thin in-house `reqwest` Messages client (or `genai`) is lower-risk. `llm-chain` is abandoned (last release Nov 2023), and `kalosm` is stale on crates.io (last release Feb 2025).

**Cited findings** (crates.io data from `https://crates.io/api/v1/crates/<name>`, checked 2026-12-02)

| Crate | Latest (date) | Licence | Downloads (all / 90-day) | Maintenance signal / notes | Extra source |
|---|---|---|---|---|---|
| `async-openai` (64bit) | 0.43.0 (2026-11-01) | MIT | 11.69M / 3.85M | Active. Responses API behind the `responses` feature; works with OpenAI-compatible providers via config or `OPENAI_BASE_URL`; SSE streaming; WASM (plus a separate `async-openai-wasm`); `byot` feature for custom types. | https://github.com/64bit/async-openai |
| `llm-chain` (sobelio) | 0.13.0 (2023-11-15) | MIT | 105k / 10k | **Abandoned in practice.** No release in 3 years. Repo not archived (33 open issues, 9 open PRs). | https://github.com/sobelio/llm-chain |
| `swiftide` (bosun-ai) | 0.34.1 (2026-12-01) | MIT | 87k / 2.9k | Active (release yesterday). RAG/agent framework, low adoption. | — |
| `kalosm` (floneum) | 0.4.0 (2025-02-09) | MIT/Apache-2.0 | 26k / 2.2k | crates.io stale for about 22 months. The repo has 1,559 commits and a new "Fusor" CPU+WebGPU GGUF backend marked "not ready for production use". | https://github.com/floneum/floneum |
| `rig-core` (0xPlaygrounds) | 0.47.1 (2026-11-25) | MIT | 4.95M / 2.41M | Very active. "Over 20 model providers"; MCP via `rig-rmcp`; `rig-core` builds for browser WASM; **pre-1.0, breaking releases**. | https://github.com/0xPlaygrounds/rig |
| `genai` (jeremychone) | 0.7.6 (2026-11-28) | MIT OR Apache-2.0 | 689k / 341k | Active. Providers include OpenAI, OpenAI Responses, Anthropic, Gemini, Ollama, Groq, xAI, DeepSeek, Mistral, Bedrock, Vertex and OpenRouter. Custom OpenAI-compatible endpoints via `GENAI_{n}_ENDPOINT` or `ServiceTargetResolver`; streaming; tool calling. | https://github.com/jeremychone/rust-genai |
| `llm` (graniet) | 1.3.8 (2026-04-19) | MIT | 139k / 22k | Moderate. No release for 7 months. | — |
| `anthropic-sdk-rust` (dimichgh) | 0.1.1 (2025-06-11) | MIT | 16.5k / 4.5k | Unofficial; single early release. | — |
| `anthropic-ai-sdk` (katsuhirohonda) | 0.2.27 (2026-01-11) | MIT | 50.6k / 6.3k | Unofficial; no release for about 11 months. | — |
| `clust` (mochi-neko) | 0.9.0 (2024-06-30) | MIT OR Apache-2.0 | 15k / 0.5k | Unofficial; stale. | — |
| `misanthropic` (mdegans) | 0.5.1 stable (2024-11-30); **1.0.0-alpha.26 (2026-11-17)** | MIT | 22k / 5.5k | Unofficial; active pre-release line. | — |
| `anthropic` (abdelhamidbakhta) | 0.0.8 (2024-09-03) | MIT | 36k / 5.9k | Unofficial; stale; squats the obvious crate name. | — |
| Official Anthropic SDKs | Python 2.16.0, TypeScript 1.16.0, C# 13.16.0, Go 2.17.0, Java 3.16.0, PHP 1.16.0, Ruby 2.16.0; `ant` CLI 2.15.0 | — | — | **No Rust SDK.** API version `2026-10-21` is current. An Anthropic "Apple Foundation Models" Swift package exists for `LanguageModelSession`, plus an OpenAI-SDK compatibility layer. | https://platform.claude.com/docs/en/api/client-sdks (rendered as https://platform.claude.com/docs/en/cli-sdks-libraries/overview) |

**Gaps**
- I did not check whether `async-openai` and `rig-core` expose an Anthropic-native client, or rig's full provider list (the README names only a subset).
- `llm-chain`: the latest commit date was not visible; "abandoned" rests on crates.io release history only.
- I did not check github.com/anthropics for an unpublished or experimental Rust repo beyond the official SDK page.

## A19. rmcp: conformance tier

**Takeaway.** `rmcp` is a safe default for MCP in the launcher, as a client to user-configured servers and/or as a server exposing launcher actions. It is an **official Tier 1** SDK on modelcontextprotocol.io, the top tier, alongside TypeScript, Python, C#, Go and Ruby. It is Apache-2.0, at 3.12.0 (2026-11-26), and implements the **current 2026-07-28 spec** while staying compatible with 2025-11-25 and earlier. Transports are stdio, child-process and Streamable HTTP (client and server). The legacy 2024-11-05 HTTP+SSE transport is deliberately unsupported, which matters only for very old remote servers.

**Cited findings** (all checked 2026-12-02)
- **Version, licence and adoption**: `rmcp` **3.12.0 (2026-11-26)**, **Apache-2.0**, 57.9M downloads (33.8M in the last 90 days), repo modelcontextprotocol/rust-sdk. — https://crates.io/api/v1/crates/rmcp
- **Tier**: the official SDK table lists **Rust: Tier 1**. The same table lists TypeScript, Python, C#, Go and Ruby as Tier 1; Java as Tier 2; Swift, PHP and Kotlin as Tier 3. — https://modelcontextprotocol.io/docs/sdk
- The MCP blog (30 Oct 2026, Ruby promotion) confirms Rust was already Tier 1. — https://blog.modelcontextprotocol.io/posts/ruby-sdk-tier-1/
- *Secondary*: the promotion happened through PR #3287, merged 21 Aug 2026, with 67/67 server and 50/50 client conformance (suite 0.2.0-alpha.11) on rmcp 3.0.1, the stable release of 29 Jul 2026. — https://www.digitalapplied.com/blog/mcp-sdk-conformance-tiers-what-tier-1-means
- **Tier criteria (SEP-1730)**:

  | Requirement | Tier 1 | Tier 2 | Tier 3 |
  |---|---|---|---|
  | Conformance tests | 100% | 80% | no minimum |
  | New spec features | before the spec release | within 6 months | — |
  | Issue triage | 2 business days | 1 month | — |
  | Critical (P0) fix | 7 days | 2 weeks | — |
  | Releases | stable release with clear versioning | at least one stable release | — |
  | Documentation | comprehensive | basic | — |

  Tiers 1 and 2 need a published dependency policy and a roadmap. Relegation follows 4 weeks of continuous conformance failures (any failure for Tier 1; more than 20% for Tier 2) or issues unaddressed for 2 months. Experimental features (Tasks, MCP Apps) are not required for any tier. The conformance suite is at github.com/modelcontextprotocol/conformance. — https://modelcontextprotocol.io/community/sdk-tiers
- **Protocol revision**: the current MCP revision is **2026-07-28**. It uses per-request version negotiation via `_meta` and the `MCP-Protocol-Version` header, plus a `server/discover` RPC; 2025-11-25 and earlier are the "handshake-based" revisions. rmcp "implements the 2026-07-28 spec and stays compatible with 2025-11-25 and earlier" (2025-06-18 is not named explicitly). — https://modelcontextprotocol.io/specification/versioning ; https://github.com/modelcontextprotocol/rust-sdk
- **Transports and features**: stdio (client and server); child process (client); **Streamable HTTP (client and server)**; worker/in-process. Standalone HTTP+SSE (2024-11-05) is "a deliberate non-goal". Supports Tasks (SEP-2663), elicitation (form and URL modes), OAuth, subscriptions and pagination. Sampling, roots and logging are marked deprecated under SEP-2577. — https://github.com/modelcontextprotocol/rust-sdk

**Gaps**
- I did not open the conformance repository's published rmcp results for 3.12.0, or PR #3287 itself; the PR details come from a secondary source.
- I did not verify whether rmcp explicitly negotiates 2025-06-18 (it is covered only by the "2025-11-25 and earlier" wording).
- I did not read rmcp's OAuth documentation.

## A20. Gemini API data retention and zero data retention

**Takeaway.** On the **Gemini Developer API, free-tier ("Unpaid Services") prompts and responses are used to improve Google products and may be read by human reviewers**; paid-tier content is not used for training but is **logged for 55 days for abuse monitoring**, and the Developer API offers **no self-serve way to switch that off** (Google's own ZDR page says to use Vertex AI / "Gemini Enterprise Agent Platform" for guaranteed ZDR). **Grounding with Google Search breaks ZDR on the Developer API**: prompts, context and output are stored for **30 days**, and "There is no way to disable the storage". On Vertex/Agent Platform, Search grounding stores derived queries for **up to 3 days** (also non-disableable); true ZDR + web grounding requires **Web Grounding for Enterprise**. Also: the terms say you **may only use Paid Services when making API clients available to users in the EEA, Switzerland or the UK** — a launcher shipping to EU users cannot rely on the free tier.

**Cited findings**
- Gemini API Additional Terms of Service — https://ai.google.dev/gemini-api/terms (HTTP 301 → https://aistudio.google.com/docs/terms; rendered), "Effective March 23, 2026", checked 2026-12-02:
  - "You may use only Paid Services when making API Clients available to users in the European Economic Area, Switzerland, or the United Kingdom."
  - Unpaid: "When you use Unpaid Services, including, for example, Google AI Studio and the unpaid quota on Gemini API, Google uses the content you submit to the Services and any generated responses to provide, improve, and develop Google products and services and machine learning technologies ..." and "To help with quality and improve our products, human reviewers may read, annotate, and process your API input and output. ... Do not submit sensitive, confidential, or personal information to the Unpaid Services."
  - EEA carve-out: "If you're in the European Economic Area, Switzerland, or the United Kingdom, the terms under "How Google uses Your Data" in "Paid Services" apply to all Services, including Google AI Studio and unpaid quota in the Gemini API, even though they are offered free of charge."
  - Paid definition: "Your access to Gemini API is a "Paid Service" only when accessing the API through a Cloud Project associated with an active billing account."
  - Paid: "Google doesn't use your prompts (including associated system instructions, cached content, and files ...) or responses to improve our products ... For Paid Services, Google logs prompts and responses for a limited period of time, solely for detecting and preventing violations of the Prohibited Use Policy ... and any required legal or regulatory disclosures. This data may be stored transiently or cached in any country in which Google or its agents maintain facilities."
  - Grounding with Google Search: "when using Grounding with Google Search, Google will store prompts, contextual information that you may provide, and output for thirty (30) days for the purposes of creating Grounded Results and Search Suggestions and the stored information can be used for debugging and testing of systems that support Grounding with Google Search. When using Grounding with Google Search via paid quota of Gemini API, this processing ... is in accordance with the Data Processing Addendum ..."
  - Display/storage obligations: "You will only use Grounding with Google Search in an application that is owned and operated by you and will only display the Grounded Results with the associated Search Suggestion(s) to the end user who submitted the prompt." "You will not ... cache, frame, syndicate, resell, analyze, train on, or otherwise learn from Grounded Results or Search Suggestions." "You may copy and store, for up to two (2) years, the text of the Grounded Result(s) ... (2) in chat history of an end user of your application only for the purpose of allowing that end user to view their chat history ..."
- Abuse monitoring — https://ai.google.dev/gemini-api/docs/usage-policies (markdown variant `.md.txt`), checked 2026-12-02: "Google retains the following data for fifty-five (55) days for the purposes of detecting and preventing violations of the Prohibited Use Policy ...: Prompts ... Contextual Information ... Output". "Data can be accessed for human review only by authorized Google employees ... It is not used to train or fine-tune any AI/ML models besides those used specifically for policy enforcement."
- ZDR page — https://ai.google.dev/gemini-api/docs/zdr (markdown variant), checked 2026-12-02: "If your workload requires guaranteed zero data retention or enterprise data processing agreements, use Vertex AI." Grounding with Google Search: "Google stores prompts, contextual information, and generated output for thirty (30) days ... **There is no way to disable the storage of this information if you use Grounding with Google Search.**" Also: Interactions API stores state by default ("you must explicitly set the `store` parameter to `false`"); implicit in-memory caching (24-hour TTL, RAM only) "does not violate zero data retention".
- Developer-owned logs — https://ai.google.dev/gemini-api/docs/logs-policy (markdown variant), checked 2026-12-02: "Logging is on by default for Interactions API calls, and for Generate Content API calls in projects created on or after October 26, 2026." "Logs are retained for a default maximum period of 55 days ... can be updated in AI Studio to automatically mark logs for deletion after 7, 14, 28, or 55 days." Shared datasets are processed under the Unpaid Services terms. (These project logs are separate from abuse-monitoring logs.)
- Vertex AI / Gemini Enterprise Agent Platform ZDR — https://cloud.google.com/vertex-ai/generative-ai/docs/data-governance (301 → https://docs.cloud.google.com/gemini-enterprise-agent-platform/resources/zero-data-retention; rendered; "Last updated 2026-12-01 UTC"), checked 2026-12-02:
  - "Google won't use your data to train or fine-tune any AI/ML models without your prior permission or instruction."
  - "Only customers whose use of Google Cloud is governed by the Google Cloud Platform Terms of Service are subject to prompt logging for abuse monitoring."
  - Grounding with Google Search: "Google collects and stores logs, which contains ... queries derived from End User prompts and contextual information ... that are not associated with any Customer or its End Users for up to three (3) days ... There is no way to disable the storage of this information if you use Grounding with Google Search. If you require zero data retention, we recommend using Web Grounding for Enterprise."
  - Interactions API `store` defaults to true; set `store = false` for ZDR. Request-response logging is off by default.
- Vertex abuse monitoring — https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/abuse-monitoring.md.txt, checked 2026-12-02: flagged prompts "stored securely for up to 90 days in the same region or multi-region selected by the customer"; "customers with a Google Cloud Master Agreement are exempt from prompt logging for this abuse monitoring by default." Separate stricter logging (up to 30 days) applies to "Google Frontier Models" incl. Gemini 4 Neon/Carbon.
- Web Grounding for Enterprise — https://docs.cloud.google.com/gemini-enterprise-agent-platform/models/grounding/web-grounding-enterprise.md.txt, checked 2026-12-02: "Web Grounding for Enterprise doesn't store customer data." vs "Grounding with Google Search stores reliability logs for up to 3 days".

**Gaps**
- How to obtain ZDR on Vertex in practice: per the docs it means (a) a Google Cloud Master Agreement (exempts abuse prompt logging) plus (b) avoiding/configuring the listed features; I found no self-serve form on the pages opened. Web Grounding for Enterprise pricing not checked.
- The exact length of the "limited period" for paid-tier logging is stated as 55 days on the abuse-monitoring page, not in the Terms text itself (Terms say only "limited period of time").
- Whether the 30-day grounding storage on the Developer API also applies to free-tier grounding for Gemini 2.5 Flash-Lite (terms say "In addition to the general terms" for both Unpaid and Paid, so yes by reading — not separately confirmed).

## A21. EU AI Act Article 50(2): the deferred date

**Takeaway.** The Digital Omnibus on AI **is adopted and published**: **Regulation (EU) 2026/1744** of 8 July 2026, OJ L 2026/1744 of **24.7.2026**, in force on the third day after publication (27 July 2026). It did **not** move Article 50's general application date (still **2 August 2026** under Art. 113 second paragraph). It added a new **Article 111(4)**: providers of AI systems generating synthetic audio/image/video/text **placed on the market before 2 August 2026** must comply with Art. 50(2) **by 2 December 2026** — i.e. **today**. The "2 December 2027" figure is wrong for Art. 50(2) (2 Dec 2027 is the new date for Annex III high-risk systems under amended Art. 113(c)(i)); a system first placed on the EU market on/after 2 Aug 2026 has had no grace period at all. Practically: an AI-answer row shipping to EU users must already emit machine-readable "AI-generated" marking where Art. 50(2) applies to it.

**Cited findings**
- OJ reference — EUR-Lex document page via ELI http://data.europa.eu/eli/reg/2026/1744/oj (rendered), checked 2026-12-02: "Regulation (EU) 2026/1744 of the European Parliament and of the Council of 8 July 2026 amending Regulations (EU) 2024/1689, (EU) 2018/1139 and (EU) 2023/1230 as regards the simplification of the implementation of harmonised rules on artificial intelligence (Digital Omnibus on AI)" — "OJ L, 2026/1744, 24.7.2026, ELI: http://data.europa.eu/eli/reg/2026/1744/oj".
- Operative text — https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=OJ:L_202601744 (rendered), checked 2026-12-02. Article 1, point (39): "Article 111 is amended as follows: ... (b) the following paragraph is added: ‘4. Providers of AI systems, including general-purpose AI systems, generating synthetic audio, image, video or text content, that have been placed on the market before 2 August 2026 shall take the necessary steps in order to comply with Article 50(2) by 2 December 2026.’"
- Recital (38), same source: "To allow sufficient time for providers of generative AI systems subject to the marking obligations laid down in Article 50(2) of Regulation (EU) 2024/1689 to adapt their practices within a reasonable time without disrupting the market, it is appropriate to introduce a transitional period of four months for providers who have already placed their systems on the market before the 2 August 2026."
- Same source, point (40) amends only Art. 113 third paragraph points (a) and (c) and adds (d): "(c) Chapter III, Sections 1, 2, and 3, with the exception of Article 6(5), shall apply from: (i) 2 December 2027 as regards AI systems classified as high-risk pursuant to Article 6(2) and Annex III; and (ii) 2 August 2028 as regards AI systems classified as high-risk pursuant to Article 6(1) and Annex I"; "(d) Articles 102 to 110 shall apply from 27 July 2026." No amendment of Article 50 itself was found in the text (searched "Article 50 is"/"in Article 50").
- Entry into force, same source: "This Regulation shall enter into force on the third day following that of its publication in the Official Journal of the European Union." (published 24.7.2026 → 27.7.2026).
- Base text — Regulation (EU) 2024/1689, https://eur-lex.europa.eu/legal-content/EN/TXT/HTML/?uri=OJ:L_202401689 (rendered), checked 2026-12-02: Art. 113 "It shall apply from 2 August 2026." Art. 50(2): "Providers of AI systems, including general-purpose AI systems, generating synthetic audio, image, video or text content, shall ensure that the outputs of the AI system are marked in a machine-readable format and detectable as artificially generated or manipulated. ... This obligation shall not apply to the extent the AI systems perform an assistive function for standard editing or do not substantially alter the input data provided by the deployer or the semantics thereof ..."
- Secondary, for context only: a WebSearch summary (2026-12-02) noted the Commission proposal COM(2025) 836 had proposed a longer period ending 2 February 2027, and that a DLA Piper table (https://www.dlapiper.com/en/insights/publications/law-in-tech/2026/digital-omnibus-on-ai) lists "2 December 2027" for Art. 50(2) legacy systems — that conflicts with the OJ text above and should be treated as an error. I did not open either document.

**Gaps**
- I did not open the consolidated version of 2024/1689 (post-Omnibus) on EUR-Lex; the amendment text itself was read directly from the OJ.
- Not verified from primary text: the Commission proposal's original Art. 50(2) date (2 Feb 2027 per secondary summary), and the Art. 50(2) Code of Practice / Commission guidelines status.
- Whether a launcher that only relays a third-party model's text is itself a "provider" of an AI system generating synthetic text under Art. 50(2) (vs. the model vendor) is a legal-qualification question not addressed by these sources.
