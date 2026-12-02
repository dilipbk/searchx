//! The Ferrolight core: everything that decides what a person sees for a Query.
//!
//! Terms such as Query, Item, Kind, Result and Tier are defined in `CONTEXT.md`
//! at the repository root.

mod fold;
mod query;
mod top;

use std::cmp::Ordering;
use std::ops::Range;

use rayon::prelude::*;

use crate::query::FoldedQuery;
use crate::top::{Candidate, Top};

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
    /// The whole name is the Query.
    ExactName,
    /// The name starts with the Query.
    NamePrefix,
    /// Every Query word starts some word of the name.
    WordPrefix,
    /// The Query starts the first letters of the name's words.
    Initials,
    /// Every Query word appears inside the name.
    Substring,
    /// The characters of every Query word appear in the name in order.
    Loose,
}

impl Tier {
    /// The next better Tier, if there is one.
    fn better(self) -> Option<Tier> {
        match self {
            Tier::ExactName => None,
            Tier::NamePrefix => Some(Tier::ExactName),
            Tier::WordPrefix => Some(Tier::NamePrefix),
            Tier::Initials => Some(Tier::WordPrefix),
            Tier::Substring => Some(Tier::Initials),
            Tier::Loose => Some(Tier::Substring),
        }
    }
}

/// One Result for a Query: the Item it points at and the Tier it matched with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SearchResult<'a> {
    pub item: &'a Item,
    pub tier: Tier,
}

/// Holds the Items and answers Queries over them.
///
/// Each name is folded once when its Item is added, and kept with every other
/// folded name in one contiguous buffer, beside a mask of the characters it
/// holds and the offsets where its words start.
#[derive(Debug)]
pub struct Core {
    items: Vec<Item>,
    /// Every folded name, one after another.
    text: String,
    /// Item `i`'s folded name is `text[text_bounds[i]..text_bounds[i + 1]]`.
    text_bounds: Vec<u32>,
    /// Which characters occur in each folded name.
    masks: Vec<u64>,
    /// The number of characters in each folded name.
    lengths: Vec<u32>,
    /// The first eight bytes of each folded name, zero-padded, to test a name prefix
    /// without reading the folded text.
    prefixes: Vec<u64>,
    /// Where each name's words start, counted in bytes from the start of its folded name.
    word_starts: Vec<u32>,
    /// Item `i`'s word starts are `word_starts[word_bounds[i]..word_bounds[i + 1]]`.
    word_bounds: Vec<u32>,
}

/// Items are scanned in runs of at least this many, so each thread's bounded
/// selection fills early and lets it skip the expensive checks.
const MIN_ITEMS_PER_TASK: usize = 16 * 1024;

impl Default for Core {
    fn default() -> Self {
        Self::new()
    }
}

impl Core {
    /// A Core holding no Items.
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            text: String::new(),
            text_bounds: vec![0],
            masks: Vec::new(),
            lengths: Vec::new(),
            prefixes: Vec::new(),
            word_starts: Vec::new(),
            word_bounds: vec![0],
        }
    }

    /// Adds an Item, folding its name once so every later Query can match it quickly.
    pub fn add(&mut self, item: Item) {
        let folded = fold::fold_into(&item.name, &mut self.text, &mut self.word_starts);
        self.text_bounds.push(fold::offset(self.text.len()));
        self.word_bounds.push(fold::offset(self.word_starts.len()));
        self.masks.push(folded.mask);
        self.lengths.push(folded.chars);
        let name = self.folded_name(self.items.len()).as_bytes();
        self.prefixes.push(fold::prefix_key(name));
        self.items.push(item);
    }

    /// The best `limit` Results for `query`, best first.
    ///
    /// A better Tier always ranks first; within a Tier, shorter names come
    /// first, then names in alphabetical order, then Items in the order they were added.
    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchResult<'_>> {
        let Some(query) = FoldedQuery::new(query) else {
            return Vec::new();
        };
        if limit == 0 {
            return Vec::new();
        }
        let best = (0..self.items.len())
            .into_par_iter()
            .with_min_len(MIN_ITEMS_PER_TASK)
            .fold(
                || Top::new(limit),
                |mut top, index| {
                    self.consider(index, &query, &mut top);
                    top
                },
            )
            .reduce(|| Top::new(limit), |a, b| a.merge(b, self));
        best.into_sorted()
            .into_iter()
            .map(|candidate| SearchResult {
                item: &self.items[candidate.index as usize],
                tier: candidate.tier,
            })
            .collect()
    }

    /// Offers Item `index` to `top` if it matches the Query well enough to be kept.
    fn consider(&self, index: usize, query: &FoldedQuery, top: &mut Top) {
        if self.masks[index] & query.mask != query.mask {
            return;
        }
        let length = self.lengths[index];
        let Some(worst_worth_checking) = top.worst_tier_worth_checking(length) else {
            return;
        };
        if let Some(tier) = self.tier(index, query, worst_worth_checking) {
            top.offer(
                Candidate {
                    tier,
                    length,
                    index: index as u32,
                },
                self,
            );
        }
    }

    /// The Tier Item `index` matches `query` with, checking no Tier worse than `worst`.
    fn tier(&self, index: usize, query: &FoldedQuery, worst: Tier) -> Option<Tier> {
        if self.prefixes[index] & query.prefix_mask == query.prefix {
            let name = self.folded_name(index);
            if name.starts_with(&query.text) {
                return Some(if name.len() == query.text.len() {
                    Tier::ExactName
                } else {
                    Tier::NamePrefix
                });
            }
        }
        if worst < Tier::WordPrefix {
            return None;
        }
        let name = self.folded_name(index);
        let word_starts = &self.word_starts[range(&self.word_bounds, index)];
        let matches = |tier| match tier {
            Tier::WordPrefix => query.starts_words_of(name, word_starts),
            Tier::Initials => query.starts_initials_of(name, word_starts),
            Tier::Substring => query.is_inside(name),
            Tier::Loose => query.is_in_order_in(name),
            Tier::ExactName | Tier::NamePrefix => false,
        };
        [
            Tier::WordPrefix,
            Tier::Initials,
            Tier::Substring,
            Tier::Loose,
        ]
        .into_iter()
        .take_while(|&tier| tier <= worst)
        .find(|&tier| matches(tier))
    }

    fn folded_name(&self, index: usize) -> &str {
        &self.text[range(&self.text_bounds, index)]
    }

    /// Ranked order: Tier, then length, then alphabetical, then the order Items were added.
    fn order(&self, a: &Candidate, b: &Candidate) -> Ordering {
        (a.tier, a.length)
            .cmp(&(b.tier, b.length))
            .then_with(|| {
                self.folded_name(a.index as usize)
                    .cmp(self.folded_name(b.index as usize))
            })
            .then(a.index.cmp(&b.index))
    }
}

fn range(bounds: &[u32], index: usize) -> Range<usize> {
    bounds[index] as usize..bounds[index + 1] as usize
}
