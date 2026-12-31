# Correction replaces the list, never the field

A person who types "calcualtor" means Calculator. When the typed **Query** finds nothing better than `Loose`, in any store, the core looks for a **Correction**: a spelling of the **Query** with one word changed by at most one edit (words of 4 to 7 characters) or two (8 or more), counted as Damerau–Levenshtein distance on folded text. Words of 1 to 3 characters are never corrected. If the corrected spelling finds an app, Command, **Quicklink**, **Scope**, learned **Item** or **Item** with a **Keyword** better than `Loose`, the core runs the ordinary search for it, over every store, and returns that list instead, with the corrected **Query** beside it. The interface draws one line, "Showing results for **calculator**", above the list, and leaves the search field as it was typed. The interface never corrects anything itself (ADR 0004).

Corrected spellings come only from a small word list: the names of apps, settings pages, Commands, **Quicklinks** and learned **Items**, every **Keyword** (ADR 0020), and past **Queries**. Never from file names. A **Keyword** that was only corrected to takes no words: only one that was typed does (ADR 0019). **Scope** names are not in the list: a **Scope** is typed after `/` and is already chosen from a few of its letters in order, so only the words after it are corrected. A multi-word **Query** is corrected only when exactly one of its words begins no word in that list. Candidates are ordered by fewest edits, then by the **Frecency** of the **Item** the word belongs to, then alphabetically. Within a **Scope** only its own **Items** supply spellings, and a **Scope** of only files or folders has no **Correction**.

Choosing a corrected **Result** records a **Pick** under the typed text. A **Pick** for exactly the typed **Query** is offered even when the **Item**'s name matches at no **Tier**, so the person's own typo ranks first next time. The Query History records the corrected **Query**, so **Suggestions** never offer a typo back. The web fallback row, **Instant Answers** and **Completion** act only on what was typed.

## Considered Options

- **Show corrected matches below the typed ones, each marked:** keeps everything visible, but mixes two Queries in one list.
- **A "Did you mean …" row that rewrites the Query:** what search engines do. It costs a keystroke in a launcher used from the keyboard, and changes what the person typed.
- **Rewrite the search field:** the person would lose what they typed, and could not tell what the list is for.
- **Correct against every file name too:** the research measured typo-tolerant matching at about six times the cost of ordinary matching over 1.4 million paths (`docs/research/notes/search_core_and_ranking.md`). That would break the 10 ms gate. It waits until a benchmark shows a word index of file names fits.
- **SymSpell or an FST for the word list:** worth it only for a large vocabulary. Brute force over a few thousand words costs microseconds and adds no dependency.

The person chose replacing the list as the first version, to be revisited after trying it.

## Consequences

Because Correction is tried only when nothing solid matches, a name that really matches what was typed always wins, so the list needs no "search instead for" escape. A typo in a file name that is in none of the word lists still finds only what `Loose` finds. The speed gate gains typo **Queries**, since a corrected search is two searches and a word check. Each interface draws one new line that cannot be selected.
