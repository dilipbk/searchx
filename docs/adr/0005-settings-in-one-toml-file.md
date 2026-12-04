# Settings live in one TOML file the core owns

All of Ferrolight's settings are kept in one plain-text file, `settings.toml`, in the app's data folder, so a person can read it, edit it in any text editor, and copy it to another machine. The core reads and writes it (ADR 0004): the settings window asks the core for each setting's value and asks it to change one, and never writes the file itself. Changing a setting edits only that line, so comments, blank lines, the order of settings and lines Ferrolight does not know are all kept as the person left them.

- **Missing file:** every setting has its default, and a commented file listing every setting is written so there is something to open and edit.
- **One wrong value:** that setting falls back to its default and the problem is reported with its line number; every other setting still applies.
- **A file that is not TOML at all:** every setting has its default, the problem is reported, and the file is never written over. The settings window offers to reset it, which keeps the old file beside it as `settings.toml.old`.
- **A setting Ferrolight does not know:** it is kept and reported, so a typo is noticed and a newer version's setting survives being opened by an older one.

## Considered Options

- **The operating system's own store** (UserDefaults on macOS, the registry on Windows): no parsing to write, but hard to read, edit or copy, and different on each operating system.
- **JSON:** no comments, and one missing comma makes the whole file unreadable to a person editing it by hand.
- **TOML with a serialiser that rewrites the whole file:** simplest to write, but every change would throw away the person's comments and layout. We use `toml_edit`, which changes one value in place.

## Consequences

The settings window is a view of the file: anything it shows can also be changed by editing the file, and the core reads the file again whenever it changes a setting or is asked to reload it, so an edit made in a text editor is never lost. Each setting the core applies itself (such as the web search engine) takes effect at once; settings the interface applies (such as the hotkey and theme) are read from the core like any other value. Settings kept in UserDefaults before this file existed move into it.
