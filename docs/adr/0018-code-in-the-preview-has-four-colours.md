# Code in the Preview has four colours, found by one small scanner

ADR 0012 showed code as plain text, with no syntax colours. The person asked for them, if they cost no speed. So in the **Preview** the comments, strings, numbers and keywords of code are now each drawn in a colour of their own, in a file and in copied code alike.

## How the parts are found

- **One scanner in the core** (`crates/ferrolight-core/src/code.rs`) reads every language, in one pass over the text. It knows how a language writes comments and which words are its own, never its grammar.
- **A file's name says its language,** by about 90 endings and names such as "Makefile". A file whose name does not say it is code, such as a text, Markdown or a log, has no colours: prose holds "for", "if" and apostrophes too.
- **Copied code has no name.** Markup, SQL and Rust are told from how they are written. In any other only what is certain is a comment: `# ` or `//` after a space, so that no address, path or option such as `--` is taken for one.
- **In doubt, it leaves the text as it is.** A quote with no other on its line starts no string. Settings files and style sheets have no keywords but `true`, `null` and the like, as their values are words.
- The scripts and styles in a page are read as what they are.

The core gives each part's place in UTF-16 units, as both systems count text, so the interfaces look nothing up.

## The colours

A muted green for comments, olive (dark appearance: pale yellow) for strings, blue for numbers and violet for keywords (`color.code.*`). Each keeps 4.5:1 over the worst wallpaper, as names do (rule C10), which leaves little room for strong colours in dark appearance. None is near Heat, which text is never drawn in (ADR 0010). Colour is never the only sign of anything (C5): without it the text says the same. Under Increase Contrast or a contrast theme there are none.

## Staying fast

The text is read and scanned off the main thread, so no key waits for it. The largest text the clipboard history keeps, a megabyte, must be scanned in under 50 ms, which the clipboard's speed gate checks; it took 9 on the machine it was written on. Only the parts of the piece being laid out, 2,000 characters, are coloured. The **Preview** may still add at most 2 ms to a key press (ADR 0012), and the Mac's `--measure` and the Windows screenshot run now time nearly a megabyte of code beside as much prose.

## Considered Options

- **A library with a grammar for each language,** such as tree-sitter or syntect: nearer to exact, but a dependency with a grammar to carry for each language, for a glance at a file. Neither was measured. Copied code has no name, so its language would still be a guess.
- **More kinds,** such as types and functions: they need the grammar, and more colours than can be told apart at 4.5:1 over glass.

## Consequences

It is sometimes wrong. A regular expression with a quote in it can colour a few words to its line's end, a Python `//` in copied code reads as a comment, and a language not in the list has no colours. A new language is one line in the list.
