# Ferrolight

The product is called Ferrolight. Its permanent app identifier is `io.github.dilipbk.ferrolight`. The repository may still be named `dilipbk/searchx`; the owner intends to rename it to `ferrolight`.

A keyboard-first launcher for macOS, Windows and Linux. One Rust core holds the index, ranking, memory and answers; each operating system has its own native interface over it. Platform order: macOS, then Windows, then Linux.

## Read first

- `CONTEXT.md`: the glossary. Use these terms exactly, in code, tests, commits and conversation.
- `docs/FEATURES.md`: every feature, grouped into v1, Next and Later.
- `docs/adr/`: decisions that are hard to reverse, and why they were made.
- `docs/design/RULEBOOK.md`: the interface's rules, with their values in `brand/tokens/ferrolight.tokens.json` (ADR 0014). An interface change names the rules it touches and takes its values from the tokens.
- `docs/research/`: the research report behind the design, with its source notes. `docs/research/notes/bench/` is a standalone calculator-engine benchmark, not part of the product.

## Working process

- Code is built test-first on a branch. Its pull request is opened as soon as the branch is pushed, without waiting for GitHub Actions. The agent then follows the run, fixes what fails, and says in the pull request what passed on macOS, Windows and Linux.
- The agent verifies its own work with automated tests before asking for review. The project owner reviews and merges pull requests.
- The agent cannot run the macOS or Windows interface. Every interface change is checked on GitHub Actions by building it, running its tests and rendering a screenshot of each screen state, which the agent opens and inspects, saying in the pull request what it saw.
- The core decides and each interface only senses and acts (ADR 0004): an interface never ranks, filters or remembers anything itself.
- Each piece of v1 is a GitHub Issue on `dilipbk/searchx`, closed by its pull request.
- Speed is a merge gate: the search core must answer a Query over one million file names in under 10 ms.
- Design-session documents (glossary, backlog, ADRs) go to `main` through a pull request of their own, as `main` accepts nothing else.
- Commits are authored as the project owner, with the agent as co-author. Before the first commit in a fresh clone, run `git config author.name dilipbk` and `git config author.email 56245314+dilipbk@users.noreply.github.com`, and keep the `Co-Authored-By` line the session provides. Leave the committer identity and commit signing as the session sets them.
- Dual-licensed MIT OR Apache-2.0. No GPL or AGPL dependencies: check a dependency's licence before adding it.
- Instant Answers are built on `fend-core` behind one internal boundary, with our own rewrite step in front for what it gets wrong or lacks ("120 + 15%", natural-language phrases).
- This design covers v1 only. Each Next feature (file preview, AI Answers, the Windows interface) gets its own design session right before it is built.
- No telemetry and no account. Only two network requests are allowed in v1: the daily download of public exchange rates, and the check for a newer release on GitHub Releases, made only when the person chooses "Check for updates" (ADR 0006).
