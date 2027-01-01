# Any Item can have a Keyword and a hotkey

People want to reach what they use most with fewer keys: "ps" for Photoshop, or one hotkey for Slack from any app. A **Quicklink** already has a **Keyword** (ADR 0019), and a short name for an app does the same job. So a **Keyword** is now the short word of any **Item**, not a second thing called an alias, and an **Item** can also have a hotkey. It can have either or both.

An app, file, folder, settings page, **Command** or **Quicklink** can have them. A clipboard entry cannot, as it expires. A **Snippet** (ADR 0021) has its own, as a **Quicklink** has.

## The Keyword

- The whole **Keyword** puts its **Item** first and selected. Only an **Instant Answer** comes before it. It goes before a **Pick**, as what a person set beats what was guessed. The one exception is a **Quicklink** with `{query}`, which waits for its words and ranks as ADR 0019 says.
- Part of it matches as a second name would, and ranks as usual.
- It counts only when it is the whole **Query**: "ps holiday" is an ordinary search. Only a **Quicklink** with `{query}` takes words, as ADR 0019 says.
- No two **Items** have the same one, **Quicklinks** included. Settings refuses a **Keyword** that is taken and says what has it. The other rules for a **Keyword** are those of ADR 0019: one word that starts with a letter, with case and accents ignored.
- The row's second line starts with it: `ps · Applications`. The hotkey is shown only in Settings.

## The hotkey

It works from any app, and does what Enter on that **Item** does:

| Item | What its hotkey does |
|---|---|
| App | Opens it, or brings it to the front. If it is in front already, hides it on macOS and minimises it on Windows |
| File, folder, settings page, **Quicklink** without `{query}` | Opens it |
| **Quicklink** with `{query}` | Shows the **Panel** with its **Keyword** and a space in the field |
| **Command** | Runs it. One that asks first shows the **Panel** with its question, and only Enter runs it: the hotkey pressed again does not |

- It is registered, never hooked (ADR 0008), and follows the same rules for which keys can be used.
- Keys that Ferrolight uses already are refused, with what has them. Keys that another app holds are kept in the settings and shown as "used by another app", and Ferrolight tries them again when it next starts.
- Some keys type a character: on a German keyboard Ctrl+Alt+Q is `@`, as Windows treats Ctrl+Alt as AltGr, and on a Mac Option and a letter type others. A hotkey on them stops that character in every app. They are allowed, with a warning that names the character.
- The core says what a hotkey does. The interface registers the keys, tells the core which were pressed, and does as told (ADR 0004).

**On Windows, Enter and the hotkey differ for a running app.** macOS brings a running app to the front by itself. On Windows, Enter starts the app again, which for some apps opens a second copy. The hotkey first looks for the app's most recently used window and brings it to the front. If none is found, it does what Enter does. Enter stays as it is.

## An Item that is gone

An app is removed, a file is moved, or the settings file is copied to another computer. Nothing is deleted. Settings marks the **Item** "Not found", its **Keyword** finds nothing, and its hotkey shows the **Panel** with a **Notice** that names what is missing. Both work again once the **Item** is back in the same place, such as on an external drive. A moved file is not followed, as nothing else Ferrolight remembers follows one either.

## What is remembered

An **Item** opened by its **Keyword** is learned like any other. One opened by its hotkey gains **Frecency** but no **Pick**, as nothing was typed.

## Where they are set and kept

The **Panel** is where an **Item** is found, so ⌘K (Ctrl+K) there offers "Set Keyword or Hotkey…", which opens Settings with that **Item** ready to edit. Settings lists them all, to change or remove. **Quicklinks** stay in their own list, which gains a hotkey.

They are kept in `settings.toml` (ADR 0005):

```toml
[[items]]
name = "Photoshop"
kind = "app"
item = "/Applications/Adobe Photoshop.app"
keyword = "ps"
hotkey = "Option+Shift+P"

[[web.quicklinks]]
name = "Google"
keyword = "g"
address = "https://www.google.com/search?q={query}"
hotkey = "Option+Shift+G"
```

- `kind` and `item` say which **Item** it is, the same way it is remembered when it is learned. `name` is only for Settings to show, so a missing **Item** still has a name.
- An entry left with neither a **Keyword** nor a hotkey is removed.
- In a file edited by hand, an entry with a mistake is left out and reported with its line number, and the others still apply. When two have the same **Keyword** or keys, a **Quicklink** counts before another **Item**, and then the first one counts. The keys that show Ferrolight and the clipboard history count before them all.

None come with Ferrolight. A **Tip** says that they exist.

## Considered Options

- **A separate term, "alias":** a second word and a second set of rules for the same thing, and two lists that can clash.
- **Allow one Keyword for several Items:** the first row would then depend on use, so the word would not always open the same thing.
- **A Pick goes before a Keyword:** as **Quicklinks** had it. Someone who sets `ps` for Photoshop after often choosing something else for "ps" would see no change.
- **The hotkey of an app in front does nothing, or goes through its windows:** hiding it lets one hotkey show an app and put it away. It is what the clipboard hotkey does, and Raycast's default.
- **Refuse keys that type a character:** safer, but many people never type that character, and it differs by keyboard.
- **Keep them beside what is learned, not in the settings:** a choice a person made would then be in a file nobody is meant to edit or copy.
- **Suggest a hotkey from use, or set some up in advance:** Spotlight and Raycast suggest them. It can come later, if people ask.

## Consequences

- The ranking of ADR 0019 changes in one place: a **Quicklink** without `{query}` also goes before a **Pick**. One with `{query}` does not, as before.
- On Windows not every app can be matched to its windows, as an app need not say which app a window belongs to, and Windows can refuse to bring a window to the front. There the hotkey does what Enter does. Tested on Windows Server 2025 (x64) and Windows 11 (ARM64) on 2026-12-31 ([#267](https://github.com/dilipbk/searchx/issues/267)), with 13 of the apps in Start that come with them or are often installed:
  - A window is matched by the app ID set on it, then by its process's app ID, then by the program that Start's entry starts. This finds the windows of ordinary apps (Notepad, Paint, Task Manager, Registry Editor), Store apps (Calculator, Settings, Snipping Tool, Terminal), Chrome and Edge.
  - File Explorer's windows say only that they are `explorer.exe`'s, and its entry in Start names no program, so it has a rule of its own.
  - Two kinds cannot be matched. The window of Command Prompt belongs to Windows Terminal, and a console such as Services belongs to `mmc.exe`. Their hotkeys open another window each time.
  - An app running as administrator is matched, minimised, restored and brought to the front like any other, also when Ferrolight is not running as administrator. Windows refused none of this.
  - Windows puts a window behind every other when it is minimised. So with all of an app's windows minimised, the one minimised last comes back.
- macOS 15.0 refused hotkeys of Option with a letter for some apps, and Apple's release notes for macOS 26 do not mention hotkeys. Tested on macOS 26 on 2026-12-31 ([#266](https://github.com/dilipbk/searchx/issues/266)), for an app without a sandbox: Option with a letter, and Option and Shift with a letter or a digit, are all registered. The app's self-check reports it on every build. Should a later macOS refuse any, Settings says that they could not be set up.
- macOS seldom says that another app holds the keys. In the same test it did so only when both apps asked for them exclusively. Of keys that the other app shares it says nothing, and registers them for both. It says nothing of its own shortcuts either, such as Command+Space. So on macOS "used by another app" is shown less often than this design assumed. Ferrolight asks for the keys exclusively to find out, then shares them, so that no other app loses its hotkey.
- A hotkey works only while Ferrolight is running.
- A settings file copied from someone else can hold a hotkey that opens a file or an app. It does nothing until the keys are pressed, and Settings shows it.
