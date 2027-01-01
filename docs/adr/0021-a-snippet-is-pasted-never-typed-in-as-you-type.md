# A Snippet is pasted, never typed in as you type

People write the same text again and again: an address, a bank number, a reply. A **Snippet** is such a text, saved once and pasted by its name, its **Keyword** or its hotkey.

Most snippet apps expand an abbreviation as it is typed in any app. Ferrolight does not. To notice the abbreviation, an app must watch every key pressed in every app, passwords included, and ADR 0008 rules that out. It also fails in practice: Windows [removes a keyboard hook that answers slowly](https://learn.microsoft.com/en-us/windows/win32/winmsg/lowlevelkeyboardproc) without a word, and [antivirus programs have flagged Raycast](https://manual.raycast.com/troubleshooting) for it. Expansion could come later as a choice of its own, switched off until someone wants it, with its own design session.

## What it is

- A **Snippet** is an **Item** with a name and a text, and if wanted a **Keyword** and a hotkey (ADR 0020). The text is plain, can have many lines, and is at most 10,000 characters.
- No two **Snippets** have the same name, in any case. What is learned about one is kept by its name, so renaming it starts its **Frecency** again.
- None come with Ferrolight. A **Tip** says that they exist.

## Finding it

- In an ordinary search it is found by its name and its **Keyword**, and ranks with settings pages and **Commands**, below apps. Its text is not searched there, as one word of an address would then bring it up for unrelated things.
- The **Scope** `/snippet` lists them all, and looks through their texts too, after their names.
- The row shows its name, and below it its **Keyword** and the start of its text: `addr · 12 Example Street…`. The **Preview** shows the whole text.

## Pasting it

- Enter pastes it into the app the person was in, the same way the clipboard history does. When Ferrolight may not press keys, the text is copied and a line says so. ⌘K (Ctrl+K) also offers to copy it, and to change it in Settings.
- Its hotkey pastes it without showing the **Panel**. The **Panel** appears only when something stops it, and says what.
- Afterwards the **Snippet** stays on the clipboard. What was there before is not put back: no system says when an app has finished pasting, so putting it back after a guess [sometimes pastes the wrong text](https://www.alfredforum.com/topic/13563-snippet-inserts-last-paste-instead-of-desired-text/).
- It does not enter Ferrolight's clipboard history. It carries the marks other clipboard managers and Windows' own history look for to skip it ([macOS](https://nspasteboard.org/), [Windows](https://learn.microsoft.com/en-us/windows/win32/dataxchg/clipboard-formats)).

## Placeholders

| Written | Pasted |
|---|---|
| `{date}` | Today, as the system writes it: 1 Jan 2027 |
| `{time}` | Now, as the system writes it: 15:05 |
| `{isodate}` | Today as 2027-01-01, for file names and logs |
| `{clipboard}` | The text on the clipboard |

- Anything else in braces stays as written, so code can be a **Snippet**. `\{date}` pastes `{date}`, and for a path, `\\{isodate}` pastes `\2027-01-01`.
- What is filled in is not looked at again: copied text with `{date}` in it is pasted as it is.
- The **Preview** fills in the date and the time, and leaves `{clipboard}` as written, as the clipboard is read only to paste. With no text on the clipboard nothing is pasted, and the **Panel** says "No text on the clipboard".
- The core finds and fills in the placeholders. Each interface gives it the date and the time as its system writes them, as it alone knows that.

## Where they are made and kept

Settings has a list of them, with a form to add, change and remove one. A text in the clipboard history has "Save as Snippet…" under ⌘K, which opens that form with the text in it. Removing one is done at once, without a question, and leaves "Removed" and an Undo in its place until Settings closes or the list changes.

They are kept in `settings.toml` (ADR 0005):

```toml
[[snippets]]
name = "Address"
text = """
12 Example Street
Kathmandu"""
keyword = "addr"
hotkey = "Option+Shift+A"
```

- That file is not encrypted and is meant to be copied between computers, so the form and the file both say not to keep passwords there.
- In a file edited by hand, an entry with a mistake is left out and reported with its line number, and the others still apply. When two things have the same **Keyword** or keys, a **Snippet** counts after **Quicklinks** and other **Items**.
- "Reset to Defaults…" removes them with everything else and says so first. The old file is kept beside it as `settings.toml.old`.
- The text is never written to a log or sent anywhere. Only the name is remembered, with its **Frecency** and its **Picks**.

## Considered Options

- **Expand as you type:** see above.
- **Encrypt them, as the clipboard history is:** they could then not be read, edited or copied with the rest of the settings, and a person chooses what goes in one, unlike what is copied.
- **`{cursor}`, to say where the cursor goes:** it is done by pressing the left arrow many times after pasting, which [Espanso warns goes wrong](https://espanso.org/docs/matches/basics/) in editors that indent by themselves.
- **Ask for values when pasting, or take words after the Keyword:** both are useful and both can be added without changing any **Snippet** saved before.
- **A language for date formats, as Alfred and Raycast have:** people would have to learn it. `{isodate}` covers the one format that systems do not write by themselves.
- **Rich text and pictures:** apps differ in what they accept, and the settings file would no longer be text a person can read.
- **Search the text in every search:** see above.
- **Import from Alfred, Raycast or Espanso:** it belongs with the other imports under Later.

## Consequences

- A **Snippet** can be pasted only where the clipboard history can. On macOS that needs the Accessibility permission. From macOS 27.3, Apple [splits that permission in two](https://developer.apple.com/documentation/macos-release-notes/macos-27_3-release-notes), and [Alfred says](https://www.alfredapp.com/help/getting-started/permissions/system-control/) that pressing keys in other apps needs the new one, "System & App Protection Override". Permissions given before stay in effect. Ferrolight has not been tested on 27.3, as GitHub's machines run macOS 26. If pasting is refused there, the text is copied instead, as above.
- Pasting replaces what was on the clipboard, which the clipboard history, when it is on, still has.
- An app that does not accept pasted text, such as some password fields and remote desktops, does not take a **Snippet**.
