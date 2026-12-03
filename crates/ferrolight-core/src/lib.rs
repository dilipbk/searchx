//! The Ferrolight core: everything that decides what a person sees for a Query.
//!
//! Terms such as Query, Item, Kind, Result and Tier are defined in `CONTEXT.md`
//! at the repository root.

mod disk;
mod files;
mod first_read;
mod fold;
mod indexer;
mod names;
mod query;
mod reconcile;
mod saved;
mod top;

use std::cmp::Ordering;
use std::io;
use std::path::Path;
use std::sync::atomic::Ordering as AtomicOrdering;
use std::sync::{Arc, Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::SystemTime;

use rayon::prelude::*;

use crate::files::{EntryKind, Files, FILE_KEY};
use crate::indexer::{Indexer, Shared};
use crate::names::{Names, HIDDEN};
use crate::query::FoldedQuery;
use crate::top::{Candidate, Top};

/// The category an Item belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    App,
    File,
    Folder,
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub kind: Kind,
    /// The Item's name, as a person sees it.
    pub name: String,
    /// Where the interface finds the Item to open it.
    pub locator: String,
    pub tier: Tier,
}

/// What the file index holds and what it is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IndexStatus {
    /// File Items in the index, links and packages included.
    pub files: usize,
    /// Folder Items in the index.
    pub folders: usize,
    pub state: IndexState,
    /// Folders whose contents could not be read, so are not in the index, as
    /// counted by the last reading of the whole folder.
    pub unreadable_folders: usize,
    /// Files and folders left out because their names are not valid Unicode, as
    /// counted by the last reading of the whole folder.
    pub non_unicode_names: usize,
    /// Whether the index started from a saved index rather than from nothing.
    pub loaded_saved_index: bool,
}

/// What the file index is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IndexState {
    /// No folder is being indexed.
    Idle = 0,
    /// The folder is being read, to build the index or catch up with the disk.
    Scanning = 1,
    /// The index is in line with the disk and follows changes as they happen.
    Watching = 2,
    /// Changes cannot be followed as they happen here, so the whole folder is
    /// read again every few minutes.
    NotWatching = 3,
}

/// Holds the Items and answers Queries over them.
///
/// A Core can be shared between threads: any number of searches run at once,
/// and a change holds the Core to itself only while it is written in. Indexing a
/// folder runs in the background, and stops when the Core is dropped.
#[derive(Debug, Default)]
pub struct Core {
    shared: Arc<Shared>,
    /// The background work of the indexed folder, if one is.
    indexer: Mutex<Option<Indexer>>,
}

/// Everything a Query is answered from.
#[derive(Debug, Default)]
pub(crate) struct Index {
    /// The apps, in the order they were added.
    apps: Names,
    app_locators: Vec<String>,
    /// The files and folders.
    files: Files,
}

/// Reads the index. A panic while the index was written in leaves it whole:
/// every change keeps it consistent between steps, so a poisoned lock is usable.
pub(crate) fn read_index(index: &RwLock<Index>) -> RwLockReadGuard<'_, Index> {
    index
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Writes in the index; see [`read_index`].
pub(crate) fn write_index(index: &RwLock<Index>) -> RwLockWriteGuard<'_, Index> {
    index
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Items are scanned in chunks of this many; each parallel task keeps one bounded
/// selection across all the chunks it scans, so it fills early and lets the task
/// skip the expensive checks.
const ITEMS_PER_CHUNK: usize = 16 * 1024;

/// Each parallel task scans at least this many chunks, so the selection it filled
/// in its first chunk lets it skip work in the rest.
const MIN_CHUNKS_PER_TASK: usize = 4;

/// The order key of every app: apps come first within a Tier. (Apps that match
/// with Initials or better also rank above every file and folder; see
/// [`Core::search`].)
const APP_KEY: u64 = 0;

impl Core {
    /// A Core holding no Items.
    pub fn new() -> Self {
        Self::default()
    }

    fn read(&self) -> RwLockReadGuard<'_, Index> {
        read_index(&self.shared.index)
    }

    fn write(&self) -> RwLockWriteGuard<'_, Index> {
        write_index(&self.shared.index)
    }

    /// Adds an app Item, folding its name once so every later Query can match it quickly.
    ///
    /// # Panics
    ///
    /// If the Item is not an app.
    pub fn add(&self, item: Item) {
        assert_eq!(item.kind, Kind::App, "Items added this way are apps");
        self.write().add_app(item);
    }

    /// Replaces every Item of `kind` with `items`, as when the installed apps are
    /// listed again. Items of other Kinds are kept.
    ///
    /// # Panics
    ///
    /// If an Item in `items` is not of `kind`, or `kind` is not App.
    pub fn replace(&self, kind: Kind, items: impl IntoIterator<Item = Item>) {
        assert_eq!(kind, Kind::App, "only apps are replaced this way");
        let items: Vec<Item> = items.into_iter().collect();
        for item in &items {
            assert_eq!(
                item.kind, kind,
                "every replacing Item is of the Kind replaced"
            );
        }
        let mut apps = Index::default();
        for item in items {
            apps.add_app(item);
        }
        let mut index = self.write();
        index.apps = apps.apps;
        index.app_locators = apps.app_locators;
    }

    /// Adds a file or folder Item at `path`, last modified at `modified`, as if it
    /// had been found on disk; if the index already holds one there, its
    /// modification time is updated instead. Its name is the last part of the
    /// path, and its locator the whole path.
    ///
    /// The folder it is in should be added first: if the index does not hold
    /// that folder, it becomes a place that holds Items without being one.
    /// A path whose name is not valid Unicode is not added.
    ///
    /// # Panics
    ///
    /// If `kind` is not File or Folder.
    pub fn add_path(&self, kind: Kind, path: &Path, modified: SystemTime) {
        let kind = match kind {
            Kind::File => EntryKind::File,
            Kind::Folder => EntryKind::Folder,
            Kind::App => panic!("only files and folders are added by path"),
        };
        let _changing = self.shared.lock_folder();
        self.write()
            .files
            .add_path(kind, path, files::seconds(modified));
        indexer::compact_if_needed(&self.shared.index);
    }

    /// Removes the file or folder Item at `path`, and everything inside it.
    /// Returns whether there was one.
    pub fn remove_path(&self, path: &Path) -> bool {
        let _changing = self.shared.lock_folder();
        let removed = self.write().files.remove_path(path);
        indexer::compact_if_needed(&self.shared.index);
        removed
    }

    /// Indexes every file and folder in the folder at `root`, and keeps the index
    /// in line with it until the Core is dropped or another folder is indexed.
    /// Locators start with `root` exactly as given.
    ///
    /// With a `data_dir`, a saved index of the same folder found there is loaded
    /// before this returns, so it can be searched at once, and the index is saved
    /// there now and then while it changes and when indexing stops. A saved index
    /// that is missing or cannot be used is never an error: the folder is then
    /// read from scratch.
    ///
    /// Everything else happens in the background: reading the folder (to build
    /// the index, or to catch up with what changed while nothing was running) and
    /// then following changes as they happen. [`Core::index_status`] tells which.
    /// When the index starts with nothing, the reading adds each folder's files
    /// and folders as soon as that folder is listed, so they are found while the
    /// rest is read; a catch-up after a saved index adds its changes at the end.
    /// Files and folders added with [`Core::add_path`] are forgotten.
    ///
    /// # Errors
    ///
    /// If `root` is not a folder that can be reached, or its path is not valid
    /// Unicode.
    pub fn index_folder(&self, root: &Path, data_dir: Option<&Path>) -> io::Result<()> {
        let mut indexer = self.indexer.lock().unwrap_or_else(|p| p.into_inner());
        // Stop the folder indexed before, saving its index.
        drop(indexer.take());
        *indexer = Some(self.shared.start(root, data_dir)?);
        Ok(())
    }

    /// Reads the whole indexed folder now and brings the index in line with it,
    /// returning once it is. The index does this by itself in the background;
    /// this is for when the caller must know it is done, as at start-up.
    pub fn reconcile(&self) {
        self.shared.reconcile();
    }

    /// Saves the file index to the data directory now.
    ///
    /// # Errors
    ///
    /// If no folder is indexed, it was indexed without a data directory, or the
    /// file could not be written.
    pub fn save_index(&self) -> io::Result<()> {
        self.shared.save()
    }

    /// What the file index holds and what it is doing.
    pub fn index_status(&self) -> IndexStatus {
        let (files, folders) = {
            let index = self.read();
            (index.files.files(), index.files.folders())
        };
        IndexStatus {
            files,
            folders,
            state: self.shared.state(),
            unreadable_folders: self.shared.unreadable_folders.load(AtomicOrdering::Relaxed),
            non_unicode_names: self.shared.non_unicode_names.load(AtomicOrdering::Relaxed),
            loaded_saved_index: self.shared.loaded_saved_index.load(AtomicOrdering::Relaxed),
        }
    }

    /// The best `limit` Results for `query`, best first.
    ///
    /// Apps come before files and folders: an app that matches with Initials or
    /// a better Tier ranks above every file and folder, whatever Tier they match
    /// with, and these apps are ranked by Tier among themselves. Everything else
    /// follows, a better Tier first, so an app that matches only by Substring or
    /// Loose ranks with the files and folders by Tier. Within a Tier, apps come
    /// first; then files and folders, the most recently modified first; then
    /// shorter names, then names in alphabetical order, then Items in the order
    /// they were added.
    ///
    /// Loose Results are returned only when no Item matches in a better Tier, so a
    /// limit is never filled up with them. An Item whose name starts with a dot is
    /// returned only when the Query starts with a dot too.
    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchResult> {
        let Some(query) = FoldedQuery::new(query) else {
            return Vec::new();
        };
        let index = self.read();
        // There can never be more Results than Items, and a limit beyond that must
        // not size any allocation.
        let limit = limit.min(index.apps.len() + index.files.len());
        if limit == 0 {
            return Vec::new();
        }
        // Apps and files are selected apart, then merged in ranked order. Within
        // either a better Tier always ranks first, which lets a scan skip work,
        // and an app that ranks above every file is kept however many files match
        // better than it.
        let apps = index.scan(&index.apps, &query, limit);
        let files = index.scan(&index.files.names, &query, limit);
        apps.merge(files, &index)
            .into_sorted()
            .into_iter()
            .map(|candidate| index.result(&candidate))
            .collect()
    }
}

impl Index {
    fn add_app(&mut self, item: Item) {
        self.apps.push(&item.name, APP_KEY, 0);
        self.app_locators.push(item.locator);
    }

    /// The best `limit` candidates among `names`.
    fn scan(&self, names: &Names, query: &FoldedQuery, limit: usize) -> Top {
        let chunks = names.len().div_ceil(ITEMS_PER_CHUNK);
        (0..chunks)
            .into_par_iter()
            .with_min_len(MIN_CHUNKS_PER_TASK)
            .fold(
                || (Top::new(limit), vec![0; ITEMS_PER_CHUNK]),
                |(mut top, mut survivors), chunk| {
                    let start = chunk * ITEMS_PER_CHUNK;
                    let end = (start + ITEMS_PER_CHUNK).min(names.len());
                    // Collect the Items worth a closer look without a branch per Item:
                    // whether one passes is close to a coin toss for a short Query.
                    let masks = &names.masks[start..end];
                    let mut count = 0;
                    if top.worst_kept_tier() < Tier::WordPrefix {
                        // Only name matches are kept, so only names the Query starts matter.
                        let prefixes = &names.prefixes[start..end];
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
                        self.consider(names, start + offset as usize, query, &mut top);
                    }
                    (top, survivors)
                },
            )
            .map(|(top, _)| top)
            .reduce(|| Top::new(limit), |a, b| a.merge(b, self))
    }

    /// Offers entry `index` of `names`, which holds every character of the Query,
    /// to `top` if it matches the Query well enough to be kept.
    #[inline]
    fn consider(&self, names: &Names, index: usize, query: &FoldedQuery, top: &mut Top) {
        if names.flags[index] & HIDDEN != 0 && !query.starts_with_dot {
            return;
        }
        let length = names.lengths[index];
        let key = names.keys[index];
        let tier = match name_tier(names, index, query) {
            Some(tier) => tier,
            // Once only name matches are kept, nothing else is worth checking. This
            // test comes first because it rarely changes, so it costs no branch misses.
            None if top.worst_kept_tier() < Tier::WordPrefix => return,
            None => match top.worst_tier_worth_checking(key, length) {
                Some(worst) => match word_tier(names, index, query, worst) {
                    Some(tier) => tier,
                    None => return,
                },
                None => return,
            },
        };
        top.offer(
            Candidate {
                tier,
                key,
                length,
                index: index as u32,
            },
            self,
        );
    }

    /// The store a candidate comes from.
    fn names_of(&self, candidate: &Candidate) -> &Names {
        if candidate.key & FILE_KEY == 0 {
            &self.apps
        } else {
            &self.files.names
        }
    }

    /// Ranked order: band (apps matching at Initials or better before everything
    /// else; see [`Candidate::band`]), then Tier, then key, then length, then
    /// alphabetical, then the order Items were added.
    pub(crate) fn order(&self, a: &Candidate, b: &Candidate) -> Ordering {
        let (names_a, names_b) = (self.names_of(a), self.names_of(b));
        // The first eight bytes, read big-endian, order names as their text does
        // (a name that ends sooner is padded with zeros), so most ties are settled
        // without reading the folded text.
        let first_bytes_a = names_a.prefixes[a.index as usize].swap_bytes();
        let first_bytes_b = names_b.prefixes[b.index as usize].swap_bytes();
        (a.band(), a.tier, a.key, a.length, first_bytes_a)
            .cmp(&(b.band(), b.tier, b.key, b.length, first_bytes_b))
            .then_with(|| {
                names_a
                    .folded(a.index as usize)
                    .cmp(names_b.folded(b.index as usize))
            })
            .then(a.index.cmp(&b.index))
    }

    fn result(&self, candidate: &Candidate) -> SearchResult {
        let index = candidate.index as usize;
        if candidate.key & FILE_KEY == 0 {
            SearchResult {
                kind: Kind::App,
                name: self.apps.name(index).to_string(),
                locator: self.app_locators[index].clone(),
                tier: candidate.tier,
            }
        } else {
            let entry = candidate.index;
            SearchResult {
                kind: self.files.kind(entry).kind(),
                name: self.files.name(entry).to_string(),
                locator: self.files.locator(entry),
                tier: candidate.tier,
            }
        }
    }
}

/// ExactName or NamePrefix, if the whole Query starts entry `index`'s name.
#[inline]
fn name_tier(names: &Names, index: usize, query: &FoldedQuery) -> Option<Tier> {
    if names.prefixes[index] & query.prefix_mask != query.prefix {
        return None;
    }
    let name = names.folded(index);
    let starts_with_query = if query.text.len() <= 8 {
        // The prefix key holds the Query's every byte; the name only has to be long enough.
        name.len() >= query.text.len()
    } else {
        name.as_bytes().starts_with(query.text.as_bytes())
    };
    if !starts_with_query {
        None
    } else if name.len() == query.text.len() {
        Some(Tier::ExactName)
    } else {
        Some(Tier::NamePrefix)
    }
}

/// The best Tier from WordPrefix down to `worst` that entry `index` matches `query` with.
/// `worst` is WordPrefix or worse.
fn word_tier(names: &Names, index: usize, query: &FoldedQuery, worst: Tier) -> Option<Tier> {
    let name = names.folded(index);
    let word_starts = names.word_starts(index);
    // Every Query word occurs whole in the name for a WordPrefix or a Substring,
    // so the name must hold every pair of adjacent bytes in the Query's words.
    let has_pairs = names.pairs[index] & query.pairs == query.pairs;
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
