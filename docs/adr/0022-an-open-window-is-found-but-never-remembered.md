# An open window is found, but never remembered

People keep many windows open and lose them behind each other. Alt+Tab and ⌘Tab walk through them one at a time, and ⌘Tab only knows apps. Ferrolight lists the **Windows** that are open, finds one by what its title says, and brings it to the front.

It lists open windows only. Browser tabs, bookmarks and history are a feature of their own: each browser keeps them in its own way, and reading them asks for more trust than a title does.

## Finding one

- The **Scope** `/window` lists every one and looks through titles and app names. With nothing typed, the most recently used comes first, beginning with the one before the current: open the list, press Enter, and you are back where you were. The current one is last. Windows says in which order those of every virtual desktop were used; macOS says it only for the desktop in sight, so the others keep the places they had, as a minimized one does on both.
- An ordinary search finds up to three, by their titles only. They come below apps, settings pages, **Commands**, **Quicklinks** and **Snippets**, and above files and folders that match equally well. A loose match never brings one up there, and the current one is left out. A **Query** that finds a window has found something, so it is not corrected; whatever else it finds stays listed below.
- A setting, "Show open windows in search", takes them out of ordinary search. `/window` still works.
- The list can have a hotkey of its own, as the clipboard history can. There is none at first. Alt+Tab and ⌘Tab are left alone.
- A row shows the app's icon, the window's title, and below it the app's name, with "Minimized" or "On another desktop" when it is not in sight. The app's own name is cut from the end of the title, as the row already says it: "Inbox - Google Chrome" is "Inbox". A window without a title shows the app's name, and one whose app has none either is "Untitled window".
- A browser window is one row, named after the tab in front.
- The list is read each time the **Panel** opens, and does not change order while someone types. The **Panel** shows at once, and `/window` lists nothing until the windows are read, a few hundredths of a second on a Mac: keys pressed before that wait for them.

## What it does

- Enter brings the window to the front: out of the Dock or the taskbar if it was minimized, and from another desktop. Its row says so if it was closed meanwhile, or if Windows refused and kept it behind.
- ⌘K (Ctrl+K) offers to close it or to minimize it. ⌘W (Ctrl+W) closes the selected one. Closing asks the app, so the app can offer to save first. The **Panel** stays, and the row goes once the window has closed, so several can be closed in a row. If the window is still open after a second, it comes forward, as it is most likely asking something. When several are, they come forward once each has answered, the first closed in front. None does once the person has hidden the **Panel** or typed something else.
- Ferrolight never forces an app to quit.

## Nothing is kept

A title can name a patient, a bank or a person. So the titles are held in memory, until they are next read, and are never saved, logged or sent. Choosing a window teaches Ferrolight nothing, not even the **Query** that found it. That is why a window has no **Frecency**, **Keyword** or hotkey: each would need its title written down, and by then the title has often changed.

For the same reason the core holds windows apart from the other **Items**, outside its index.

## macOS: permission and desktops

- macOS gives an app the titles of other apps' windows only with permission. Accessibility gives them, and lets Ferrolight bring a window forward and close it. Screen Recording would give the titles alone, so it is not asked for, and no picture of a window is shown.
- It is asked for the first time someone opens `/window`, by a row that says why and has macOS ask, or opens the right place in System Settings if it asked before. Until then an ordinary search finds no windows and says nothing about it.
- macOS lists only the windows of the desktop in sight, and those minimized. Tested on macOS 26.7, a window Ferrolight has seen can still be read and brought forward from any other desktop, full-screen ones included. So Ferrolight remembers, in memory, the windows it has seen since it started. One on a desktop not visited since then is not listed until it is. The functions that would list them all are private to Apple, so an update could break them, and they are not used.
- Many apps hide a window they are asked to close, and a tab behind another is a window of its own to macOS. Neither is listed: both are missing from their app's list while the desktop they were last listed on is still in sight.

Windows needs no permission, and lists the windows of every virtual desktop.

## Considered Options

- **Learn from what is chosen, as with other Items:** see above. The order by last use already puts the likely one first.
- **Take over Alt+Tab or ⌘Tab:** people rely on them, and on Windows it needs a keyboard hook (ADR 0008).
- **A picture of each window:** on macOS it needs Screen Recording, a permission to see everything on screen, asked again from time to time.
- **Say in ordinary search that macOS hides the windows:** it would nag people who never wanted them.
- **Always show a Notice for the desktops not yet visited:** Ferrolight cannot tell whether they hold a window.

## Consequences

- On macOS the list can miss windows on desktops not yet visited since Ferrolight started.
- On macOS a window hidden, or a tab left, just before the desktop changed stays listed as on another desktop until its app shows it again. Choosing it does show it.
- From macOS 27.3, Apple [splits the Accessibility permission in two](https://developer.apple.com/documentation/macos-release-notes/macos-27_3-release-notes) and shows a mark while one app controls another. Ferrolight has not been tested there, as GitHub's machines run macOS 26.
- A window run as administrator on Windows can be listed and brought forward, but refuses to be closed by an app that is not.
