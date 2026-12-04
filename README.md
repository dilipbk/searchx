# searchx

A cross-platform launcher written in Rust. Early stage: the calculator row is the first component.

## Layout

| Path | What it is |
|---|---|
| `crates/calc` | `searchx-calc`: decides whether a query is maths, rewrites it, and evaluates it with [fend-core](https://crates.io/crates/fend-core). |
| `research_notes/` | Research behind the design decisions, plus the calculator engine benchmark harness (a separate Cargo workspace). |

## Calculator row

```bash
cargo test
```

```bash
cargo run -p searchx-calc --example try -- "120 + 15%" "sin(pi/4)^2" "1password" "=3d"
```

- A row is shown only when the query has a number and an operator, function or conversion, and every word is a known maths word. Date and phone shapes (`2024-05`, `555-1234`) are skipped. A leading `=` forces evaluation.
- `120 + 15%` gives 138, not fend's 120.15, and `sin(x)^2` means `(sin(x))^2`.
- The rules and their sources are in `research_notes/Cross platform Rust launcher research/calculator_and_ai_answers_addendum.md`, sections C3, C5 and C8.
