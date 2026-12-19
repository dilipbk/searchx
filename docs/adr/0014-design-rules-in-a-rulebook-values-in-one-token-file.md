# Design rules in a rulebook, their values in one token file

Ferrolight's interface had decisions (ADRs 0009, 0010, 0012, 0013) but no rules for the many small choices between them, and no single place for its numbers. Each interface wrote its own: the Mac used fourteen different spacings and ten type sizes, Windows six type sizes of its own, and colours such as Heat's tints were copied by hand into Swift, XAML and `brand/tools/flick.py`. Values drifted (the typed text and the names under it start 2 px apart on the Mac; the drop is not concentric with the Panel), and nothing said which value was right.

So the interface now has a rulebook and a token file:

- **`docs/design/RULEBOOK.md`** holds the rules: what Ferrolight stands for, its principles, the laws and calculations behind them, how each piece of the **Panel** is built, its states, keys, words, accessibility and motion, and how each rule is checked. Every rule has an ID, such as S1 for concentric corners. A pull request that changes an interface names the rules it touches. The research behind the rules is in `docs/research/notes/ux_psychology_and_laws.md`, `design_systems_and_tokens.md` and `launcher_ux_patterns.md`.
- **`brand/tokens/ferrolight.tokens.json`** holds every value: colours with their light, dark and contrast forms, the grid and its spaces, the **Panel**'s sizes, corner radii, type sizes, opacities, motion and the time budgets. It is written in the Design Tokens Community Group format (2025.10), so any tool that reads the standard can read it. Values that differ by operating system sit under `macos` and `windows`.
- **`brand/tools/tokens.py`** checks the tokens against every rule that can be computed (the 4 px grid, concentric and capsule corners, one text column, the type ramps, contrast over the **Panel**'s glass at its worst, the order of the time budgets) and writes `docs/design/tokens.md`, the readable reference. It is run by hand whenever a token changes, and exits with an error when a rule breaks. CI does not run it: the owner verifies its output and the reference in review.

An interface takes its values from the tokens. Next, `tokens.py` writes them as Swift for the Mac and as C# and XAML resources for Windows, the way `flick.py` writes Flick, and each interface replaces its literals with them, fixing the drift the rulebook's audit lists. Until then, a change to a value is made in the token file and in the interface in the same pull request.

## Considered Options

- **Rules only, values left in each interface:** the cheapest, but nothing would stop the two interfaces drifting apart again, and a rule such as "concentric corners" could not be checked.
- **Style Dictionary or another token build tool:** it reads the same format and writes many platforms, but as of version 5.8.1 it does not yet read all of the 2025.10 format and has no C# or XAML output, so Windows would need a format written for it anyway; and it is a Node toolchain to install and keep current for one file and two outputs (`docs/research/notes/design_systems_and_tokens.md` §1). A short script in `brand/tools`, like the two already there, does it with nothing beyond Python.
- **Tokens kept in a design tool,** such as Figma variables: the agent cannot run one, and the values would live outside the repository.
- **Hand-written Swift and XAML constants as the source:** each platform would still hold its own copy, and the shared rules would have no one place to be checked.

## Consequences

Each value has one home and each rule a check where it can have one; the rest are checked by the screenshots each interface already renders on GitHub Actions, reviewed against the rulebook. The rulebook proposes changes to today's look, such as the Mac **Panel**'s corners from 26 to 28 px and the drop's from 16 to 20 px so that they are concentric, the drop's edge at full Heat so that the selection keeps 3:1, and Fluent 2's own type sizes and radii on Windows; ADR 0010 is amended by these values once the owner accepts them. Changing a rule means editing the rulebook in a pull request; a rule that is hard to reverse also gets an ADR.
