//! The Ferrolight core: everything that decides what a person sees for a Query.
//!
//! Terms such as Query, Item, Kind, Result and Tier are defined in `CONTEXT.md`
//! at the repository root.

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
        let query = query.to_lowercase();
        self.items
            .iter()
            .filter(|item| item.name.to_lowercase() == query)
            .map(|item| SearchResult {
                item,
                tier: Tier::ExactName,
            })
            .take(limit)
            .collect()
    }
}
