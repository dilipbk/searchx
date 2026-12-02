# Instant answers for a cross-platform Rust launcher: (A) inline calculator / units / currency / date-time and (B) AI answer summaries (cloud + local)

Research date: 2026-12-02. All prices below were read from the linked page on 2026-12-02 unless a different date is given. "Third-party" marks vendor blogs / aggregators that I could not confirm against a primary page. Items I know only from prior knowledge and did not re-verify are placed under Gaps, never under Cited Findings.

---

## A1. Rust-native or embeddable calculation engines (Numbat, fend, rink, libqalculate, plain evaluators, SoulverCore)

### Takeaway
No single permissively licensed Rust engine covers everything Raycast/Soulver does. fend (MIT, arbitrary precision, units, ECB/UN currencies, percent phrases, bases, bitwise, date literals) and Numbat (MIT/Apache, strict dimensional analysis, IANA time zones, currency) are the two realistic embeddable cores; libqalculate is the feature ceiling (symbolic solve, matrices, uncertainty) but is GPL C++ with GMP/MPFR; rink's code is MPL but its unit database is GPL-3; evalexpr is now AGPL.

### Cited Findings
**fend (printfn)**
- Licence MIT; arbitrary-precision rational arithmetic, complex numbers, variables, bases 2–36, unit tracking (SI, US/UK customary, historical), trig, lambda calculus, D&D dice; ships WebAssembly npm packages (fend-wasm, fend-wasm-web, fend-wasm-nodejs); 1.1k GitHub stars. — [fend GitHub](https://github.com/printfn/fend)
- Syntax coverage relevant to a launcher: unit conversion with `to` / `as` / `in`; percentages `5%`, `5% * 80kg`, `5% of 100`; binary/octal/hex prefixes plus `<base>#<number>`; bitwise `& | xor << >>`; date literals `@1970-01-01` and arithmetic `@2000-01-01 + 10000 days`; complex (`i`, `real`, `imag`, `arg`); variables with `=` and last result in `_` / `ans`; user lambdas; `45 to roman`; keywords `to`, `as`, `in`, `of`, `per`, `mod`. Incompatible conversions return an error. — [fend manual](https://printfn.github.io/fend/documentation/)
- Currency: rates downloaded automatically (`10 EUR to USD`); `exchange-rate-source` = `auto` (both in parallel) / `UN` / `EU` / `disabled`; ECB became default in v1.5.4; `exchange-rate-max-age` default 259200 s (3 days). — [fend manual](https://printfn.github.io/fend/documentation/)
- Latest version listed: v1.5.9 dated 2026-10-21 ("Update dependencies"); library crate is `fend-core`. — [fend manual / changelog](https://printfn.github.io/fend/documentation/)
- The current manual documents only date literals and date arithmetic; time-of-day and time-zone support and matrices are not described. — [fend manual](https://printfn.github.io/fend/documentation/)

**Numbat (sharkdp)**
- Licences Apache-2.0 and MIT; units are first-class, physical dimensions are types in a static type system with inference; conversions use `->`; standard library is written in Numbat itself; "strict parser"; repo contains `numbat`, `numbat-cli`, `numbat-wasm` and `numbat-exchange-rates`. Explicitly not a CAS (no integrals/ODEs; points to WolframAlpha), and says unit coverage is not exhaustive (points to GNU units / Qalculate!). — [Numbat GitHub](https://github.com/sharkdp/numbat)
- Currency conversion works (`140 € -> GBP`); variables via `let`. — [Numbat docs](https://numbat.dev/docs/)
- Date/time: `now()`, `today()`, `datetime()`, `date()`, `time()` parsers (12-hour AM/PM formats supported; RFC 3339/2822 need an offset); time-zone conversion `now() -> tz("Asia/Kathmandu")` and `-> local`; `DateTime - DateTime` gives a duration; `calendar_add` / `calendar_sub` for calendar-correct month/year math; unix-time conversions; `weekday()`, `human()`. Caveats: a `day` is always 24 h, a `month` is 1/12 year — plain `+ 1 month` is inaccurate; use `calendar_add`. — [Numbat date and time docs](https://numbat.dev/docs/basics/date-and-time/)

**rink-rs**
- Source code MPL-2.0, but the data file `definitions.units` is GPL-3.0; features: arbitrary-precision math, SI derived-unit detection, dimensional-analysis help, temperature and currency conversions, SI/CGS/natural/US/UK/historical systems; library crate `rink-core = "0.9"`; README says "Repo moving to Codeberg" and GitHub issues/PRs are restricted to collaborators. — [rink-rs GitHub](https://github.com/tiffany352/rink-rs)

**libqalculate (Qalculate! engine)**
- GPL-2.0; 400+ units with daily-updated exchange rates; percent expressions such as "€500 - 20% to £"; arbitrary bases incl. negative/non-integer radices and Roman numerals; bitwise operators; date/time with time-zone conversion ("CET" to "utc+8"); factorization, simplification, differentiation, integration, solving most equations/inequalities; complex and infinite numbers; matrices and vectors; uncertainty propagation and interval arithmetic; "fault-tolerant and flexible input parsing". Requires GMP, MPFR, libxml2; recommends libcurl, ICU, gettext, iconv, readline. — [libqalculate GitHub](https://github.com/Qalculate/libqalculate)

**Plain expression evaluators**
- evalexpr switched to AGPL-3.0 at v12.0.0 (2024-10-17); current 13.1.0 is AGPL-3.0-only (older releases were MIT). — [evalexpr on docs.rs](https://docs.rs/crate/evalexpr/latest); [evalexpr 12 changelog](https://rust-digger.code-maven.com/src/evalexpr-12.0.1/CHANGELOG.md)
- fasteval is MIT. — [fasteval GitHub](https://github.com/likebike/fasteval)

**SoulverCore (the "natural-language math" benchmark)**
- Closed-source Swift xcframework; features: unit conversions, date & calendar math, rate and percentage phrase functions, time-zone conversions, variables, output formatting, custom units/functions, locale-aware decimal/thousands separators; ECB rate provider (33 currencies) plus hard-coded rates for 190 fiat/crypto currencies; claims "7k+ calculations/second on Apple silicon" and most expressions under 0.5 ms; thread-safe. Windows, Linux and Android builds are available via a separate SoulverCore-Multiplatform repository. Commercial/public use requires contacting the vendor for a licence (a free licence with attribution is one of the options). — [SoulverCore GitHub](https://github.com/soulverteam/SoulverCore)

### Inferences
- Feature matrix from the cited docs (Y = documented, – = not documented on the pages read):

| Capability | fend | Numbat | rink | libqalculate | SoulverCore |
|---|---|---|---|---|---|
| "15% of 80" | Y (`5% of 100`) | – (percent as `1%` factor only) | – | Y | Y |
| "120 + 15%" (percent-of-left semantics) | not confirmed | – | – | Y ("€500 - 20%") | Y (documented in Raycast as "20% off 80") |
| Units | Y | Y (typed) | Y (largest DB, GPL data) | Y (400+) | Y |
| Currency | Y (ECB/UN, cached 3 d) | Y | Y | Y (daily) | Y (ECB + crypto) |
| Bases / bitwise | Y / Y | – | – | Y / Y | Y (per Raycast "base conversion") |
| Time zones | – | Y (`tz("…")`, IANA names, not city names) | – | Y (abbreviations/offsets) | Y (cities) |
| "days until 25 dec" natural phrase | – (needs `@date` literals) | – (function syntax) | – | partial | Y |
| Variables / functions | Y | Y | – | Y | Y |
| Symbolic solve / matrices | – | – (explicitly not a CAS) | – | Y / Y | – |
| Complex numbers | Y | – | – | Y | – |
| Licence | MIT | MIT/Apache-2.0 | MPL-2.0 code + GPL-3 data | GPL-2.0 | proprietary |

- Decision pattern: use fend-core (or Numbat) as the default permissive engine, and write a thin natural-language pre-parser in the launcher for the phrases neither supports ("3pm PST in Kathmandu", "days until 25 dec", "20% off 80", "$1000 at 5% for 10 years"), mapping city/abbreviation → IANA zone and rewriting to engine syntax or to jiff calls. This is exactly the gap SoulverCore fills for Raycast-style UX.
- GPL engines (libqalculate, rink's unit file) force the whole launcher binary under GPL if linked; the only clean way to offer them in a non-GPL product is as an optional, separately installed helper process/plugin (e.g. shelling out to a user-installed `qalc`), which is how KRunner/Albert-style integrations avoid bundling concerns.
- AGPL evalexpr should be avoided in a distributed desktop app unless the app is AGPL; fasteval (MIT) is fine if only plain arithmetic is needed, but it adds nothing over fend.
- Numbat's strict static typing is a feature for false-positive control (garbage rarely type-checks) but a UX cost for casual input ("5 km + 3" is an error); fend is more forgiving.

### Gaps
- Not verified this session: kalk/kalker, cpc, meval, rust_decimal, astro-float, rug. From prior knowledge only (unverified): kalker is MIT with complex numbers, user functions and basic calculus; cpc is MIT with units but no currencies; rug wraps GMP/MPFR (LGPL, awkward on Windows/MSVC).
- No measured binary-size or evaluation-speed numbers were found for fend-core, Numbat or rink-core; only SoulverCore publishes a throughput claim. A quick `cargo bloat` + criterion benchmark is needed.
- Whether a maintained Rust binding crate for libqalculate exists was not checked.
- fend's exact handling of `120 + 15%` (adds 15 % of 120 vs adds 0.15) and Numbat's hex/bitwise support were not confirmed from the docs pages read.
- fend-core's embedding API surface (interrupt hooks, exchange-rate handler callback, random-number hook) was not readable from the pages fetched; check docs.rs/fend-core.

---

## A2. How leading products do the calculator (Spotlight, Raycast, PowerToys, others)

### Takeaway
Raycast sets the bar with natural-language phrases, time-zone cities, crypto/fiat, clear copy shortcuts and 3-month history; PowerToys shows the conservative alternative (a plain math plugin, with units, time/date and dev utilities as separate plugins behind activation prefixes); Spotlight covers math + currency but users report regressions in unit conversion after macOS 26.

### Cited Findings
**Raycast Calculator**
- Supports complex math and functions (`round`, `min`, `max`, `sum`, `gcd`, full trig incl. hyperbolic/inverse); units incl. CSS units ↔ px (`10ft in m`); currency (`100 usd in gbp`, names like `won`, shorthand `10K`) incl. crypto; time zones by city/airport ("5pm ldn in sf", "time in Tokyo", `diff Paris`), DST-aware time arithmetic; date math (days left in quarter/month, week numbers, workhours, ISO 8601); natural language ("What's 3% of $123?", `20% off 80`); money phrases (tips, VAT, split bills, `$1000 at 5% for 10 years compounded annually`); base conversion, fractions. — [Raycast manual: Calculator](https://manual.raycast.com/calculator.md)
- Actions: `↵` copies the answer; `⌘↵` / `Ctrl ↵` pastes into the active app; `⌥⌘C` copies the unformatted answer; `⌥⇧⌘C` copies question and answer; "Show History" keeps past calculations for three months. — [Raycast manual: Calculator](https://manual.raycast.com/calculator.md)
- Settings: syntax highlighting, colour conversion, flight tracker, weather, travel time (Mac only), REM/EM base (16); decimal separator follows the OS number format. Limitations listed: workdays ignore holidays; flight tracker needs a recognised airline designator or the `flight` prefix. Available on Mac, Windows, iOS. — [Raycast manual: Calculator](https://manual.raycast.com/calculator.md)
- Exchange rates are "updated in the background at regular intervals". — [Raycast Calculator extension page](https://www.raycast.com/extensions/calculator)

**PowerToys Run / Command Palette**
- PowerToys Run is "getting an upgrade to v2" — Command Palette is its evolution (doc dated 2026-09-14). — [Microsoft Learn: PowerToys Run](https://learn.microsoft.com/en-us/windows/powertoys/run)
- Calculator plugin: + − * / % ^, factorial, ceil/floor/round, exp/log/ln/sqrt/pow, min/max/abs/sign, rand/randi, pi, trig and hyperbolic functions; handles implied multiplication `2(3+4)`, `(1+2)(3+4)`. Direct-activation prefix `=` (`= 2+2`). No units, currency or dates in this plugin. — [Microsoft Learn: PowerToys Run](https://learn.microsoft.com/en-us/windows/powertoys/run)
- Locale: the calculator respects system number format; input/output can be forced to en-US in settings; when the list separator equals the decimal or group separator the user must add spaces: `min(7,8 , 9 , 4,3)`. — [Microsoft Learn: PowerToys Run](https://learn.microsoft.com/en-us/windows/powertoys/run)
- Unit Converter is a separate plugin (`%%`, `10 ft to m`, `to`/`in` interchangeable; 13 unit types; unit names not localised). Time and Date plugin (`)`): formats, calendar week, unix epoch; "for global queries the first word of the query has to be a complete match". Value Generator (`#`): GUID v1/v3/v4/v5/v7, MD5/SHA1/SHA256/SHA384/SHA512, base64 encode/decode, URL encode/decode. History plugin (`!!`) recalls past calculations. — [Microsoft Learn: PowerToys Run](https://learn.microsoft.com/en-us/windows/powertoys/run)
- Documented conflict warning: characters used in paths (`\ / ~ %`), math characters (`. , + - (`) and "names of mathematical operations" conflict with global queries of other plugins if used as activation commands. — [Microsoft Learn: PowerToys Run](https://learn.microsoft.com/en-us/windows/powertoys/run)

**Spotlight (macOS 26 Tahoe)**
- Accepts math expressions (`956*23.94`) and currency amounts (`$100`, `100 yen`, "300 krone in euros"). — [Apple Mac User Guide](https://support.apple.com/en-ie/guide/mac-help/mchldd6ba066)
- User complaint: unit conversion (e.g. "5 in to mm") reported as no longer working in Spotlight after upgrading to Tahoe; suggested check is System Settings › Spotlight › Results from Apps › Calculator / Conversions. — [Apple Support Communities thread](https://discussions-jp-prz.apple.com/thread/256162294)
- Tahoe added Quick Keys (short strings such as `sm` send message, `ar` add reminder) and a clipboard history (⌘4) that is off by default; 26.1 added retention choices (30 minutes / 8 hours / 7 days) and a clear button. — [MacRumors, June 2025](https://www.macrumors.com/2025/06/09/apple-supercharges-spotlight-in-macos-tahoe-with-quick-keys-and-more/); [MacRumors, Nov 2025](https://www.macrumors.com/2025/11/04/more-spotlight-clipboard-settings-macos-26-1/)

**Soulver / SoulverCore**
- Soulver CLI exposes the same engine on the command line and a Raycast store extension wraps it. — [Soulver CLI GitHub](https://www.github.com/soulverteam/Soulver-CLI); [Raycast store: Soulver](https://www.raycast.com/bitforger/soulver)

### Inferences
- Two product philosophies: (1) Raycast-style "one box understands everything" (needs a natural-language engine and careful ranking), (2) PowerToys-style "plain math is global, everything else needs a prefix" (cheap, predictable, fewer false positives, weaker discoverability). A good compromise: global plain math + unit/currency/time conversions when a strict grammar matches; prefix (`=`) forces calculator mode and shows parse errors.
- Copy semantics worth copying from Raycast: Enter = copy formatted, modifier = paste into frontmost app, another modifier = copy raw number (no thousands separators/units), another = copy "question = answer".
- PowerToys' locale section is direct evidence that decimal-comma vs list-separator ambiguity is a real support burden; expose an explicit "number format: system / en-US" setting.

### Gaps
- Raycast's manual does not name its calculation engine; that Raycast licenses SoulverCore is widely reported but was not confirmed in any source retrieved this session.
- Not researched this session: Alfred's calculator (`=` advanced mode), Flow Launcher plugins, KRunner (libqalculate runner), Albert, Numi; and user praise/complaint threads for those. No sourced user-sentiment data beyond the Spotlight thread.
- PowerToys Command Palette's own calculator documentation (whether it still splits units into a separate extension) was not read.

---

## A3. Detecting "is this input calculable?" (false positives, partial input, locale)

### Takeaway
No product documents its detection heuristics; what the docs do show is that shipping products rely on (a) parse success of a strict grammar, (b) explicit prefixes as escape hatch, and (c) "first word must match completely" rules for word-triggered answers. The detection layer has to be designed and tested in-house.

### Cited Findings
- PowerToys offers per-plugin "include in global result" toggles and direct-activation prefixes (`=` calculator, `%%` unit converter, `)` time/date, `#` value generator) so a plugin can be limited to explicit activation. — [Microsoft Learn: PowerToys Run](https://learn.microsoft.com/en-us/windows/powertoys/run)
- PowerToys' Time and Date plugin requires that "for global queries the first word of the query has to be a complete match"; system commands like `IP address` require the query to start with a specific word. — [Microsoft Learn: PowerToys Run](https://learn.microsoft.com/en-us/windows/powertoys/run)
- PowerToys documents known conflicts between math characters / "names of mathematical operations" and other plugins' queries. — [Microsoft Learn: PowerToys Run](https://learn.microsoft.com/en-us/windows/powertoys/run)
- Raycast needs disambiguation words in places: the flight tracker only triggers on a recognised airline designator, otherwise the user must prefix `flight`; colour names alone are not previewed (only inside expressions). — [Raycast manual: Calculator](https://manual.raycast.com/calculator.md)
- fend returns an error for incompatible unit conversions (so parse/evaluate failure is a usable "not calculable" signal); Numbat has a strict parser and static dimension checking. — [fend manual](https://printfn.github.io/fend/documentation/); [Numbat GitHub](https://github.com/sharkdp/numbat)
- SoulverCore supports locale-specific decimal and thousands separators. — [SoulverCore GitHub](https://github.com/soulverteam/SoulverCore)
- PowerToys input smoothing: a configurable delay "to wait for more input before executing a search", and separate wait budgets for immediate vs background plugins. — [Microsoft Learn: PowerToys Run](https://learn.microsoft.com/en-us/windows/powertoys/run)

### Inferences (proposed design; not sourced)
- Gate before parsing (cheap, runs every keystroke, < 50 µs): show a calculator row only if the input (1) contains at least one digit or a known constant/function call with parentheses, AND (2) contains an operator, a unit/currency token, a conversion keyword (`to`, `in`, `as`, `->`) or a percent sign, OR starts with the explicit `=` prefix. A bare number ("42"), bare identifier ("e", "pi", "c", "m", "in") or bare word never triggers; `pi`/`e` alone only with `=`.
- Reject patterns that parse as math but are almost never math: version strings (`1.2.3`, `v2.1`), IPv4 addresses, ISO dates and date-like `12/25/2026` or `2026-12-02` (route to the date answerer instead), phone numbers (`+1 415-555-…`, 7+ digit groups with dashes), file names (`report-2024.pdf`, anything ending in a known extension or containing a path separator), hex-looking words without `0x`, and time ranges (`9-5`). When the fuzzy file/app matcher has a strong hit for the same string, rank the calc row below it rather than hiding it.
- Result must be "interesting": suppress when the result's canonical string equals the input (identity), when evaluation needed a variable that is not defined, or when the engine returns a function/unit-less identifier.
- Partial input ("12 *", "(3+4", "10 km to"): on parse failure keep showing the last valid result dimmed for the same prefix, or auto-close parentheses / strip a trailing operator and evaluate that; never flash an error row unless in `=` mode.
- Locale: detect decimal comma from OS locale; treat `1.234,56` vs `1,234.56` by locale; accept `x`/`×` as multiplication only between numeric operands with spaces or digits on both sides (so "xbox 360" and "0x1F" are untouched); accept `÷`, `^`/`**`.
- Evaluate off the UI thread with a hard time/size budget (arbitrary-precision `9^9^9` and factorials must be interruptible — fend-core exposes interruption; verify) and debounce only the network-dependent parts (currency refresh), not local math.
- Show alternates in the detail row: hex/bin for integers, fraction for rationals, scientific notation, words; and record every copied result in a local history.
- Build a regression corpus (file names, app names, version numbers, phone numbers, dates, URLs, chemical formulas, song titles with numbers) and require zero calc rows on it; this is the only reliable guard against regressions.

### Gaps
- No public write-up of Raycast's, Spotlight's or Alfred's trigger heuristics was found; no GitHub issue threads quantifying false-positive complaints in PowerToys/Albert/Ulauncher were retrieved (search returned nothing specific).
- No sourced data on how users react to "last valid result" vs "show nothing" for partial input.

---

## A4. Currency/crypto rate sources, time-zone database crates and natural-language date parsing

### Takeaway
Frankfurter (free, no key, self-hostable, ECB + 100+ central banks, limited crypto) is the simplest offline-first rate source; jiff is the modern Rust date/time/time-zone library but was still 0.2.x in 2026; Rust natural-language date parsers are small, fragmented crates, so plan on a hand-written grammar for the dozen phrases that matter.

### Cited Findings
- Frankfurter v2: rates from 112 central banks and official sources (ECB queryable directly at `/v2/providers/ecb/rates`); 219 currencies plus 39 other assets; no API key; no quotas or daily caps (abuse rate-limiting only); open source, self-host via Docker; commercial use allowed subject to each provider's terms; rates "update throughout the day", each source publishing once or a few times daily; endpoints such as `https://api.frankfurter.dev/v2/rates?base=usd` and `/v2/rate/eur/usd`; history back to 1948 for USD, mostly 1990s+ for others; crypto coverage limited to BTC, ETH, SOL, XRP, USDT, USDC; precious metals XAU/XAG/XPT/XPD. v1 deprecated but kept available. — [frankfurter.dev](https://frankfurter.dev/)
- fend ships a working model for offline-first currency: fetch ECB and UN treasury rates (in parallel since v1.5.7), cache with a 3-day default max age, allow `disabled`. — [fend manual](https://printfn.github.io/fend/documentation/)
- SoulverCore's ECB provider covers 33 currencies and ships hard-coded fallback rates for 190 fiat and crypto currencies. — [SoulverCore GitHub](https://github.com/soulverteam/SoulverCore)
- jiff (BurntSushi): integrates with the system IANA time-zone database and automatically embeds a copy on platforms without one (i.e. Windows); MSRV 1.70; latest versions seen are 0.2.x, and the 0.2.26 changelog entry (2026-05-25) mentions updating the "Jiff 1.0 timeline", i.e. 1.0 had not shipped by then. — [jiff GitHub](https://github.com/BurntSushi/jiff); [jiff CHANGELOG](https://raw.githubusercontent.com/BurntSushi/jiff/master/CHANGELOG.md)
- jiff's own comparison notes that chrono-tz handles system tz data differently and that jiff caches zone lookups by name (author-written comparison). — [jiff COMPARE.md](https://raw.githubusercontent.com/BurntSushi/jiff/master/COMPARE.md)
- Natural-language date crates visible on docs.rs are small/low-version: `fuzzydate` 0.4.1, `nattydate` 0.2.0 ("deterministic natural language date/time preprocessor — no ML"), `date_time_parser` 0.2.0 (2020 origin), `whichtime` 0.1.0, `natural-date-parser` 0.1.x (chrono + pest), `smart-date` 0.1.0 (WIP). — [fuzzydate](https://docs.rs/crate/fuzzydate/0.4.1/source/src/lib.rs); [nattydate](https://docs.rs/crate/nattydate/latest); [date_time_parser](https://docs.rs/crate/date_time_parser/latest); [whichtime](https://docs.rs/crate/whichtime/latest); [natural-date-parser](https://docs.rs/natural-date-parser/0.1.2); [smart-date](https://docs.rs/crate/smart-date/latest)
- Numbat demonstrates the minimum useful date feature set (parse, tz convert by IANA name, differences, calendar add, unix time). — [Numbat date and time docs](https://numbat.dev/docs/basics/date-and-time/)

### Inferences
- Offline-first pattern: bundle a snapshot of rates at build time (always have an answer), refresh from Frankfurter/ECB at most daily in the background (never on keystroke), store fetch timestamp, and label results "ECB reference rate, updated 2 Dec" — turning the label amber when older than ~3 days (fend's default) and stating "offline rate from <date>" when stale. ECB-type reference rates are daily mid-market fixes, not tradeable quotes; say "reference rate".
- Crypto needs a second source (Frankfurter covers only six coins) and much shorter staleness thresholds; treat it as an opt-in online feature.
- "3pm PST in Kathmandu" requires three tables jiff does not provide: city → IANA zone (GeoNames-derived), ambiguous abbreviations (PST/IST/CST/BST) with locale-based defaults, and airport codes; plus a small PEG grammar. Embedding tzdb via jiff on Windows adds binary size but removes platform divergence.

### Gaps
- Not researched this session: exchangerate.host and Open Exchange Rates current terms/prices; ECB's own XML feed terms (only reached indirectly through Frankfurter/fend/SoulverCore).
- Maintenance status of chrono-english, dateparser, interim, two_timer, parse_datetime could not be established (search returned nothing on them); jiff's human-friendly duration parser was not examined.
- Whether jiff reached 1.0 between May and December 2026 is unconfirmed.

---

## A5. Other deterministic instant answers worth including

### Takeaway
The proven, low-risk set is dev utilities (UUID/hash/base64/URL-encode/epoch), time/date formats, colour conversion, world clock and unit/currency conversion; network-backed cards (weather, flights) are valuable but must be clearly gated. DuckDuckGo's community Instant Answers code base is archived, so it is inspiration rather than a dependency.

### Cited Findings
- PowerToys Value Generator: GUID/UUID v1, v3, v4, v5, v7; MD5, SHA1, SHA256, SHA384, SHA512; base64 encode/decode; URL encode/decode; escape/unescape data strings and hex chars. — [Microsoft Learn: PowerToys Run](https://learn.microsoft.com/en-us/windows/powertoys/run)
- PowerToys Time and Date: current time/date in many formats, calendar week, unix epoch seconds/ms, Windows file time, OLE Automation date, Excel 1900/1904 serials, custom format strings. — [Microsoft Learn: PowerToys Run](https://learn.microsoft.com/en-us/windows/powertoys/run)
- PowerToys system answers: `IP address` and `MAC address` commands (flagged as slower). — [Microsoft Learn: PowerToys Run](https://learn.microsoft.com/en-us/windows/powertoys/run)
- Raycast bundles into the calculator: colour conversion, CSS unit ↔ px, flight tracker, weather (needs location permission; errors if denied), travel time (Mac only). — [Raycast manual: Calculator](https://manual.raycast.com/calculator.md)
- DuckDuckGo's open-source Instant Answer repositories (zeroclickinfo-goodies, -spice, -fathead) are archived; last pushes October 2022; spice is listed as Apache-2.0. — [ecosyste.ms: zeroclickinfo-spice](https://awesome.ecosyste.ms/projects/github.com%2Fduckduckgo%2Fzeroclickinfo-spice); [ecosyste.ms: zeroclickinfo-goodies](https://awesome.ecosyste.ms/projects/github.com%2Fduckduckgo%2Fzeroclickinfo-goodies)
- Kagi's FastGPT API returns an answer plus a `references` array (title, snippet, url) — an example of the "answer + sources" card format. — [Kagi FastGPT API docs](https://help.kagi.com/kagi/api/fastgpt.html)

### Inferences
- Tier 1 (fully offline, deterministic, ship first): math/units/currency(cached)/time zones/date math; UUID v4/v7, hashes, base64/URL/JWT decode, epoch ↔ date; colour (hex/rgb/hsl/oklch) with swatch; number bases; emoji/symbol search; lorem ipsum; IP/MAC of this machine.
- Tier 2 (bundled data, licence review needed): dictionary definitions and thesaurus; unit of "what day is …"; holidays.
- Tier 3 (network, explicit opt-in, cached): weather, stocks/crypto quotes, flight status, package tracking, sports.
- Each Tier 1 answer should follow the same detection discipline as the calculator: strict prefix word or strict grammar, complete-first-word match (PowerToys' rule).

### Gaps
- Not researched this session: dictionary data options and licences (WordNet, Wiktionary via wiktextract/kaikki, macOS Dictionary Services API, FreeDictionaryAPI), emoji data crates (CLDR annotations, `emojis` crate), weather/stock data providers, and what Kagi/Google currently offer as widgets. From prior knowledge only (unverified): WordNet has a permissive BSD-style licence; Wiktionary-derived data is CC BY-SA (share-alike obligations on the data file); macOS Dictionary Services is macOS-only.

---

## B1. Cloud models with built-in cited web grounding, search APIs for DIY RAG, 2026 prices and latency

### Takeaway
All three major vendors price built-in web search at roughly $10–14 per 1,000 searches plus tokens, so a grounded one-search answer on a small model costs about 1–3 US cents; DIY retrieval (Brave/Tavily/Exa at $5–8 per 1,000) plus a cheap model is about half that. Small "reasoning" models are fast in tokens/sec but can have multi-second time-to-first-answer unless reasoning effort is turned down.

### Cited Findings
**Anthropic (checked 2026-12-02)**
- Model prices per MTok (input / output): Claude Haiku 5.5 $0.10 / $0.50 for prompts ≤ 100K tokens ($0.50 / $2.50 above), cache hit $0.01; Claude Sonnet 5.5 $2 / $10; Claude Opus 5.5 $4 / $20; Claude Fable 5.2 $8 / $40; Claude Haiku 4.5 $1 / $5. Claude 4.7+ models use a tokenizer producing ~30 % more tokens for the same text. No free tier; minimum credit purchase $5. — [Claude pricing](https://platform.claude.com/docs/en/about-claude/pricing)
- Web search tool: $10 per 1,000 searches plus token costs; search results count as input tokens; failed searches not billed. Web fetch tool: no additional charge beyond tokens (average 10 kB page ≈ 2,500 tokens). — [Claude pricing](https://platform.claude.com/docs/en/about-claude/pricing)
- Web search tool versions `web_search_20250305` (basic), `web_search_20260209` (dynamic filtering via code execution), `web_search_20260318` (response-inclusion control); parameters `max_uses`, `allowed_domains` or `blocked_domains` (not both), `user_location`; "single-fact queries typically use 1–3 searches". — [Claude web search tool docs](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool)
- Citations are always enabled for web search (`url`, `title`, `cited_text` up to 150 chars; these fields are not billed as tokens), and "when displaying API outputs directly to end users, citations must be included to the original source". — [Claude web search tool docs](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool)
- Streaming: search query and results arrive as stream events and "there is a pause while the search runs". — [Claude web search tool docs](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool)
- Search-triggering is steerable from the system prompt; Claude answers directly without searching for "established facts, math, science fundamentals". — [Claude web search tool docs](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool)

**OpenAI (checked 2026-12-02)**
- Standard-tier prices per 1M tokens (input / cached / output): gpt-6.2-astra $8.00 / $0.40 / $40.00; gpt-6.2-sol $2.00 / $0.10 / $10.00; gpt-5.4-mini $0.75 / $0.075 / $4.50; gpt-5.4-nano $0.20 / $0.02 / $1.25 (other listed models include gpt-6-astra and gpt-5.6-sol). — [OpenAI API pricing](https://developers.openai.com/api/docs/pricing)
- Web search tool: $10.00 per 1k calls with search content tokens billed at model rates; "web search preview" for non-reasoning models is $25.00 per 1k calls with search content tokens free. — [OpenAI API pricing](https://developers.openai.com/api/docs/pricing)

**Google Gemini API (checked 2026-12-02)**
- Paid-tier prices per 1M tokens (input / output incl. thinking): Gemini 3.8 Flash and 3.6 Flash $0.75 / $3.75 through 31 Dec 2026, rising to $1.50 / $7.50 from 1 Jan 2027; Gemini 3.5 Flash-Lite $0.30 / $2.50; Gemini 3.1 Flash-Lite $0.25 / $1.50; Gemini 2.5 Flash-Lite $0.10 / $0.40; Gemini 3.1 Pro Preview $2 / $12 (≤ 200k prompts). — [Gemini API pricing](https://aistudio.google.com/docs/pricing)
- Grounding with Google Search on Gemini 3+ models: 5,000 free search requests per month shared across models, then $14 per 1,000, default cap 1,500 per day per project; Gemini 2.5 Flash-Lite: 1,500 requests/day free then $35 per 1,000 grounded prompts. — [Gemini API pricing](https://aistudio.google.com/docs/pricing)
- For Gemini 3 and newer, billing is per search query the model executes (uncited intermediate queries count); Gemini 2.5 and older bill per prompt. Responses carry `url_citation` annotations with start/end indices and a `search_suggestions` HTML snippet whose usage requirements are set in the Terms of Service. Supported models include Gemini 4 Carbon/Argon/Neon/Hydrogen, 3.8 Flash, 3.6 Flash, 3.5 Flash-Lite. — [Gemini API: Grounding with Google Search](https://aistudio.google.com/docs/google-search)

**Perplexity (checked 2026-12-02)**
- Search API (raw results): $5.00 per 1K requests, or $1.00 per 1K with `search_type: "fast"`; billed per request (up to five queries per request), no token charges. Agent API tool fees: `web_search` $0.0025 per invocation ($0.001 fast), `fetch_url` $0.0005. — [Perplexity pricing docs](https://docs.perplexity.ai/docs/getting-started/pricing.md)
- Sonar Reasoning Pro: $2 / $8 per 1M tokens plus request fees of $6 / $10 / $14 per 1K requests for low / medium / high search context. — [Perplexity: Sonar Reasoning Pro](https://docs.perplexity.ai/docs/sonar/models/sonar-reasoning-pro)
- Sonar Pro: $3 / $15 per 1M tokens with the same $6 / $10 / $14 request fees (Pro Search: $14 / $18 / $22). — [Perplexity: Pro Search quickstart](https://docs.perplexity.ai/docs/sonar/pro-search/quickstart)
- Agent API catalog lists `perplexity/sonar` at $0.25 input / $2.50 output per 1M tokens. — [Perplexity: Agent API models](https://docs.perplexity.ai/docs/agent-api/models)
- Third-party (conflicts with the Agent API figure; unverified): base Sonar at $1 / $1 per 1M tokens plus $5 / $8 / $12 per 1K requests. — [Activepieces blog](https://www.activepieces.com/blog/perplexity-sonar-api-cost-per-search-2026-guide.md)

**Other grounded-LLM tools**
- xAI: server-side Web Search tool $5 per 1k calls on top of tokens. — [xAI pricing docs](https://docs.x.ai/developers/pricing)
- Mistral: web search $30 per 1K calls on top of model tokens. — [Mistral API pricing](https://mistral.ai/pricing/api/)
- Kagi FastGPT API: 1.5¢ per query ($15 per 1,000) with web search; cached responses free; returns `output` + `references`. — [Kagi FastGPT API docs](https://help.kagi.com/kagi/api/fastgpt.html)

**Search-result APIs for DIY RAG**
- Brave Search API: Search plan $5 per 1,000 requests with $5 monthly free credits, 50 queries/sec, includes "additional LLM context optimized for AI"; Answers plan $4 per 1,000 requests plus $5 per million input/output tokens, with citations, streaming and OpenAI-SDK compatibility (2 queries/sec). Prepaid credits, card required. Storing results or training on them requires a custom plan. — [Brave Search API](https://brave.com/search/api/)
- Tavily: 1,000 free credits per month (no card); pay-as-you-go $0.008 per credit; basic search 1 credit, advanced 2; plans from $30/month (4,000 credits) to $500/month (100,000 credits); extract 1–2 credits per 5 URLs. — [Tavily API credits docs](https://docs.tavily.com/documentation/api-credits)
- Exa: search with contents $7 per 1,000 requests (10 results), +$1 per 1,000 additional results; summaries $1 per 1,000; Exa Deep $12 per 1,000 requests. — [Exa pricing changelog](https://exa.ai/docs/changelog/pricing-update.md)
- Bing Search APIs: retirement announced 15 May 2025, fully decommissioned 11 August 2025; Microsoft's migration path is "Grounding with Bing Search" inside Azure AI Foundry agents, which returns model-grounded context rather than raw JSON results, so it is not a drop-in replacement (vendor blogs). — [Firecrawl blog](https://www.firecrawl.dev/blog/bing-search-api-alternatives); [You.com blog](https://you.com/resources/bing-search-api-alternative)

**Latency**
- Artificial Analysis comparison page: Claude Haiku 5.5 output speed 208–251 tok/s; "time to first answer token" 5.72 (low effort), 10.52 (medium), 20.60 (high), 46.69 (xhigh); Gemini 3.5 Flash-Lite 329 tok/s and 4.65. The page does not label the unit (presumed seconds) and the figures include reasoning time. — [Artificial Analysis: Haiku 5.5 vs Gemini 3.5 Flash-Lite](https://artificialanalysis.ai/models/comparisons/claude-haiku-5-5-vs-gemini-3-5-flash-lite)

**How a launcher controls cost (Raycast as the reference, post dated 10 Sep 2026)**
- Raycast moved from rate limits to usage-based AI credits: Pro $10/month with 500 credits, Pro+ $20 with 3,000, Max $50 with 7,500; stated reason: the cost of multi-step AI tasks rose while subscription prices had not. Connecting an existing Claude or ChatGPT subscription works on any paid plan; own API key, custom provider or local model requires a paid Pro plan in v2 (the user pays the provider separately). — [Raycast blog: Changing how Raycast AI is priced](https://www.raycast.com/blog/changing-how-raycast-ai-is-priced)
- Raycast local models run through Ollama and do not count against usage limits. — [Raycast manual: Bring Your Own AI](https://manual.raycast.com/ai/byoai.md)

### Inferences
- Estimated cost per answered query (one search, ~8k tokens of retrieved context, ~300–400 output tokens; my arithmetic from the list prices above, excluding reasoning tokens):
  - Claude Haiku 5.5 + web search: $0.010 search + ~$0.001 tokens ≈ **$0.011**
  - gpt-5.4-nano + web search: $0.010 + ~$0.002 ≈ **$0.012**
  - Gemini 3.5 Flash-Lite + Google grounding: **$0 search** within the 5,000/month free pool, then $0.014 per executed query (often 2+ queries per answer) + ~$0.003 tokens ≈ **$0.017–0.03**
  - Perplexity Sonar Reasoning Pro (low context): $0.006 + ~$0.02 tokens ≈ **$0.02–0.03**; Sonar via Agent API ≈ **< $0.01**
  - Brave Answers: $0.004 + $5/M tokens ≈ **$0.005–0.05** depending on context billed
  - DIY: Brave Search ($0.005) or Tavily basic ($0.008) or Exa with contents ($0.007) + Haiku 5.5 / Flash-Lite summarisation (~$0.001–0.003) ≈ **$0.006–0.011**
  - Kagi FastGPT: flat **$0.015**
- At ~1–2 cents per answer, a free tier of 10–20 AI answers/day costs the vendor up to ~$6–12 per active user-month; this is why the realistic menu is (1) bring-your-own-key, (2) subscription with credits, (3) small free daily quota, (4) response caching for identical queries, (5) local model as the unlimited free path — the same mix Raycast converged on.
- Time-to-first-token budget: built-in search adds a search round-trip before any answer token, and small reasoning models add thinking time (≈ 5 s at low effort for Haiku 5.5 per Artificial Analysis). For launcher UX, run the model at the lowest reasoning effort, cap `max_uses` at 1–2, and render sources/"searching…" state immediately. DIY retrieval lets the app show result links within a few hundred ms while the summary streams.
- Vendor terms to respect: Anthropic requires citations to be shown to end users; Google requires rendering its Search Suggestions per ToS; Brave forbids storing results without a custom plan (limits answer caching).
- Gemini 3.8/3.6 Flash prices double on 1 Jan 2027 — do not budget from the promotional price.

### Gaps
- Gemini 4 (Carbon/Argon/Neon/Hydrogen) prices were not captured (pricing page was truncated at 100k characters); Gemini 2.5 Flash price also not captured.
- No measured end-to-end latency for web-grounded answers (search + first token) from any provider was found; Artificial Analysis numbers are for ungrounded prompts and unit is unlabeled.
- Not researched this session: SerpAPI, Jina Reader, Linkup, You.com API prices; Kagi Search API and Summarizer prices; Tavily "fast" search depths; OpenAI web search citation/display terms; Brave's separate "AI Grounding"/LLM Context endpoint pricing (the plans page folds LLM context into the Search plan and does not list a Summarizer price). Brave's homepage says "up to $20 in free calls every month" while the plan table says $5 — unresolved conflict.
- A third-party claim that Perplexity will stop supporting Sonar on 27 Sep 2026 in favour of the Agent API could not be verified against Perplexity's docs (Sonar model pages were still live on 2026-12-02).

---

## B2. Fully local options: runtimes embeddable from Rust, small models, OS-provided models

### Takeaway
A 4–5B-effective-parameter open model (Gemma 4 E4B, Qwen3.5-4B, Phi-4-mini) in a 2.5–6 GB file runs at roughly 20–60 tok/s on current Apple silicon and 50+ tok/s on an 8 GB GPU, which is fast enough for a short streamed answer, but faithfulness varies wildly by model (Phi-4-mini 23.5 % vs Qwen3-4B 5.7 % hallucination when summarising supplied text). OS-provided models are free and zero-download but each is platform-locked, small-context and reachable from Rust only through a Swift or WinRT bridge.

### Cited Findings
**Runtimes usable from Rust**
- `llama-cpp-2` / `llama-cpp-sys-2` (utilityai/llama-cpp-rs): Apache-2.0 + MIT; "very close to raw bindings" to llama.cpp, updated semi-regularly; CUDA via `--features cuda`; README warns the project "does not follow semver meaningfully"; needs the llama.cpp submodule to build. — [llama-cpp-rs GitHub](https://github.com/utilityai/llama-cpp-rs)
- mistral.rs: MIT; Rust inference engine with Rust crate `mistralrs`; backends CUDA (multi-GPU), Metal, CPU; GGUF 2–8-bit plus in-situ quantization of Hugging Face models; integrated tool calling with grammar enforcement; MCP client (process, HTTP, WebSocket); built-in web search integration; OpenAI-compatible `/v1` server and Anthropic-compatible `/v1/messages`; latest release v0.9.5; 45+ architectures including Gemma 4 and Qwen3. — [mistral.rs GitHub](https://github.com/EricLBuehler/mistral.rs)
- Candle (Hugging Face) is described in 2026 as a multi-backend pure-Rust ML framework supporting quantized models derived from llama.cpp techniques (single blog source). — [dasroot.net, Jan 2026](https://dasroot.net/posts/2026/01/building-llm-applications-rust-candle-llm-crates/)

**Open small models (sizes, licences)**
- Gemma 4: Apache-2.0; E4B is a dense multimodal model with 4.5B effective parameters (8B including embeddings), 128K context, text/image/audio input, function calling, configurable thinking; Google publishes official Q4_0 GGUF checkpoints for E2B, E4B, 12B, 26B-A4B and 31B. — [Hugging Face: google/Gemma-4-E4B](https://huggingface.co/google/Gemma-4-E4B); [Google AI: Gemma docs](https://ai.google.dev/gemma/docs/core); [Google LiteRT-LM: Gemma 4](https://developers.google.com/edge/litert-lm/models/gemma-4)
- Ollama download sizes and licences (Pinggy guide, 15 Sep 2026): Qwen3.5-4B 3.4 GB; Qwen3.5-9B Q4_K_M 6.6 GB (Apache 2.0, released 2 Mar 2026, 262K context); Gemma 4 E2B QAT 4.3 GB; Gemma 4 E4B QAT 6.1 GB; Phi-4-mini 3.8B 2.5 GB (MIT, 128K context, text-only); Granite 4.1 3B 2.1 GB; Ministral 3 3B 3.0 GB, 8B 6.0 GB (Apache 2.0); Nemotron 3 Nano 4B 2.8 GB (NVIDIA Open Model License). Does not fit 8 GB: gpt-oss:20b (14 GB), Gemma 4 26B-A4B (16 GB). — [Pinggy blog](https://pinggy.io/blog/small_llms_that_fit_in_8gb_memory/)

**Speed (all community/self-published; treat as anecdotal)**
- RTX 3070 8 GB, llama.cpp, Qwen3.5-9B Q4_K_M: 55–58 tok/s at 4K–32K context, ~7 GB peak VRAM (third-party benchmark relayed by Pinggy). — [Pinggy blog](https://pinggy.io/blog/small_llms_that_fit_in_8gb_memory/)
- MacBook Pro M4 Pro 24 GB (3 Apr 2026): Gemma 4 E2B 95 tok/s (Ollama) / 81 (MLX), 3.6–4 GB; E4B 57 tok/s (Ollama) / 49 (MLX), 5.5–5.6 GB; 26B-A4B ~2 tok/s (swapping). E4B passed 5/5 small coding tasks, E2B 4/5. — [dev.to (akartit)](https://dev.to/akartit/i-tested-every-gemma-4-model-locally-on-my-macbook-what-actually-works-3g2o)
- Base M4 16 GB, Ollama, Gemma 4 E4B Q8: 20–26 tok/s (community sweep, April 2026); M3 Ultra, 26B-A4B 4-bit: Rapid-MLX 85 tok/s with 0.26 s TTFT, Ollama 75 tok/s with 0.08 s TTFT. The article itself warns that circulating M4 Max claims are unverified community reports. — [Markaicode, updated 11 Jul 2026](https://markaicode.com/benchmarks/hugging-face-gemma-4-m4-max-throughput-benchmark/)
- Base M4 16 GB, oMLX community run, Qwen3.5-4B at 4K context: 36.6 tok/s generation, 397 tok/s prompt processing (exact page not opened; figure from search summary). — [oMLX community benchmarks](https://omlx.ai/benchmarks/4w7e2qv9)

**Faithfulness of small models when summarising supplied text (Vectara HHEM-2.3 leaderboard, updated 30 Nov 2026)**
- Hallucination rates: openai/gpt-5.4-nano 3.1 %; gemini-2.5-flash-lite 3.3 %; microsoft/Phi-4 (14B) 3.7 %; gemma-3-12b 4.4 %; qwen3-8b 4.8 %; qwen3-4b 5.7 %; gemma-3-4b 6.4 %; gemma-4-26b-a4b 5.2 %; gemma-4-31b 7.4 %; gemini-3.1-flash-lite-preview 8.2 %; claude-haiku-4-5 9.8 %; qwen3.5-27b 12.1 %; qwen3.8-flash 13.3 %; **Phi-4-mini-instruct 23.5 %**; **ministral-3-3b 24.2 %** (worst in table). Best overall 1.8 %. — [Vectara hallucination leaderboard README](https://raw.githubusercontent.com/vectara/hallucination-leaderboard/main/README.md)

**Apple (macOS/iOS only)**
- Foundation Models framework shipped with iOS/iPadOS/macOS 26: on-device, offline, inference free of cost. — [Apple Newsroom, Sep 2025](https://www.apple.com/newsroom/2025/09/apples-foundation-models-framework-unlocks-new-intelligent-app-experiences/)
- WWDC26: the on-device model was "rebuilt from the ground up" with better logic and tool calling and now accepts images; since 26.4 there are APIs for `contextSize` (the session's example prints 8192) and `tokenCount`; a new `PrivateCloudComputeLanguageModel` offers a 32,000-token context and reasoning levels, with no API keys/accounts, no prompt storage, no cloud API cost for developers with fewer than 2 million first-time downloads, and per-user daily limits (higher for iCloud+), behind an entitlement. A `LanguageModel` protocol lets other models back a session (open-sourced `CoreAILanguageModel` and `MLXLanguageModel`; Anthropic and Google publish Swift packages, billed per token with the developer's own auth). New system tools include a Spotlight-powered search tool for fully local RAG. macOS 27 adds an `fm` CLI (`fm chat`, pipeable); there is a Python SDK; the core framework is open-sourced and runs wherever Swift runs including Linux, and a utilities package adds a Chat-Completions-style server model. No web search/grounding capability was described. — [WWDC26 session 241](https://developer.apple.com/videos/play/wwdc2026/241/)

**Microsoft (Windows only)**
- Phi Silica is being replaced by Aion Instruct: Insider rollout from late Nov/Dec 2026, retail rollout January 2027 at which point Phi Silica is removed; behaviour and output strings differ, so apps must re-validate. — [Microsoft Learn: Phi Silica](https://learn.microsoft.com/en-us/windows/ai/apis/phi-silica); [Foundry on Windows blog, 13 Nov 2026](https://devblogs.microsoft.com/foundry-on-windows/aion-instruct-local-ai-windows-gpu/)
- From Windows App SDK 2.6.4 no Limited Access Feature token is needed, but package identity, the `systemAIModels` capability, supported hardware, model availability and the user's Windows AI settings are still required. Hardware: NPU on Copilot+ PCs (model preinstalled), or GPU — NVIDIA RTX 30-series+ / AMD RX 9060+ with 6+ GB VRAM — where the model is a several-GB on-demand download through Windows Update, currently requiring Developer Mode, an Insider Experimental build and an experimental SDK. Not available in China. Docs show C# and C++/WinRT only. Text skills: summarize, rewrite, text-to-table. Since October 2026 some Windows AI text APIs add an invisible AI-generated watermark. Recommended UX: check `GetReadyState`, show a consent dialog before `EnsureReadyAsync`, show progress, call it "language model" in UI. — [Microsoft Learn: Phi Silica](https://learn.microsoft.com/en-us/windows/ai/apis/phi-silica)
- Windows AI APIs need package identity at runtime; self-contained apps cannot run from Downloads or anywhere under C:\Users. — [Microsoft Learn: Windows AI API troubleshooting](https://learn.microsoft.com/en-us/windows/ai/apis/troubleshooting)
- Edge's Prompt API defaults to Phi-4-mini and from Edge 150.0.4070 can use the prerelease Aion-1.0-Instruct, with a first-use model download. — [Microsoft Learn: Edge Prompt API](https://learn.microsoft.com/en-us/microsoft-edge/web-platform/prompt-api)

**Chrome built-in Gemini Nano**
- Prompt API available in Chrome 148 desktop (Windows, macOS, Linux, Chromebook Plus); needs ≥ 22 GB free on the profile volume (model removed if free space falls below 10 GB), > 4 GB VRAM or 16 GB RAM with 4+ cores, and an unmetered connection for the download. — [Chrome for Developers: Prompt API](https://developer.chrome.com/docs/ai/prompt-api)

### Inferences
- Chrome's and Edge's Prompt APIs are web-platform APIs inside the browser; a native Rust launcher cannot call them (except from an embedded Chromium/WebView2 that exposes them, which a wry/Tauri WebView does not guarantee). Treat them as irrelevant for a native app.
- Practical local tiers for a launcher:
  1. Zero-download OS model where present — macOS 26+ Apple Intelligence Macs via a small Swift shim (swift-bridge / a helper binary; on macOS 27 even shelling out to `fm` or the utilities package's local server is plausible), Windows Copilot+/RTX via a packaged (MSIX or sparse-package identity) helper calling the WinRT `LanguageModel`. Both have small context (8k-class on Apple) so they suit summarising 2–3 retrieved snippets, not long pages. Linux has no OS model.
  2. "Bring your local server": detect Ollama / LM Studio / llama-server on localhost and speak the OpenAI-compatible API (zero packaging burden; this is Raycast's approach).
  3. Embedded runtime with managed download: llama-cpp-2 (widest hardware coverage via llama.cpp back-ends, but C++ build complexity and unstable API) or mistral.rs (Rust-native, built-in tool calling/MCP/web search, CUDA + Metal + CPU only — no documented Vulkan/DirectML path for AMD/Intel GPUs on Windows/Linux).
- Model choice for grounded short answers: prefer models with low measured summarisation hallucination at small size — Qwen3-4B/8B (5.7 %/4.8 %) or Gemma-3/4 class — over Phi-4-mini (23.5 %) and Ministral 3B (24.2 %), despite the latter's smaller footprints. Note the leaderboard lists Qwen3 (not 3.5) small variants and no Gemma 4 E2B/E4B entries, so the newest edge models are unmeasured there.
- Latency arithmetic: a 120-word answer ≈ 160 tokens ≈ 3–8 s at 20–57 tok/s on M4-class laptops, plus prompt processing of ~2k retrieved tokens (~5 s at 397 tok/s on a base M4) and cold model load (several seconds for a 3–6 GB file). Keep the model warm for a few minutes after first use, cap retrieved context at ~1.5–2k tokens, and stream.
- Download UX (following Microsoft's own guidance): explicit consent with size shown, resumable background download with progress, checksum verification, storage outside roaming profile, one-click removal, and a hardware check that refuses models that will swap (the 26B-on-24 GB result shows the failure mode: ~2 tok/s).

### Gaps
- No trustworthy numbers found for CPU-only laptops, mid-range AMD GPUs, or Copilot+ NPU token rates; no RTX 4060 figures for 4B-class models. All speed data above is self-published.
- Not researched this session: burn, ONNX Runtime GenAI, mlx-rs, wgpu/WebGPU runtimes, Ollama/LM Studio API details and licences, SmolLM3, LFM2/LFM3, Llama 3.2/4 small variants, Mistral Small licences. Aion Instruct's parameter count, download size and memory footprint are not published in the sources found.
- Apple's exact device/OS/language/region availability matrix for the on-device model and the PCC entitlement terms and quota numbers were not retrievable (developer documentation page rendered without content).
- Hallucination rates of small models answering *without* retrieval (closed-book health questions) were not found; the Vectara figures measure faithfulness to supplied text only.

---

## B3. Answer quality and safety for an "AI Overview"-style feature

### Takeaway
The best-documented failure mode is confident, context-free health information: Google had to pull AI Overviews for liver-test queries in January 2026 after experts called them dangerous. A launcher should ground every answer in retrieved sources with inline citations, treat retrieved pages as untrusted input, and apply stricter rules (authoritative domains, no numeric clinical thresholds without context, visible "not medical advice", or decline) to health/legal/financial queries.

### Cited Findings
- January 2026: after a Guardian investigation, Google removed AI Overviews for "what is the normal range for liver blood tests" and "…liver function tests"; the summaries gave numeric ranges with little context and no adjustment for nationality, sex, ethnicity or age, which experts said could lead people with serious liver disease to believe they were healthy. Reworded queries ("lft reference range") still produced summaries; Overviews remained for cancer and mental-health topics. — [TechCrunch, 11 Jan 2026](https://techcrunch.com/2026/01/11/google-removes-ai-overviews-for-certain-medical-queries); [TechSpot](https://www.techspot.com/news/110883-google-removes-ai-overviews-medical-searches-after-experts.html?rand=98523); [Irish Examiner](https://www.irishexaminer.com/news/arid-41773547.html?type=ampO)
- Other flagged examples: an Overview wrongly stating a pap test screens for vaginal cancer; pancreatic-cancer dietary advice that experts said could cause malnutrition. Google responded that the summaries linked to reputable sources and advised when to seek expert advice. — [Tom's Guide](https://www.tomsguide.com/ai/google-pulls-ai-overviews-on-some-health-queries-after-claims-they-mislead-users); [eWEEK](https://www.eweek.com/news/google-ai-health-misinformation/)
- Faithfulness varies by an order of magnitude even with the source text supplied: 1.8 % (best) to 24.2 % (worst) hallucination on the Vectara summarisation benchmark; several popular small/cheap models are in the 8–13 % range. — [Vectara hallucination leaderboard README](https://raw.githubusercontent.com/vectara/hallucination-leaderboard/main/README.md)
- OWASP LLM01 (prompt injection): indirect injection occurs when the model ingests external content (web pages, files) containing instructions; example scenarios include a summarised web page whose hidden instructions make the model insert an image link that exfiltrates the conversation, and a poisoned document in a RAG store skewing answers. Mitigations: constrain behaviour in the system prompt; define and deterministically validate output formats; input/output filtering and the RAG triad (context relevance, groundedness, answer relevance); least privilege with app-side tokens; human approval for high-risk actions; segregate and label untrusted content; adversarial testing. — [OWASP GenAI: LLM01 Prompt Injection](https://genai.owasp.org/llmrisk/llm01-prompt-injection/)
- Provider-side levers: Anthropic's web search supports `allowed_domains` / `blocked_domains` and always returns per-claim citations with `cited_text`; Gemini returns `url_citation` spans mapping text ranges to sources. — [Claude web search tool docs](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool); [Gemini grounding docs](https://aistudio.google.com/docs/google-search)
- Apple ships an Evaluations framework for measuring the quality and statistical impact of prompt/feature changes, on the grounds that language models are non-deterministic. — [WWDC26 session 241](https://developer.apple.com/videos/play/wwdc2026/241/)
- Microsoft's Windows AI APIs include configurable content-moderation severity levels on prompts and responses. — [Microsoft Learn: Phi Silica](https://learn.microsoft.com/en-us/windows/ai/apis/phi-silica)

### Inferences (proposed design)
- Pipeline: classify query risk (general / YMYL-health / YMYL-finance-legal / unsafe) → retrieve → show the source list first (within ~300–500 ms) → stream a 60–120-word summary with numbered inline citations → every sentence must carry at least one citation or be dropped by a deterministic post-check; if retrieval returns nothing usable, say so rather than answer from parametric memory.
- For a prompt like "How can I maintain weight": restrict or boost authoritative domains (government health agencies, WHO, major medical centres) via `allowed_domains`-style filters; give general, widely agreed guidance only; never output personalised thresholds (calorie targets, lab ranges, dosages) without the qualifying context from the source; append a short "general information, not medical advice" line and a link to the top authoritative source; decline or defer to a professional for symptoms, medication, pregnancy, eating-disorder signals, self-harm.
- Local small models should not answer YMYL questions closed-book; either require retrieval or show only source links. The Google liver-test episode shows that being "linked to reputable sources" is not sufficient if the summary strips the qualifiers.
- Prompt-injection hardening specific to a launcher: the summariser gets no tools and no access to clipboard, files or history; retrieved text is wrapped as data and truncated; rendered output is plain text/limited Markdown with no remote images, no auto-opened links, and URLs shown only from the retrieved set (blocks the exfiltration-via-image-URL scenario); cap output length.
- Evaluation: a fixed query set (general, YMYL, adversarial pages with injected instructions, unanswerable questions) scored on citation precision (does the cited passage support the sentence), groundedness (HHEM-style judge), refusal correctness, and latency; re-run on every model/prompt change.

### Gaps
- No peer-reviewed accuracy study of AI Overviews or of Perplexity-style answer engines was retrieved; 2024 incidents (e.g. the widely reported "glue on pizza" answer) were not re-verified this session and are omitted from findings.
- No sourced closed-book hallucination rates for small local models on health questions.
- OpenAI/Perplexity citation-display obligations and Google's exact Search Suggestions display terms were not read.

---

## B4. UX patterns: deciding "question for AI" vs file/app search, streaming, hand-off

### Takeaway
Products converge on an explicit, zero-latency trigger from the main search box (Raycast "Quick AI" for one-off questions) with continuation into a full chat surface, rather than silently classifying and sending every keystroke; sources retrieved this session document the feature set but not the fine interaction details.

### Cited Findings
- Raycast AI surfaces: Quick AI ("a one-off question from Root Search"), AI Chat, AI Commands (saved prompts as one-press commands), AI Extensions (talk to extensions), MCP server connections, Local Models; providers for BYOK are Anthropic, Google, OpenAI, OpenRouter plus OpenAI-compatible custom providers; available on Mac, Windows and iOS; AI is a Pro feature. — [Raycast manual: AI](https://manual.raycast.com/ai.md)
- A connected Claude or ChatGPT subscription works in AI Chat, Quick AI and AI Commands. — [Raycast blog](https://www.raycast.com/blog/changing-how-raycast-ai-is-priced)
- In Raycast v2 (the cross-platform rewrite), Custom Providers, Local Models and BYOK require a Pro subscription; v1 keeps them as before. — [Raycast v2.2 changelog, 8 Sep 2026](https://www.raycast.com/changelog/macos-beta/2-2); [Raycast manual: BYOAI](https://manual.raycast.com/ai/byoai.md)
- Spotlight in macOS 26 emphasises actions and Quick Keys and "deeper integration with Shortcuts and Apple Intelligence"; no ChatGPT-in-Spotlight behaviour was documented in the sources found. — [MacRumors](https://www.macrumors.com/2025/06/09/apple-supercharges-spotlight-in-macos-tahoe-with-quick-keys-and-more/)
- Anthropic's streaming format exposes distinct phases a UI can render: decision text → search query → (pause) → results list → cited answer text. — [Claude web search tool docs](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool)
- PowerToys separates explicit web search (`??` prefix) from local results. — [Microsoft Learn: PowerToys Run](https://learn.microsoft.com/en-us/windows/powertoys/run)

### Inferences (proposed design)
- Never send keystrokes to a server. Always render a local, zero-cost "Ask AI: <query>" fallback row; activate with Tab (or Enter when it is the top row). Promote that row to the top using a purely local heuristic: starts with an interrogative or modal ("how", "what", "why", "can", "should", "is", "does"), ends with "?", or has ≥ 4 words with no strong file/app match. A tiny local classifier (logistic regression over n-grams, or a ~20–50 MB embedding model) is an optional refinement; the row costs nothing until pressed, so false positives are cheap and false negatives are covered by the always-present fallback row.
- On activation: expand the launcher window into an answer pane; show "Searching…" plus source chips as soon as retrieval returns; stream text at word granularity with throttled re-layout (~30 fps); Esc cancels the request (and billing); Enter on a follow-up continues the same thread; a "Continue in chat" action hands the transcript to the full chat window or to the user's preferred external app.
- Label the model/route in the pane ("Local · Gemma 4 E4B" vs "Cloud · Claude Haiku 5.5 + web") so the user always knows whether the query left the device.

### Gaps
- Not verified this session: Raycast Quick AI's exact trigger key and web-search/citation behaviour; Alfred's ChatGPT workflow; Windows Copilot / Click to Do; PowerToys Advanced Paste (AI paste); ChatGPT/Claude/Perplexity desktop quick-entry overlays; Arc/Dia and Brave Leo presentation. From prior knowledge only (unverified): Raycast triggers Quick AI with Tab from root search; ChatGPT desktop uses Option+Space and Claude desktop a double-tap/Option-based quick entry.
- No sourced data on how accurate tiny local intent classifiers are for launcher queries.

---

## B5. AI beyond Q&A: tool-calling over the local index, actions on text/files, MCP, Rust crates

### Takeaway
The plumbing exists in Rust: an official MCP SDK (`rmcp`, 3.x), multi-provider client crates (genai, rig) and local runtimes with tool calling. Apple's own direction (a Spotlight-powered search tool for local RAG inside Foundation Models) validates "natural-language file search via tool calling over the OS index" as the flagship beyond-Q&A feature.

### Cited Findings
- `rmcp` is the official Rust SDK for the Model Context Protocol; latest version seen 3.10.0; the 3.x README targets spec revision 2026-07-28; features include stdio transport, streamable-HTTP client and server, enterprise-managed auth; there is a 1.x → 3.x migration guide. — [rmcp on docs.rs](https://docs.rs/crate/rmcp/3.10.0)
- `rig-core` (latest 0.42.0) describes itself as an opinionated library for building LLM-powered applications with many providers. — [rig-core on docs.rs](https://docs.rs/crate/rig-core)
- `genai` (0.7.x) is a single ergonomic API over multiple providers' native protocols; its README says it prioritises ergonomics and commonality over depth and points to async-openai / ollama-rs for complete single-provider clients. — [genai on docs.rs](https://docs.rs/crate/genai/0.7.1)
- mistral.rs includes tool calling with grammar enforcement, a server-side agentic loop and an MCP client. — [mistral.rs GitHub](https://github.com/EricLBuehler/mistral.rs)
- Apple Foundation Models (WWDC26): `Tool` protocol with typed arguments, built-in OCR and barcode tools, and a Spotlight-powered search tool enabling fully local RAG; "Dynamic Profiles" switch instructions/tools/model while keeping the transcript. — [WWDC26 session 241](https://developer.apple.com/videos/play/wwdc2026/241/)
- Windows text skills available on-device: Summarize, Rewrite (with tone), Text-to-table. — [Microsoft Learn: Phi Silica](https://learn.microsoft.com/en-us/windows/ai/apis/phi-silica)
- Raycast exposes AI Commands, AI Extensions and MCP server connections as launcher features. — [Raycast manual: AI](https://manual.raycast.com/ai.md)
- Anthropic has no official Rust SDK in its documented SDK list (C#, Go, Java, PHP, Python, Ruby, TypeScript are shown in docs examples), so Rust apps call the HTTP API directly or via community crates. — [Claude web search tool docs (code tabs)](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool)

### Inferences
- Natural-language file search ("the pdf I downloaded last week about taxes"): expose one strict-schema tool `search_files{query, kind, extension, modified_after, modified_before, folder, sort}` executed by the launcher against its own index; the model only translates language → filter (one short structured-output call, cheap enough for the smallest cloud model or a 4B local model with grammar-constrained decoding); results are rendered by the normal result list, so nothing hallucinated is ever shown as a file. Only file names/metadata the user already sees are involved; file contents are sent only on an explicit "Summarise this file" action.
- Selected-text actions (rewrite, translate, summarise, fix grammar) are the best fit for OS-provided or small local models: short context, no retrieval, low hallucination risk, privacy-sensitive input.
- Settings/command mapping ("turn on dark mode") is a classification problem over a fixed command catalogue — embeddings + nearest-neighbour locally, no LLM required.
- MCP client support via `rmcp` lets extensions be ordinary MCP servers (stdio for local, streamable HTTP for remote); require per-server consent and per-tool confirmation for anything with side effects (OWASP least-privilege / human-approval guidance).
- Crate strategy: thin own trait over `reqwest` + SSE for the two or three providers that matter, or `genai` for breadth; avoid coupling the app to a framework-style crate whose API is still pre-1.0 (rig 0.42, genai 0.7, llama-cpp-2 "no meaningful semver").

### Gaps
- Not verified this session: async-openai, llm-chain, swiftide, kalosm, community Anthropic Rust crates (status/maintenance); an unreliable blog states rustformers/llm was archived in 2025.
- rmcp's MCP conformance tier (a third-party index says "Tier 3") is unverified against an official MCP source.

---

## B6. Privacy and compliance

### Takeaway
Cloud answers mean the query (and anything attached) is retained by the provider for around 30 days by default unless a zero-data-retention agreement applies, and ZDR has model- and tool-specific exclusions; EU AI Act Article 50 transparency duties have applied since 2 August 2026, so AI answers must be clearly identified as AI-generated. Local-first is the only route that needs no disclosure beyond the model download.

### Cited Findings
- Anthropic API default: inputs and outputs deleted from the backend within 30 days, with exceptions; for ZDR customers as of 9 June 2026 Anthropic requires limited retention and review for certain covered models (Mythos 5 / Fable 5 class) as part of safety work. — [The Register](https://www.theregister.com/a/5290609)
- Anthropic web search is ZDR-eligible except on Covered Models; `web_search_20260209` and later are not eligible for Legacy ZDR/HIPAA by default because of dynamic filtering unless `allowed_callers: ["direct"]` is set. — [Claude web search tool docs](https://platform.claude.com/docs/en/agents-and-tools/tool-use/web-search-tool)
- OpenAI: Zero Data Retention for eligible API customers means prompts and responses are not retained after the request is processed. — [OpenAI: Our commitment to zero data retention](https://openai.com/index/our-commitment-to-zero-data-retention)
- Aggregators' ZDR enforcement covers inference routing only and does not extend to tools such as web search. — [OpenRouter ZDR docs](https://openrouter.ai/docs/features/zdr)
- Google (unconfirmed by a Google source): paid Gemini Developer API retains data 55 days by default (configurable to 7/14/28). — [Proton blog](https://proton.me/business/blog/what-zero-retention-data-means)
- Brave Search API: "architectural" zero data retention; queries never shared or trained on; Enterprise adds full-funnel ZDR. — [Brave Search API](https://brave.com/search/api/)
- Apple Private Cloud Compute model: no prompts stored, independently verifiable; on-device model works offline. — [WWDC26 session 241](https://developer.apple.com/videos/play/wwdc2026/241/); [Apple Newsroom](https://www.apple.com/newsroom/2025/09/apples-foundation-models-framework-unlocks-new-intelligent-app-experiences/)
- Raycast local models: prompts stay on the machine. — [Raycast manual: BYOAI](https://manual.raycast.com/ai/byoai.md)
- Spotlight's clipboard history is off by default because it can store personal information. — [MacRumors](https://www.macrumors.com/2025/11/04/more-spotlight-clipboard-settings-macos-26-1/)
- EU AI Act Article 50 transparency obligations became applicable on 2 August 2026; the Digital Omnibus (adopted 29 June 2026) deferred only the Article 50(2) machine-readable marking duty for generative systems already on the market, to 2 December 2026 per most law-firm notes; fines up to €15 million or 3 % of worldwide turnover. — [Morgan Lewis](https://www.morganlewis.com/ru/blogs/sourcingatmorganlewis/2026/08/eu-ai-acts-transparency-rules-what-went-into-effect-on-2-august); [Ropes & Gray](https://www.ropesgray.com/en/insights/viewpoints/2026/08/102nfqm/you-talkin-to-me-operationalising-the-eu-ai-acts-transparency-obligations); [CMS](https://cms.law/en/esp/legal-updates/eu-ai-act-developments-key-political-agreement-on-the-digital-omnibus-on-ai-implementation-timeline-and-transparency-consultation); contradicted on the deferral date (2 December 2027) by [Goodwin](https://www.goodwinlaw.com/en/insights/publications/2026/08/alerts-technology-dpc-eu-ai-act-transparency-obligations-now-in-force)
- Windows AI text APIs embed an invisible AI-generated watermark since October 2026, and Microsoft tells developers they remain responsible for meeting AI-content marking requirements. — [Microsoft Learn: Phi Silica](https://learn.microsoft.com/en-us/windows/ai/apis/phi-silica)

### Inferences
- Minimum disclosures before the first cloud query: which provider(s) receive the query text (LLM vendor and, for DIY RAG, the search API), approximate retention, that queries are not used for training (only if the contract says so), and that location is sent only if the user enables localisation (`user_location`). Offer per-feature toggles and a global "local only" switch.
- Hard rules: nothing is sent while typing; clipboard, selected text, file names and file contents leave the device only on an explicit per-action command; redact obvious secrets (keys, card numbers) client-side before any cloud call; no query logging server-side if the vendor proxies requests (BYOK avoids the vendor ever seeing queries).
- EU AI Act basics for this feature: tell users they are interacting with an AI system (50(1)) — an "AI-generated answer" label plus model/route on every answer pane satisfies the spirit; the 50(2) machine-readable marking duty falls on providers of generative systems, which matters if the launcher ships its own bundled model (the conflicting 2026 vs 2027 date needs checking against the Official Journal).
- Positioning: default to local models and deterministic answers; make cloud an explicit, labelled upgrade. This is both the privacy-safe default and the cost-safe one.

### Gaps
- Google's official retention/ZDR terms for the Gemini API and for Grounding with Google Search were not read; Perplexity, Tavily, Exa and Kagi retention terms not checked.
- The exact legal date for the deferred Article 50(2) obligation is disputed between law-firm sources (2 Dec 2026 vs 2 Dec 2027); not verified against Regulation text.
- No legal analysis was found on whether a launcher that merely relays a third-party model is a "deployer" or "provider" under the AI Act; needs counsel.
