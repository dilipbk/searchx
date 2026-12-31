//! Quicklinks: Items that open an address a person saved, found by their name
//! or by their Keyword (ADR 0019).
//!
//! They are listed among the apps, one after another, so they are matched by
//! name, ranked and learned about as one more Kind there. What only they have
//! is here: the Keyword, and the words typed after it.

use std::ops::Range;

use crate::fold;
use crate::names::{Names, QUICKLINK};
use crate::query::FoldedQuery;
use crate::top::{Candidate, Top};
use crate::{tier_of, Filter, Index, Kind, Picked, SearchResult, Tier, Why, AFTER_APPS_KEY};

/// An Item that opens an address a person saved, as the core finds it; the
/// address itself is read by whoever opens it (ADR 0019).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quicklink {
    /// What a Query is matched against, as a person sees it.
    pub name: String,
    /// One word that a Query is matched against too, as a second name.
    pub keyword: Option<String>,
    /// What the Quicklink is known by, such as its address without any words
    /// filled in. The core only hands it back and learns by it.
    pub locator: String,
    /// Whether words typed after its Keyword are for it.
    pub takes_words: bool,
}

/// The Quicklinks of an index.
#[derive(Debug, Default)]
pub(crate) struct Quicklinks {
    pub links: Vec<Quicklink>,
    /// The entry of the first among the apps; the others follow it.
    first: usize,
    /// Their Keywords as second names, in the same order; empty for none.
    keywords: Names,
}

impl Quicklinks {
    /// `links`, which are the entries of the apps from `first` on.
    pub fn new(links: Vec<Quicklink>, first: usize) -> Quicklinks {
        let mut keywords = Names::default();
        for link in &links {
            let keyword = link.keyword.as_deref().unwrap_or_default();
            keywords.push(keyword, AFTER_APPS_KEY, QUICKLINK);
        }
        Quicklinks {
            links,
            first,
            keywords,
        }
    }

    /// Their entries among the apps.
    fn entries(&self) -> Range<usize> {
        self.first..self.first + self.links.len()
    }

    /// The one that is entry `entry` of the apps, if that is one.
    pub fn at(&self, entry: usize) -> Option<&Quicklink> {
        self.links.get(entry.checked_sub(self.first)?)
    }

    /// The folded Keyword of entry `entry` of the apps, if that is a Quicklink;
    /// empty if it has none.
    pub fn keyword(&self, entry: usize) -> Option<&str> {
        self.at(entry)?;
        Some(self.keywords.folded(entry - self.first))
    }

    /// The Tier the Keyword of entry `entry` of the apps, a Quicklink, matches
    /// `query` with, if any.
    pub fn tier_by_keyword(&self, entry: usize, query: &FoldedQuery) -> Option<Tier> {
        tier_of(&self.keywords, entry - self.first, query)
    }

    /// The one whose Keyword `typed` starts with, and the words after that, if
    /// it is as that one is opened: with words if it takes them, or without.
    fn called<'q>(&self, typed: &'q str) -> Option<(&Quicklink, &'q str)> {
        let (word, words) = split_keyword(typed);
        let word = fold::fold_query(word);
        let link = (0..self.links.len())
            .find(|&at| !word.is_empty() && self.keywords.folded(at) == word)
            .map(|at| &self.links[at])?;
        (link.takes_words != words.is_empty()).then_some((link, words))
    }
}

impl Index {
    /// The best `limit` Quicklinks that match `query`, if `filter` lets them
    /// through. There are few, so each is looked at.
    pub(crate) fn scan_quicklinks(&self, query: &FoldedQuery, limit: usize, filter: Filter) -> Top {
        let mut top = Top::new(limit);
        if !filter.admits(QUICKLINK) {
            return top;
        }
        for entry in self.quicklinks.entries() {
            if let Some(tier) = self.tier_of(Kind::Quicklink, &self.apps, entry, query) {
                top.offer(
                    Candidate {
                        tier,
                        key: self.apps.keys[entry],
                        length: self.apps.lengths[entry],
                        index: entry as u32,
                    },
                    self,
                );
            }
        }
        top
    }

    /// `results`, found for `typed`, led by the Quicklink whose Keyword is typed
    /// whole, if `filter` lets one through: with the words after it if it takes
    /// words, and at once if it takes none. Only what was picked for this very
    /// Query stays before it. At most `limit` are kept.
    pub(crate) fn lead_with_keyword(
        &self,
        mut results: Vec<SearchResult>,
        typed: &str,
        filter: Filter,
        limit: usize,
    ) -> Vec<SearchResult> {
        if !filter.admits(QUICKLINK) {
            return results;
        }
        let Some((link, words)) = self.quicklinks.called(typed) else {
            return results;
        };
        let takes_words = link.takes_words;
        let is_it = |result: &SearchResult| {
            result.kind == Kind::Quicklink
                && result.name == link.name
                && result.locator == link.locator
        };
        let picked = |result: &SearchResult| result.why.picked == Some(Picked::ThisQuery);
        let mut why = Why::default();
        if let Some(found) = results.iter().position(is_it) {
            if !takes_words && picked(&results[found]) {
                results[found].why.by_keyword = true;
                return results;
            }
            let found = results.remove(found);
            if !takes_words {
                why = found.why;
            }
        }
        why.by_keyword = true;
        let place = results.iter().take_while(|result| picked(result)).count();
        results.insert(
            place,
            SearchResult {
                kind: Kind::Quicklink,
                name: link.name.clone(),
                locator: link.locator.clone(),
                tier: (!takes_words).then_some(Tier::ExactName),
                why,
                keyword: link.keyword.clone(),
                words: takes_words.then(|| words.to_string()),
            },
        );
        results.truncate(limit);
        results
    }
}

/// The first word of `typed`, which can be a Keyword, and the words after it,
/// without the spaces around them.
pub fn split_keyword(typed: &str) -> (&str, &str) {
    let typed = typed.trim();
    let (word, words) = typed.split_once(char::is_whitespace).unwrap_or((typed, ""));
    (word, words.trim_start())
}

/// Whether `one` and `other` are the same Keyword to a search, which ignores
/// case and accents.
pub fn same_keyword(one: &str, other: &str) -> bool {
    fold::fold_query(one) == fold::fold_query(other)
}
