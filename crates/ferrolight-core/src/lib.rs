//! The Ferrolight core: everything that decides what a person sees for a Query.
//!
//! Terms such as Query, Item, Kind, Result and Tier are defined in `CONTEXT.md`
//! at the repository root.

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// The category an Item belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    App,
}

/// A thing Ferrolight can find and act on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub kind: Kind,
    pub name: String,
}

/// How well an Item's name matches a Query, best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    ExactName,
    NamePrefix,
    WordPrefix,
    Initials,
    Substring,
    Loose,
}

/// One Result for a Query: the Item it points at and the Tier it matched with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchResult<'a> {
    pub item: &'a Item,
    pub tier: Tier,
}

/// Holds the Items and answers Queries over them.
#[derive(Debug, Default)]
pub struct Core {
    items: Vec<Item>,
}

impl Core {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add(&mut self, item: Item) {
        self.items.push(item);
    }

    /// The best `limit` Results for `query`, best first.
    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchResult<'_>> {
        let (query, _) = normalise(query);
        let query = query.split_whitespace().collect::<Vec<_>>().join(" ");
        if query.is_empty() {
            return Vec::new();
        }
        let mut results: Vec<(SearchResult<'_>, String)> = self
            .items
            .iter()
            .filter_map(|item| {
                let (name, word_starts) = normalise(&item.name);
                let tier = if name == query {
                    Tier::ExactName
                } else if name.starts_with(&query) {
                    Tier::NamePrefix
                } else if query.split_whitespace().all(|query_word| {
                    word_starts
                        .iter()
                        .any(|&start| name[start..].starts_with(query_word))
                }) {
                    Tier::WordPrefix
                } else if initials(&name, &word_starts).starts_with(&query) {
                    Tier::Initials
                } else if query
                    .split_whitespace()
                    .all(|query_word| name.contains(query_word))
                {
                    Tier::Substring
                } else if query
                    .split_whitespace()
                    .all(|query_word| contains_in_order(&name, query_word))
                {
                    Tier::Loose
                } else {
                    return None;
                };
                Some((SearchResult { item, tier }, name))
            })
            .collect();
        results.sort_by(|(a, a_name), (b, b_name)| {
            (a.tier, a_name.chars().count(), a_name).cmp(&(b.tier, b_name.chars().count(), b_name))
        });
        results.truncate(limit);
        results.into_iter().map(|(result, _)| result).collect()
    }
}

/// Folds a name for matching and finds the byte offsets, in the folded text, where its words start.
///
/// Folding applies compatibility decomposition, drops Latin-style combining
/// diacritics and lowercases, so case, accents and full-width forms are ignored.
/// A word starts at the first alphanumeric character of the name or after any
/// other character (a script's own combining marks, such as a virama, stay inside the word),
/// at a lower-to-upper camelCase hump, and where digits follow a letter.
fn normalise(name: &str) -> (String, Vec<usize>) {
    let mut text = String::with_capacity(name.len());
    let mut word_starts = Vec::new();
    let mut previous: Option<char> = None;
    for c in name.chars() {
        if is_diacritic(c) {
            continue;
        }
        let starts_word = c.is_alphanumeric()
            && match previous {
                None => true,
                Some(p) => {
                    !(p.is_alphanumeric() || is_combining_mark(p))
                        || (p.is_lowercase() && c.is_uppercase())
                        || (p.is_alphabetic() && c.is_numeric())
                }
            };
        if starts_word {
            word_starts.push(text.len());
        }
        for decomposed in std::iter::once(c).nfkd() {
            text.extend(decomposed.to_lowercase().filter(|&l| !is_diacritic(l)));
        }
        previous = Some(c);
    }
    (text, word_starts)
}

/// Whether a character is a Latin-style combining diacritic, which folding drops.
///
/// Script-internal marks such as Indic vowel signs are kept: they change the letter.
fn is_diacritic(c: char) -> bool {
    matches!(
        c,
        '\u{0300}'..='\u{036F}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE20}'..='\u{FE2F}'
    )
}

/// The first character of each word of a normalised name.
fn initials(name: &str, word_starts: &[usize]) -> String {
    word_starts
        .iter()
        .filter_map(|&start| name[start..].chars().next())
        .collect()
}

/// Whether every character of `query` appears in `name` in the same order.
fn contains_in_order(name: &str, query: &str) -> bool {
    let mut name_chars = name.chars();
    query.chars().all(|q| name_chars.any(|n| n == q))
}
