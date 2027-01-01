//! Snippets as the boundary shows them (ADR 0021): what a row says, and which
//! are found by their text in their own Scope.

use ferrolight_core::{has_words, Core, Corrected, Item, Kind, Picked, Scope, Tier};
use ferrolight_settings::{ItemKeys, Snippet};

/// What the Scope of the Snippets shows while there are none, before
/// [`crate::quicklinks::HOW_TO_ADD_ONE`].
pub(crate) const NONE_YET: &str = "No Snippets yet";

/// The most characters of its text that a row shows.
const NOTE_CHARACTERS: usize = 100;

/// A Snippet filled in, created by [`crate::ferrolight_core_fill_snippet`] and
/// freed by [`crate::ferrolight_snippet_text_free`].
pub struct FerrolightSnippetText {
    pub(crate) text: String,
    pub(crate) asks_for_clipboard: bool,
}

/// The Snippets of the settings as the core finds them, each known by its name.
pub(crate) fn for_core(snippets: &[Snippet]) -> Vec<Item> {
    snippets
        .iter()
        .map(|snippet| Item {
            kind: Kind::Snippet,
            name: snippet.name.clone(),
            locator: snippet.name.clone(),
        })
        .collect()
}

/// The Snippets that have a Keyword, as the other Items with one are listed.
pub(crate) fn with_keywords(snippets: &[Snippet]) -> impl Iterator<Item = ItemKeys> + '_ {
    let called = snippets.iter().filter(|snippet| snippet.keyword.is_some());
    called.map(|snippet| ItemKeys {
        name: snippet.name.clone(),
        kind: Kind::Snippet,
        item: snippet.name.clone(),
        keyword: snippet.keyword.clone(),
        hotkey: None,
    })
}

/// The start of `text` on one line, its spaces and line ends each one space.
pub(crate) fn note(text: &str) -> String {
    let words = text.split_whitespace();
    let mut note = String::new();
    for word in words {
        if !note.is_empty() {
            note.push(' ');
        }
        note.push_str(word);
        if let Some((end, _)) = note.char_indices().nth(NOTE_CHARACTERS) {
            note.truncate(end);
            break;
        }
    }
    note
}

/// The best `limit` of the `snippets` in `core` for `words`: by name as in any
/// Scope, then those with every one of the words in their text, by name. A
/// Correction or a loose match is used only when no text has them.
pub(crate) fn search(core: &Core, snippets: &[Snippet], words: &str, limit: usize) -> Corrected {
    let mut by_text: Vec<&str> = snippets
        .iter()
        .filter(|snippet| has_words(&snippet.text, words))
        .map(|snippet| snippet.name.as_str())
        .collect();
    if by_text.is_empty() {
        return core.search_correcting(words, Some(Scope::Snippets), limit);
    }
    by_text.sort_by_cached_key(|name| name.to_lowercase());
    let mut results = core.search_in(words, Some(Scope::Snippets), limit);
    results.retain(|found| {
        found.tier < Some(Tier::Loose)
            || found.why.picked == Some(Picked::ThisQuery)
            || found.why.by_keyword
    });
    for name in by_text {
        if results.len() >= limit {
            break;
        }
        if !results.iter().any(|found| found.locator == name) {
            results.extend(core.item_at(Kind::Snippet, name));
        }
    }
    Corrected {
        results,
        correction: None,
    }
}
