//! The Keywords of Items other than Quicklinks, which keep their own (ADR 0020).
//!
//! A Keyword belongs to an Item known by its Kind and locator, as what is
//! learned does, and that Item is looked for in the index the same way before
//! each search. There are few, so each is matched, and those that match are
//! offered to the ranking besides what the scans of the names find.

use std::collections::HashMap;
use std::sync::Arc;

use crate::learned::{candidate, AppEntries, Found};
use crate::names::Names;
use crate::query::FoldedQuery;
use crate::top::Candidate;
use crate::{tier_of, Index, Kind, Tier};

/// One word that finds an Item, as a second name, and puts it first once typed
/// whole. A [`crate::Quicklink`] has its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keyword {
    /// The Kind of the Item.
    pub kind: Kind,
    /// Where the Item is, as its Results give it.
    pub locator: String,
    pub keyword: String,
}

/// The Keywords, and where each one's Item was last found.
#[derive(Debug, Default)]
pub(crate) struct Keywords {
    listed: Arc<Listed>,
    found: Vec<Found>,
}

#[derive(Debug, Default)]
struct Listed {
    keywords: Vec<Keyword>,
    /// The Keywords as second names, in the same order.
    names: Names,
}

/// The Keywords whose Items are in an index, by where those are.
pub(crate) struct Keyworded {
    listed: Arc<Listed>,
    /// The place of each Item's Keyword, by whether it is a file or folder and
    /// its entry among those or among the apps.
    places: HashMap<(bool, u32), usize>,
}

impl Keywords {
    pub fn new(keywords: Vec<Keyword>) -> Keywords {
        let mut names = Names::default();
        for keyword in &keywords {
            names.push(&keyword.keyword, 0, 0);
        }
        Keywords {
            found: vec![Found::Unknown; keywords.len()],
            listed: Arc::new(Listed { keywords, names }),
        }
    }

    /// The Keywords whose Items are in `index`. Of two for one Item the first
    /// counts.
    pub fn found_in(&mut self, index: &Index) -> Keyworded {
        let mut apps = AppEntries::default();
        let mut places = HashMap::new();
        for (place, (item, found)) in self.listed.keywords.iter().zip(&mut self.found).enumerate() {
            *found = found.look_again(item.kind, &item.locator, index, &mut apps);
            if let Some((is_file, entry)) = found.entry() {
                places.entry((is_file, entry)).or_insert(place);
            }
        }
        Keyworded {
            listed: Arc::clone(&self.listed),
            places,
        }
    }
}

impl Keyworded {
    /// The Keyword of entry `entry` of the files and folders, or of the apps.
    pub fn of(&self, is_file: bool, entry: u32) -> Option<&str> {
        let place = *self.places.get(&(is_file, entry))?;
        Some(&self.listed.keywords[place].keyword)
    }

    /// The Tier that Keyword matches `query` with, if it does.
    pub fn tier(&self, is_file: bool, entry: u32, query: &FoldedQuery) -> Option<Tier> {
        let place = *self.places.get(&(is_file, entry))?;
        tier_of(&self.listed.names, place, query)
    }

    /// Every Item whose Keyword matches `query`, with the better of the Tiers
    /// its name and its Keyword match with.
    pub fn matching(&self, index: &Index, query: &FoldedQuery) -> Vec<Candidate> {
        self.places
            .iter()
            .filter_map(|(&(is_file, entry), &place)| {
                let by_keyword = tier_of(&self.listed.names, place, query)?;
                let names = index.names_among(is_file);
                let tier = tier_of(names, entry as usize, query)
                    .map_or(by_keyword, |by_name| by_name.min(by_keyword));
                Some(candidate(names, entry as usize, tier))
            })
            .collect()
    }

    /// The Item whose Keyword is all of `query`. Of two with the same Keyword
    /// the first counts.
    pub fn called(&self, index: &Index, query: &FoldedQuery) -> Option<Candidate> {
        let (&(is_file, entry), _) = self
            .places
            .iter()
            .filter(|(_, &place)| self.listed.names.folded(place) == query.text)
            .min_by_key(|(_, &place)| place)?;
        let names = index.names_among(is_file);
        Some(candidate(names, entry as usize, Tier::ExactName))
    }

    /// Each folded Keyword, with whether its Item is a file or folder and its entry.
    pub fn folded(&self) -> impl Iterator<Item = (&str, bool, u32)> {
        self.places
            .iter()
            .map(|(&(is_file, entry), &place)| (self.listed.names.folded(place), is_file, entry))
    }
}
