# searchx

A cross-platform launcher written in Rust. Early stage: the calculator row is the first component.

## Layout

| Path | What it is |
|---|---|
| `crates/calc` | `searchx-calc`: decides whether a query is maths, rewrites it, and evaluates it with [fend-core](https://crates.io/crates/fend-core). No network access. |
| `crates/rates` | `searchx-rates`: ECB exchange rates — parsing, an on-disk cache, a refresh policy and (with the default `fetch` feature) the HTTP download. |
| `research_notes/` | Research behind the design decisions, plus the calculator engine benchmark harness (a separate Cargo workspace). |

## Calculator row

```bash
cargo test
```

```bash
cargo run -p searchx-calc --example try -- "120 + 15%" "sin(pi/4)^2" "1password" "=3d"
```

```bash
cargo run -p searchx-calc --example try -- --rates "100 EUR to USD" "£10 to $"
```

- A row is shown only when the query has a number and an operator, function or conversion, and every word is a known maths word. Date and phone shapes (`2024-05`, `555-1234`) are skipped. A leading `=` forces evaluation.
- `120 + 15%` gives 138, not fend's 120.15, and `sin(x)^2` means `(sin(x))^2`.
- Each query gets 100 ms by default (`DEFAULT_TIME_LIMIT`); pass a `Deadline` to `evaluate_with_interrupt` to cancel sooner, e.g. on the next keystroke.
- Currency conversion uses the European Central Bank's daily reference rates. The launcher refreshes them on a background thread (`searchx_rates::refresh`, at most every six hours, falling back to the cached copy when offline) and hands them to the calculator through `SharedRates`; evaluation never touches the network. **A row that used rates carries `rates.attribution` ("Calculated from European Central Bank reference rates of …"), and the UI must show it**: the ECB's terms require citing it as the source and marking derived figures.
- The rules and their sources are in `research_notes/Cross platform Rust launcher research/calculator_and_ai_answers_addendum.md`, sections C3, C5 and C8.
