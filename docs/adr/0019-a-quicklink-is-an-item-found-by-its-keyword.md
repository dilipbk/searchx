# A Quicklink is an Item with a Keyword, and its words are never remembered

People want to search a site or open a saved page without going to the browser first: "g rust tauri" for Google, "standup" for the meeting notes. Both are one thing, a **Quicklink**: a name, an address and a short **Keyword**. If the address contains `{query}`, the words typed after the **Keyword** fill it. A **Quicklink** is an **Item**, so it is found by name and ranked by the core like any other (ADR 0004), and choosing it opens the address in the default browser, or in the app the address belongs to.

Ferrolight itself sends nothing. The words leave the device only when the row is chosen, as with "Search the web for ...", so the promise of two network requests stands (ADR 0006).

## Where it ranks

| What is typed | What happens |
|---|---|
| The **Keyword** of a **Quicklink** with `{query}`, a space and at least one more character ("g r") | It is first and selected, with those words. What else the **Query** finds stays below it. No **Correction** is looked for |
| The whole **Keyword** of a **Quicklink** without `{query}` ("standup") | It is first, above apps |
| Anything else that matches its name or its **Keyword**, which counts as a second name ("goo", "g", "stand") | It ranks with settings pages and **Commands**, below the apps that match by name, prefix, word or initials |

- Only an **Instant Answer** ("g * 2" is 2 g) comes before a **Quicklink** that is first by its **Keyword**. Before one with `{query}`, so does a **Pick** for exactly the typed **Query**. One without goes before a **Pick**, as any other **Item** does by its **Keyword** (ADR 0020).
- A **Quicklink** with `{query}` waits for its words before it goes first, so that "w" still finds Word although `w` is Wikipedia's **Keyword**.
- Chosen before any words are typed, such as after "goo", it puts its **Keyword** and a space in the field, and the **Panel** stays. It does not open the site's front page, which would need a second address for each **Quicklink**.
- The **Scope** `/quicklink`, also `/quicklinks` and `/ql`, lists them all.

## What its row says

- With words: the name, then the words (`Google  rust tauri`), and on the second line the site they go to (`google.com`). Without words: the name, and on the second line its **Keyword** and its site (`g · google.com`), so a forgotten **Keyword** can be looked up. An app link shows its scheme in place of a site (`obsidian:`).
- Its icon is a globe. A site's own icon would have to be downloaded, which is a network request Ferrolight does not make. For the same reason the **Preview** shows the globe and the full address, never the page.
- Its actions are: open, copy the address with the words filled in, and edit it in Settings.

## What it may open

- Web addresses (`https:`, `http:`) and app links such as `slack://` or `obsidian://`. Every address must start with a scheme of at least two letters, so neither a path nor a drive such as `C:` is one.
- Never `file:`, `javascript:`, `vbscript:`, `data:` or `shell:`, nor the Windows schemes `ms-msdt:`, `search-ms:` and `search:`, which attackers have used to run programs, nor `url:`, which can stand before any of these. On Windows an address is handed to `ShellExecuteEx`, which runs a program as readily as it opens a page, and a settings file may have been copied from someone else. The core refuses these, so both interfaces do.
- Never a web address with a backslash. A browser ends the site's name there and macOS does not, so the row could name one site and open another.
- Never an address with a space in it. The message says to write `%20`, so what is opened is exactly what the file says.
- The words are percent-encoded, a space as `%20`, which is right both in a path and after a `?`. `{query}` may appear more than once, but never in the scheme or the site's name, so what is typed cannot change where it goes.

## What is remembered

The words are never kept: not in the **Query History**, not as a **Pick**, not in a log. Only the **Quicklink**'s **Frecency** grows. Found and chosen without words, it is learned like any other **Item**.

## Where they are kept

In `settings.toml` (ADR 0005), and edited in Settings on the Web page:

```toml
[[web.quicklinks]]
name = "Google"
keyword = "g"
address = "https://www.google.com/search?q={query}"
```

- A file that lists none has the six that come with Ferrolight, also for people who update. The first change made in Settings writes the whole list to the file. From then on the file is the list, and `quicklinks = []` means none.
- A **Keyword** is one word that starts with a letter, in any script. Case and accents are ignored, as in a search, so `e` and `É` are the same **Keyword**. A **Quicklink** with `{query}` needs one; without, it is optional.
- Settings refuses a **Keyword** that any **Item** has (ADR 0020), an address that another **Quicklink** has, and an address that may not be opened. What is learned about a **Quicklink** is kept by its address, so two with one address would be learned as one. In a file edited by hand, a **Quicklink** with such a mistake is left out and reported with its line number, and the others still apply. Of two with the same **Keyword** or address, the first counts.

| Keyword | Name | Address |
|---|---|---|
| `g` | Google | `https://www.google.com/search?q={query}` |
| `ddg` | DuckDuckGo | `https://duckduckgo.com/?q={query}` |
| `yt` | YouTube | `https://www.youtube.com/results?search_query={query}` |
| `w` | Wikipedia | `https://en.wikipedia.org/w/index.php?search={query}` |
| `gh` | GitHub | `https://github.com/search?q={query}` |
| `maps` | Google Maps | `https://www.google.com/maps/search/?api=1&query={query}` |

## Considered Options

- **Web shortcuts and saved links as two features:** two lists and two sets of rules for what differs only by `{query}`.
- **Below local Results until picked:** never puts the web before a file, but "g", "rust", Enter could then open a file by mistake. Someone who types a **Keyword** and a space nearly always means it.
- **Entered with Tab, like a Scope:** no clash with names at all, for one more key on every search.
- **Remember the words, and offer them as Suggestions:** useful for repeated searches. But web searches are often private, "Search the web for ..." remembers nothing, and the browser has a history of its own.
- **Web addresses only:** safest, but leaves out links into apps, which people use for notes and chats.
- **Only the schemes on a list of safe ones:** safer than refusing the known bad ones, but every app has a scheme of its own, so no such list could be complete.
- **Added in the Panel, with a small form:** quicker, but a second place to edit settings. It can come later.

## Consequences

- The refused schemes are a list of known dangers, not proof that every other scheme is safe. A **Quicklink** opens only what the person added or copied into their own settings.
- Once someone has changed the list, a **Quicklink** added by a later version does not reach them.
- "Search the web for ..." keeps its own setting, so the names of the search engines are in two places.
- A **Tip** says that `g` and a space searches Google. It is left out when no **Quicklink** has that **Keyword**.
- Every **Item** but a clipboard entry can have a **Keyword** too, and a hotkey (ADR 0020).
