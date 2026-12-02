# searchx

A keyboard-first launcher for macOS, Windows and Linux, written in Rust. Platform order: macOS, then Windows, then Linux.

## Read first

- `CONTEXT.md`: the glossary. Use these terms exactly, in code, tests, commits and conversation.
- `docs/FEATURES.md`: every feature, grouped into v1, Next and Later.
- `docs/adr/`: decisions that are hard to reverse, and why they were made.
- `docs/research/`: the research report behind the design, with its source notes.

## Working process

- Code is built test-first on a branch. Nothing is opened for review until GitHub Actions is green on macOS, Windows and Linux.
- The agent verifies its own work with automated tests before asking for review. The project owner reviews and merges pull requests.
- Design-session documents (glossary, backlog, ADRs) are committed straight to `main`.
- Dual-licensed MIT OR Apache-2.0. No GPL, LGPL-incompatible or AGPL dependencies: check a dependency's licence before adding it.
- No telemetry and no account. The only network request allowed in v1 is the daily download of public exchange rates.
