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
    /// What a Query is matched against, as a person sees it.
    pub name: String,
    /// Where the interface finds the Item to open it, such as an app's bundle path.
    /// The core never reads it; it only hands it back with each Result.
    pub locator: String,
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
    ///
    /// Shown only when nothing better matched: if any Item matches the Query in a
    /// better Tier, no Loose Result is returned at all.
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
    /// Which pairs of adjacent bytes occur in each folded name; see [`fold::pair_mask`].
    pairs: Vec<u64>,
    /// Where each name's words start, counted in bytes from the start of its folded name.
    word_starts: Vec<u32>,
    /// Item `i`'s word starts are `word_starts[word_bounds[i]..word_bounds[i + 1]]`.
    word_bounds: Vec<u32>,
}

/// Items are scanned in chunks of this many; each parallel task keeps one bounded
/// selection across all the chunks it scans, so it fills early and lets the task
/// skip the expensive checks.
const ITEMS_PER_CHUNK: usize = 16 * 1024;

/// Each parallel task scans at least this many chunks, so the selection it filled
/// in its first chunk lets it skip work in the rest.
const MIN_CHUNKS_PER_TASK: usize = 4;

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
            pairs: Vec::new(),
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
        let name = &self.text.as_bytes()[range(&self.text_bounds, self.items.len())];
        self.prefixes.push(fold::prefix_key(name));
        self.pairs.push(fold::pair_mask(name));
        self.items.push(item);
    }

    /// Replaces every Item of `kind` with `items`, as when the installed apps are
    /// listed again. Items of other Kinds are kept. Every name is folded again, so
    /// this costs as much as adding all the Items afresh.
    ///
    /// # Panics
    ///
    /// If an Item in `items` is not of `kind`.
    pub fn replace(&mut self, kind: Kind, items: impl IntoIterator<Item = Item>) {
        let kept: Vec<Item> = std::mem::take(&mut self.items)
            .into_iter()
            .filter(|item| item.kind != kind)
            .collect();
        *self = Self::new();
        for item in kept {
            self.add(item);
        }
        for item in items {
            assert_eq!(
                item.kind, kind,
                "every replacing Item is of the Kind replaced"
            );
            self.add(item);
        }
    }

    /// The best `limit` Results for `query`, best first.
    ///
    /// A better Tier always ranks first; within a Tier, shorter names come
    /// first, then names in alphabetical order, then Items in the order they were added.
    /// Loose Results are returned only when no Item matches in a better Tier, so a
    /// limit is never filled up with them.
    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchResult<'_>> {
        let Some(query) = FoldedQuery::new(query) else {
            return Vec::new();
        };
        // There can never be more Results than Items, and a limit beyond that must
        // not size any allocation.
        let limit = limit.min(self.items.len());
        if limit == 0 {
            return Vec::new();
        }
        let chunks = self.items.len().div_ceil(ITEMS_PER_CHUNK);
        let best = (0..chunks)
            .into_par_iter()
            .with_min_len(MIN_CHUNKS_PER_TASK)
            .fold(
                || (Top::new(limit), vec![0; ITEMS_PER_CHUNK]),
                |(mut top, mut survivors), chunk| {
                    let start = chunk * ITEMS_PER_CHUNK;
                    let end = (start + ITEMS_PER_CHUNK).min(self.items.len());
                    // Collect the Items worth a closer look without a branch per Item:
                    // whether one passes is close to a coin toss for a short Query.
                    let masks = &self.masks[start..end];
                    let mut count = 0;
                    if top.worst_kept_tier() < Tier::WordPrefix {
                        // Only name matches are kept, so only names the Query starts matter.
                        let prefixes = &self.prefixes[start..end];
                        for (offset, (&mask, &prefix)) in masks.iter().zip(prefixes).enumerate() {
                            survivors[count] = offset as u32;
                            count += usize::from(
                                (mask & query.mask == query.mask)
                                    & (prefix & query.prefix_mask == query.prefix),
                            );
                        }
                    } else {
                        for (offset, &mask) in masks.iter().enumerate() {
                            survivors[count] = offset as u32;
                            count += usize::from(mask & query.mask == query.mask);
                        }
                    }
                    for &offset in &survivors[..count] {
                        self.consider(start + offset as usize, &query, &mut top);
                    }
                    (top, survivors)
                },
            )
            .map(|(top, _)| top)
            .reduce(|| Top::new(limit), |a, b| a.merge(b, self));
        best.into_sorted()
            .into_iter()
            .map(|candidate| SearchResult {
                item: &self.items[candidate.index as usize],
                tier: candidate.tier,
            })
            .collect()
    }

    /// Offers Item `index`, which holds every character of the Query, to `top`
    /// if it matches the Query well enough to be kept.
    #[inline]
    fn consider(&self, index: usize, query: &FoldedQuery, top: &mut Top) {
        let length = self.lengths[index];
        let tier = match self.name_tier(index, query) {
            Some(tier) => tier,
            // Once only name matches are kept, nothing else is worth checking. This
            // test comes first because it rarely changes, so it costs no branch misses.
            None if top.worst_kept_tier() < Tier::WordPrefix => return,
            None => match top.worst_tier_worth_checking(length) {
                Some(worst) => match self.word_tier(index, query, worst) {
                    Some(tier) => tier,
                    None => return,
                },
                None => return,
            },
        };
        top.offer(
            Candidate {
                tier,
                length,
                index: index as u32,
            },
            self,
        );
    }

    /// ExactName or NamePrefix, if the whole Query starts Item `index`'s name.
    #[inline]
    fn name_tier(&self, index: usize, query: &FoldedQuery) -> Option<Tier> {
        if self.prefixes[index] & query.prefix_mask != query.prefix {
            return None;
        }
        let name = range(&self.text_bounds, index);
        let starts_with_query = if query.text.len() <= 8 {
            // The prefix key holds the Query's every byte; the name only has to be long enough.
            name.len() >= query.text.len()
        } else {
            self.text.as_bytes()[name.clone()].starts_with(query.text.as_bytes())
        };
        if !starts_with_query {
            None
        } else if name.len() == query.text.len() {
            Some(Tier::ExactName)
        } else {
            Some(Tier::NamePrefix)
        }
    }

    /// The best Tier from WordPrefix down to `worst` that Item `index` matches `query` with.
    /// `worst` is WordPrefix or worse.
    fn word_tier(&self, index: usize, query: &FoldedQuery, worst: Tier) -> Option<Tier> {
        let name = self.folded_name(index);
        let word_starts = &self.word_starts[range(&self.word_bounds, index)];
        // Every Query word occurs whole in the name for a WordPrefix or a Substring,
        // so the name must hold every pair of adjacent bytes in the Query's words.
        let has_pairs = self.pairs[index] & query.pairs == query.pairs;
        // A plain chain of tests: a table of checks compiles to an indirect jump that
        // mispredicts several times per Item.
        if has_pairs && query.starts_words_of(name, word_starts) {
            Some(Tier::WordPrefix)
        } else if worst < Tier::Initials {
            None
        } else if query.starts_initials_of(name, word_starts) {
            Some(Tier::Initials)
        } else if worst < Tier::Substring {
            None
        } else if has_pairs && query.is_inside(name) {
            Some(Tier::Substring)
        } else if worst < Tier::Loose {
            None
        } else if query.is_in_order_in(name) {
            Some(Tier::Loose)
        } else {
            None
        }
    }

    fn folded_name(&self, index: usize) -> &str {
        &self.text[range(&self.text_bounds, index)]
    }

    /// Ranked order: Tier, then length, then alphabetical, then the order Items were added.
    fn order(&self, a: &Candidate, b: &Candidate) -> Ordering {
        // The first eight bytes, read big-endian, order names as their text does
        // (a name that ends sooner is padded with zeros), so most ties are settled
        // without reading the folded text.
        let first_bytes = |c: &Candidate| self.prefixes[c.index as usize].swap_bytes();
        (a.tier, a.length, first_bytes(a))
            .cmp(&(b.tier, b.length, first_bytes(b)))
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
