# The core decides; each interface senses and acts

Because every operating system has its own interface (ADR 0003), anything that lives outside the Rust core is written once per operating system. We drew the line by role: the core owns everything that decides what the user sees, and each interface owns only what touches the screen, the keyboard and the operating system's own services. The core is a library loaded inside the app and called through a small, fixed set of C-compatible functions, so Swift and C# use the same boundary and nothing extra has to be started or kept alive.

- **Rust core:** the file index and keeping it current, Tiers and ranking, Picks, Frecency, Affinity, Query History, Completion, Scopes, Instant Answers, and the stored clipboard history.
- **Native interface:** the window, the hotkey, reading the clipboard and pasting, listing installed apps with their icons and localised names, opening Items, drawing the **Preview** and asking the system for its pictures (ADR 0012), and permission prompts.

## Considered Options

- **Everything operating-system-specific in Rust**, leaving the interface as drawing only: one language, but app listing, icons, the pasteboard and the hotkey are short and well documented in each system's own language and awkward to reach from Rust.
- **The core as a separate background process**: isolates crashes and could serve other front ends, at the cost of a process to launch and supervise and a slower call per keystroke. The opt-in whole-disk helper (ADR 0001) is the only separate process.

## Consequences

When Windows is added, the window, hotkey, clipboard hook and app listing are rewritten in C#, and nothing about indexing or ranking is. An interface must never rank, filter or remember anything itself; if it needs to, the core's boundary is missing a function.
