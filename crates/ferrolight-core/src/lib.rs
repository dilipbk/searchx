//! The Ferrolight core: everything that decides what a person sees for a Query.
//!
//! Terms such as Query, Item, Kind, Result and Tier are defined in `CONTEXT.md`
//! at the repository root.

mod code;
mod correction;
mod disk;
mod files;
mod first_read;
mod fold;
mod indexer;
mod keywords;
mod learned;
mod names;
mod preview;
mod queries;
mod query;
mod quicklinks;
mod rank;
mod reconcile;
mod saved;
mod stored;
// Unit tests share the integration tests' helpers, which name this crate
// `ferrolight_core` as they would from outside it.
#[cfg(test)]
extern crate self as ferrolight_core;
#[cfg(test)]
#[path = "../tests/support/mod.rs"]
mod test_support;
mod top;
mod windows;

use std::cmp::Ordering;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::{Arc, Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::SystemTime;

use rayon::prelude::*;

use crate::files::{EntryKind, Files, FILE_KEY};
use crate::indexer::{Indexer, Shared};
use crate::keywords::{Keyworded, Keywords};
use crate::learned::{AppEntries, Found, Learning, Memory};
use crate::names::{
    class_of, is_item, Names, APP, AUDIO, CLASS, COMMAND, DEAD, DOCUMENT, FOLDER, HIDDEN, IMAGE,
    QUICKLINK, ROOT, SETTINGS_PAGE, SNIPPET, VIDEO,
};
use crate::queries::QueryHistory;
use crate::query::FoldedQuery;
use crate::quicklinks::Quicklinks;
use crate::top::{Candidate, Top};

pub use crate::code::{code_parts, CodeKind, CodePart};
pub use crate::disk::is_folder;
pub use crate::fold::has_words;
pub use crate::keywords::Keyword;
pub use crate::preview::{preview, Preview, Shows};
pub use crate::quicklinks::{same_keyword, split_keyword, Quicklink};
pub use crate::windows::{OpenWindow, OpenWindows, WindowPlace};

/// The category an Item belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    App,
    File,
    Folder,
    /// A page of the operating system's settings, such as Displays or Wi-Fi.
    /// Ranked like an app, but after apps; learned about like an app.
    SettingsPage,
    /// An action the interface performs when it is chosen, such as locking the
    /// screen. Ranked like a settings page, and learned about like an app; no
    /// Scope lists it.
    Command,
    /// An address a person saved, such as a web search or a page, found by its
    /// name or its Keyword. Ranked like a settings page, but first once its
    /// Keyword and its words are typed; learned about like an app.
    Quicklink,
    /// A text a person saved to paste, known by its name (ADR 0021). Ranked
    /// like a settings page, and learned about like an app.
    Snippet,
}

impl Kind {
    const ALL: [Kind; 7] = [
        Kind::App,
        Kind::File,
        Kind::Folder,
        Kind::SettingsPage,
        Kind::Command,
        Kind::Quicklink,
        Kind::Snippet,
    ];

    /// The word for this Kind in Ferrolight's own files.
    pub fn word(self) -> &'static str {
        match self {
            Kind::App => "app",
            Kind::File => "file",
            Kind::Folder => "folder",
            Kind::SettingsPage => "settings",
            Kind::Command => "command",
            Kind::Quicklink => "quicklink",
            Kind::Snippet => "snippet",
        }
    }

    /// The Kind `word` is for.
    pub fn from_word(word: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|kind| kind.word() == word)
    }

    /// Whether Items of this Kind are handed to the core as [`Item`]s, rather
    /// than found in the file index or, for Quicklinks, listed in the settings.
    fn is_handed_over(self) -> bool {
        matches!(
            self,
            Kind::App | Kind::SettingsPage | Kind::Command | Kind::Snippet
        )
    }
}

/// A type of file, told by its name's extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FileType {
    Video,
    Image,
    Audio,
    Document,
}

impl FileType {
    /// The type the extension of `name` says a file is, if one of these.
    pub fn of(name: &str) -> Option<FileType> {
        match class_of(name.to_lowercase().as_bytes()) {
            VIDEO => Some(FileType::Video),
            IMAGE => Some(FileType::Image),
            AUDIO => Some(FileType::Audio),
            DOCUMENT => Some(FileType::Document),
            _ => None,
        }
    }
}

/// What a Scope narrows a search to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    Apps,
    SettingsPages,
    Quicklinks,
    Snippets,
    /// Files, of any type, and never folders.
    Files,
    Folders,
    /// Files of one type; never a folder, whatever its name.
    FileType(FileType),
}

/// Which entries of one store a Scope lets through: those whose flags,
/// masked with `mask`, equal `value`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Filter {
    mask: u8,
    value: u8,
}

impl Filter {
    const ALL: Filter = Filter { mask: 0, value: 0 };
    const NONE: Filter = Filter { mask: 0, value: 1 };

    /// Apps, and nothing else.
    const APPS: Filter = Filter {
        mask: CLASS,
        value: APP,
    };
    /// Settings pages and Commands, and nothing else: the two classes among the
    /// apps whose first and last bits are set. Snippets and Quicklinks are matched
    /// apart.
    const AFTER_APPS: Filter = Filter {
        mask: SETTINGS_PAGE & COMMAND,
        value: SETTINGS_PAGE & COMMAND,
    };

    /// Snippets, and nothing else.
    const SNIPPETS: Filter = Filter {
        mask: CLASS,
        value: SNIPPET,
    };

    fn admits(self, flags: u8) -> bool {
        flags & self.mask == self.value
    }

    /// What both `self` and `other` let through.
    fn and(self, other: Filter) -> Filter {
        let overlap = self.mask & other.mask;
        if self == Filter::NONE
            || other == Filter::NONE
            || (self.value ^ other.value) & overlap != 0
        {
            Filter::NONE
        } else {
            Filter {
                mask: self.mask | other.mask,
                value: self.value | other.value,
            }
        }
    }
}

/// The filters a Scope, or none, sets on the apps and on the files and folders.
fn filters(scope: Option<Scope>) -> (Filter, Filter) {
    let class = |value| Filter { mask: CLASS, value };
    match scope {
        None => (Filter::ALL, Filter::ALL),
        Some(Scope::Apps) => (class(APP), Filter::NONE),
        Some(Scope::SettingsPages) => (class(SETTINGS_PAGE), Filter::NONE),
        Some(Scope::Quicklinks) => (class(QUICKLINK), Filter::NONE),
        Some(Scope::Snippets) => (Filter::SNIPPETS, Filter::NONE),
        Some(Scope::Files) => (
            Filter::NONE,
            Filter {
                mask: FOLDER,
                value: 0,
            },
        ),
        Some(Scope::Folders) => (
            Filter::NONE,
            Filter {
                mask: FOLDER,
                value: FOLDER,
            },
        ),
        Some(Scope::FileType(file_type)) => (
            Filter::NONE,
            Filter {
                mask: FOLDER | CLASS,
                value: match file_type {
                    FileType::Video => VIDEO,
                    FileType::Image => IMAGE,
                    FileType::Audio => AUDIO,
                    FileType::Document => DOCUMENT,
                },
            },
        ),
    }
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
    /// Every Query word, in any order, abbreviates part of the name: it starts
    /// where a word of the name starts, and each next letter comes at most three
    /// letters after the one before it or starts a later word.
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

/// The Results found for a Query, and the Correction they were found for in
/// its place, if one was (ADR 0009).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Corrected {
    pub results: Vec<SearchResult>,
    /// The spelling searched for in place of the Query typed, folded.
    pub correction: Option<String>,
}

/// One Result for a Query: the Item it points at, the Tier it matched with,
/// and why it is ranked where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchResult {
    pub kind: Kind,
    /// The Item's name, as a person sees it.
    pub name: String,
    /// Where the interface finds the Item to open it.
    pub locator: String,
    /// How well its name matches the Query; none for an Item listed with
    /// nothing typed, and for a Quicklink found with words for it.
    pub tier: Option<Tier>,
    pub why: Why,
    /// The Item's Keyword, if it has one.
    pub keyword: Option<String>,
    /// The words typed after the Keyword of a Quicklink that takes them, as
    /// they were typed. They are never to be recorded.
    pub words: Option<String>,
}

/// Why a Result is ranked where it is, beyond how well it matches.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Why {
    /// The Pick that put it where it is, if one did.
    pub picked: Option<Picked>,
    /// Whether it was opened before: Results opened before lead the ones that
    /// match as well and were not, the more often and recently the higher.
    pub opened_before: bool,
    /// How its Kind placed it among Results that match differently.
    pub order: KindOrder,
    /// Whether it is first for its Keyword: typed whole, and for a Quicklink
    /// that takes words, with some after it.
    pub by_keyword: bool,
}

/// A Pick that put a Result where it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Picked {
    /// It was chosen for this very Query, so it comes first, above better matches.
    ThisQuery,
    /// It was chosen for this shorter Query (folded), which the Query typed
    /// starts with, so it leads the Results that match as well.
    ShorterQuery(String),
}

/// How a Result's Kind placed it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum KindOrder {
    /// Its Kind did not move it past a Result that matches better or as well.
    #[default]
    Usual,
    /// An app above settings pages, Commands, files or folders that match
    /// better, or a settings page or Command above files or folders that match
    /// better, because apps that match by their name, a prefix, the start of a
    /// word or their initials come first, then settings pages and Commands
    /// that match so.
    AppsFirst,
    /// Most Picks are of files and folders, so they come before apps that
    /// match as well and apps are not lifted above them: this is a file or
    /// folder ahead of such an app, or an app behind such a file or folder.
    FilesFirst,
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
    /// What is learned from what is chosen. Taken after the index, never
    /// before it.
    memory: Mutex<Memory>,
    /// The Keywords of Items other than Quicklinks. Taken after the index, never
    /// before it.
    keywords: Mutex<Keywords>,
    /// The Queries Results were chosen for.
    queries: Mutex<QueryHistory>,
    /// The last Correction used: the folded Query typed and the spelling
    /// searched for in its place, so choosing a Result for it records that
    /// spelling in the Query History.
    last_correction: Mutex<Option<(String, String)>>,
}

/// Everything a Query is answered from.
#[derive(Debug, Default)]
pub(crate) struct Index {
    /// The apps, in the order they were added.
    apps: Names,
    app_locators: Vec<String>,
    /// Changes whenever the apps are listed again, which numbers them anew.
    apps_epoch: u64,
    /// Changes whenever an app is added or the apps are listed again.
    apps_changes: u64,
    /// The Quicklinks, which are among the apps too, one after another.
    quicklinks: Quicklinks,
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
/// with Initials or better also rank above every settings page, Command, file
/// and folder; see [`Core::search`].)
pub(crate) const APP_KEY: u64 = 0;

/// The order key of every settings page and Command: after apps within a Tier,
/// before files and folders. (Those that match with Initials or better also
/// rank above every file and folder; see [`Core::search`].)
pub(crate) const AFTER_APPS_KEY: u64 = 1;

impl Core {
    /// A Core holding no Items. The first one made names the threads the
    /// cores share out their work on, so a reading of the app's threads says
    /// what ran (#219); the pool is started then rather than at the first
    /// search.
    pub fn new() -> Self {
        // Fails only once the pool is running, named by an earlier Core or not.
        let _ = rayon::ThreadPoolBuilder::new()
            .thread_name(|index| format!("ferrolight-pool-{index}"))
            .build_global();
        Self::default()
    }

    fn read(&self) -> RwLockReadGuard<'_, Index> {
        read_index(&self.shared.index)
    }

    fn write(&self) -> RwLockWriteGuard<'_, Index> {
        write_index(&self.shared.index)
    }

    /// What is learned. A panic while it was written in leaves it whole enough
    /// to use, so a poisoned lock is used.
    fn memory(&self) -> MutexGuard<'_, Memory> {
        self.memory
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// The Query History; see [`Core::memory`].
    fn queries(&self) -> MutexGuard<'_, QueryHistory> {
        self.queries
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Adds an app or settings page Item, folding its name once so every later
    /// Query can match it quickly.
    ///
    /// # Panics
    ///
    /// If the Item is not an app, a settings page, a Command or a Snippet.
    pub fn add(&self, item: Item) {
        assert!(
            item.kind.is_handed_over(),
            "Items added this way are apps, settings pages, Commands and Snippets"
        );
        self.write().add_app(item);
    }

    /// Replaces every Item of `kind` with `items`, as when the installed apps,
    /// the settings pages or the Commands are listed again, or the Snippets are
    /// changed in the settings. Items of other
    /// Kinds are kept.
    ///
    /// # Panics
    ///
    /// If an Item in `items` is not of `kind`, or `kind` is not App,
    /// SettingsPage, Command or Snippet.
    pub fn replace(&self, kind: Kind, items: impl IntoIterator<Item = Item>) {
        assert!(
            kind.is_handed_over(),
            "only apps, settings pages, Commands and Snippets are replaced this way"
        );
        let items: Vec<Item> = items.into_iter().collect();
        for item in &items {
            assert_eq!(
                item.kind, kind,
                "every replacing Item is of the Kind replaced"
            );
        }
        let mut index = self.write();
        let mut listed = index.items_but(kind);
        listed.extend(items);
        let quicklinks = std::mem::take(&mut index.quicklinks);
        index.list_apps(listed, quicklinks.links);
    }

    /// Replaces every Quicklink with `quicklinks`, as when they are changed in
    /// the settings. Of two with the same Keyword the first counts.
    pub fn replace_quicklinks(&self, quicklinks: Vec<Quicklink>) {
        let mut index = self.write();
        if index.quicklinks.links != quicklinks {
            let kept = index.items_but(Kind::Quicklink);
            index.list_apps(kept, quicklinks);
        }
    }

    /// Replaces the Keywords of every Item but the Quicklinks, as when they are
    /// changed in the settings. One whose Item is not in the index finds nothing
    /// until it is. Of two with the same Keyword the first counts, and a
    /// Quicklink's before them.
    pub fn set_keywords(&self, keywords: Vec<Keyword>) {
        *self.keywords() = Keywords::new(keywords);
    }

    fn keywords(&self) -> MutexGuard<'_, Keywords> {
        self.keywords
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Whether each of `items`, a Kind and a locator, is gone: not among the
    /// Items, though those of its Kind are listed. Before the apps have been
    /// handed over, or while the files are being read, nothing is gone.
    pub fn are_gone(&self, items: &[(Kind, &str)]) -> Vec<bool> {
        let reading = self.index_status().state == IndexState::Scanning;
        let index = self.read();
        let listed = |kind: Kind| match kind {
            Kind::File | Kind::Folder => !reading && index.files.len() > 0,
            _ => (0..index.apps.len()).any(|entry| index.app_kind(entry) == kind),
        };
        let mut apps = AppEntries::default();
        items
            .iter()
            .map(|&(kind, locator)| {
                let found = Found::Unknown.look_again(kind, locator, &index, &mut apps);
                found.entry().is_none() && listed(kind)
            })
            .collect()
    }

    /// The Item of `kind` at `locator`, with no Tier, if it is in the index.
    pub fn item_at(&self, kind: Kind, locator: &str) -> Option<SearchResult> {
        let index = self.read();
        let found = Found::Unknown.look_again(kind, locator, &index, &mut AppEntries::default());
        let (is_file, entry) = found.entry()?;
        let names = index.names_among(is_file);
        let candidate = learned::candidate(names, entry as usize, Tier::ExactName);
        let keywords = self.keywords().found_in(&index);
        Some(index.result(&candidate, None, Why::default(), &keywords))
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
            Kind::App | Kind::SettingsPage | Kind::Command | Kind::Quicklink | Kind::Snippet => {
                panic!("only files and folders are added by path")
            }
        };
        let _changing = self.shared.lock_folders();
        self.write()
            .files
            .add_path(kind, path, files::seconds(modified));
        indexer::compact_if_needed(&self.shared.index);
    }

    /// Removes the file or folder Item at `path`, and everything inside it.
    /// Returns whether there was one.
    pub fn remove_path(&self, path: &Path) -> bool {
        let _changing = self.shared.lock_folders();
        let removed = self.write().files.remove_path(path);
        indexer::compact_if_needed(&self.shared.index);
        removed
    }

    /// Indexes every file and folder in the folder at `root`, and keeps the index
    /// in line with it until the Core is dropped or other folders are indexed.
    /// The same as [`Core::index_folders`] with `root` alone and nothing excluded,
    /// except that `root` is not an Item, as the home folder is not.
    ///
    /// # Errors
    ///
    /// If `root` is not a folder that can be reached, or its path is not valid
    /// Unicode.
    pub fn index_folder(&self, root: &Path, data_dir: Option<&Path>) -> io::Result<()> {
        self.index_folders_and_drives(Some(root), &[root.to_path_buf()], &[], &[], data_dir)
    }

    /// Indexes every file and folder in each of the folders at `roots`, leaving
    /// out each folder or file at `excluded` and everything inside it, and keeps
    /// the index in line with them until the Core is dropped or other folders are
    /// indexed. Locators start with a root exactly as given. A root that cannot
    /// be reached (such as a drive that is not connected), whose path is not
    /// valid Unicode, or that is excluded, is skipped; one inside another root is
    /// indexed with it, once. Each root is a folder Item too, while it is there.
    ///
    /// With a `data_dir`, a saved index found there is loaded before this
    /// returns, so it can be searched at once: of each root it holds, with what is
    /// excluded now left out. The index is saved there now and then while
    /// files and folders come and go, and when indexing stops. A saved index that is missing or cannot
    /// be used is never an error: the folders are then read from scratch, as is a
    /// root the saved index does not hold.
    ///
    /// Everything else happens in the background: reading the folders (to build
    /// the index, or to catch up with what changed while nothing was running) and
    /// then following changes as they happen. [`Core::index_status`] tells which.
    /// When a folder starts with nothing, the reading adds each folder's files
    /// and folders as soon as that folder is listed, so they are found while the
    /// rest is read; a catch-up after a saved index adds its changes at the end.
    /// Files and folders added with [`Core::add_path`] are forgotten.
    ///
    /// # Errors
    ///
    /// If no root can be indexed. Whatever was indexed before is then no longer
    /// indexed.
    pub fn index_folders(
        &self,
        roots: &[PathBuf],
        excluded: &[PathBuf],
        data_dir: Option<&Path>,
    ) -> io::Result<()> {
        self.index_folders_and_drives(None, roots, &[], excluded, data_dir)
    }

    /// As [`Core::index_folders`], and each of the computer's built-in drives at
    /// `drives` after them, so that what the person keeps outside `roots` is
    /// found too. More is skipped in a drive: Windows' own folders, those
    /// programs are installed in and game libraries. A root inside a drive is
    /// still read by itself, before it. A drive that is a root, or inside one, is
    /// indexed as that; one macOS starts up from is left out.
    ///
    /// The one of `roots` that is `home`, the person's home folder, is not an
    /// Item, nor is a drive.
    ///
    /// # Errors
    ///
    /// As for [`Core::index_folders`], when no drive can be indexed either.
    pub fn index_folders_and_drives(
        &self,
        home: Option<&Path>,
        roots: &[PathBuf],
        drives: &[PathBuf],
        excluded: &[PathBuf],
        data_dir: Option<&Path>,
    ) -> io::Result<()> {
        let mut indexer = self.indexer.lock().unwrap_or_else(|p| p.into_inner());
        // Stop the folders indexed before, saving their index.
        drop(indexer.take());
        *indexer = Some(self.shared.start(home, roots, drives, excluded, data_dir)?);
        Ok(())
    }

    /// Reads every indexed folder whole now and brings the index in line with it,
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

    /// The best `limit` Results for `query`, best first, ranked by how well
    /// they match and by what was learned from what was chosen (see
    /// [`Core::record_pick`]).
    ///
    /// Apps come first, then settings pages and Commands, then files and
    /// folders: an app that matches with Initials or a better Tier ranks above
    /// every settings page, Command, file and folder, whatever Tier they match
    /// with, and these apps are ranked by Tier among themselves. Next come the
    /// settings pages and Commands that match with Initials or better, ranked
    /// by Tier among themselves. Everything else follows, a better Tier first,
    /// so an app, settings page or Command that matches only by Substring or
    /// Loose ranks with the files and folders by Tier. Within a Tier, apps come
    /// first, then settings pages and Commands; then files and folders, the
    /// most recently modified first; then shorter names, then names in
    /// alphabetical order, then Items in the order they were added.
    ///
    /// What is learned reorders this only within a Tier, except a Pick for
    /// this very Query: Items picked for it come first, the one chosen last
    /// first. Within a Tier, an Item picked for a shorter Query this one starts
    /// with comes first (the longest such Query first), then Items opened
    /// before, by Frecency. When Affinity puts files and folders first, they
    /// come before apps, settings pages and Commands within each Tier, and
    /// none of these are lifted above them or above one another.
    ///
    /// Loose Results are returned only when no Item matches in a better Tier,
    /// so a limit is never filled up with them, unless picked for this very
    /// Query. An Item whose name starts with a dot is returned only when the
    /// Query starts with a dot too.
    ///
    /// With nothing typed (an empty or blank Query), the Items opened most are
    /// returned, by Frecency, best first, with no Tier; none until something
    /// was chosen. Items whose name starts with a dot are left out then.
    pub fn search(&self, query: &str, limit: usize) -> Vec<SearchResult> {
        self.search_in(query, None, limit)
    }

    /// The best `limit` Results for `query` within `scope`, ranked as by
    /// [`Core::search`]; with no Scope, the same as it. Items outside the Scope
    /// are never found, whatever was learned about them, and a Loose match is
    /// left out only for a better match within the Scope.
    ///
    /// An Item with a Keyword is matched by its name and by its Keyword,
    /// whichever matches better, and ranks as its Kind does; a Quicklink with the
    /// settings pages and Commands. One whose Keyword is the whole Query comes
    /// before everything, Picks too (ADR 0020). A Quicklink that takes words does
    /// so once some follow its Keyword, and then after the Items picked for this
    /// very Query.
    ///
    /// With nothing typed, a Scope lists its Items: the ones opened most first,
    /// by Frecency, then the rest, apps and settings pages in alphabetical
    /// order, files and folders the most recently changed first. Items whose
    /// name starts with a dot are left out then. All have no Tier.
    pub fn search_in(&self, query: &str, scope: Option<Scope>, limit: usize) -> Vec<SearchResult> {
        let typed = query;
        let Some(query) = FoldedQuery::new(query) else {
            return match scope {
                None => self.frequent(limit),
                Some(scope) => self.browse(scope, limit),
            };
        };
        let (apps_filter, files_filter) = filters(scope);
        let index = self.read();
        // There can never be more Results than Items, and a limit beyond that must
        // not size any allocation.
        let limit = limit.min(index.apps.len() + index.files.len());
        if limit == 0 {
            return Vec::new();
        }
        let keywords = self.keywords().found_in(&index);
        let (learned, files_first) = {
            let mut memory = self.memory();
            let learned = memory.matching(&index, &keywords, &query);
            (
                learned,
                memory.files_first(files::seconds(SystemTime::now())),
            )
        };
        // What is offered to the ranking besides what the scans find.
        let mut besides: Vec<(Candidate, Option<Learning>)> = learned
            .into_iter()
            .map(|(candidate, learning)| (candidate, Some(learning)))
            .collect();
        let by_keyword = keywords.matching(&index, &query).into_iter();
        besides.extend(by_keyword.map(|candidate| (candidate, None)));
        besides.retain(|(candidate, _)| index.admits(candidate, apps_filter, files_filter));
        // Apps, settings pages and Commands, and files are selected apart, then
        // ranked together. Within each a better Tier always ranks first, which
        // lets a scan skip work, and an app that ranks above every settings page
        // and file is kept however many of them match better than it.
        let apps = index
            .scan(
                &index.apps,
                &query,
                limit,
                apps_filter.and(Filter::APPS),
                false,
            )
            .merge(
                index.scan(
                    &index.apps,
                    &query,
                    limit,
                    apps_filter.and(Filter::AFTER_APPS),
                    false,
                ),
                &index,
            )
            .merge(
                index.scan(
                    &index.apps,
                    &query,
                    limit,
                    apps_filter.and(Filter::SNIPPETS),
                    false,
                ),
                &index,
            )
            .merge(index.scan_quicklinks(&query, limit, apps_filter), &index);
        // Beside a better match no Loose one is ranked, so none is looked for.
        // One picked for this very Query is, and is among those offered besides.
        let found_better = apps.keeps_better_than_loose()
            || besides
                .iter()
                .any(|(candidate, _)| candidate.tier < Tier::Loose);
        let files = index.scan(
            &index.files.names,
            &query,
            limit,
            files_filter,
            found_better,
        );
        let mut results = rank::rank(&index, apps, files, besides, files_first, limit)
            .into_iter()
            .map(|(candidate, why)| index.result(&candidate, Some(candidate.tier), why, &keywords))
            .collect();
        if index.lead_with_quicklink(&mut results, typed, apps_filter, limit) {
            return results;
        }
        if let Some(called) = keywords.called(&index, &query) {
            if index.admits(&called, apps_filter, files_filter) {
                let mut first = index.result(&called, Some(called.tier), Why::default(), &keywords);
                let is_it = |result: &SearchResult| {
                    result.kind == first.kind && result.locator == first.locator
                };
                if let Some(found) = results.iter().position(is_it) {
                    first.why = results.remove(found).why;
                }
                first.why.by_keyword = true;
                results.insert(0, first);
                results.truncate(limit);
            }
        }
        results
    }

    /// The best `limit` Results for `query` within `scope`, as
    /// [`Core::search_in`] finds them, unless they hold nothing solid: then,
    /// if a Correction of the Query finds something solid, its Results in their
    /// place, with the Correction (ADR 0009).
    ///
    /// Solid is a Result that matches better than Loose, was picked for this
    /// very Query or is first for its Keyword. A Correction changes the one
    /// word of the Query that begins no word of the names of the apps, settings
    /// pages, Commands and Quicklinks, of the Items opened before, of every
    /// Keyword, or of past Queries, by at most one edit for a word of 4 to 7
    /// characters and two for 8 or more. It is used only if its Results hold
    /// an app, settings page, Command or Quicklink, or an Item opened before or
    /// with a Keyword, that matches better than Loose. Within a Scope only its own Items
    /// supply spellings, and a Scope of files or folders is never corrected.
    pub fn search_correcting(&self, query: &str, scope: Option<Scope>, limit: usize) -> Corrected {
        let results = self.search_in(query, scope, limit);
        let better_than_loose =
            |result: &SearchResult| result.tier.is_some_and(|tier| tier < Tier::Loose);
        let solid = |result: &SearchResult| {
            better_than_loose(result)
                || result.why.picked == Some(Picked::ThisQuery)
                || result.why.by_keyword
        };
        if results.iter().any(solid) {
            return Corrected {
                results,
                correction: None,
            };
        }
        let Some(spelling) = self.correction(query, scope) else {
            return Corrected {
                results,
                correction: None,
            };
        };
        let mut corrected = self.search_in(&spelling, scope, limit);
        // A Keyword that was not typed takes no words.
        corrected.retain(|result| result.words.is_none());
        let known = |result: &SearchResult| {
            better_than_loose(result)
                && (!matches!(result.kind, Kind::File | Kind::Folder)
                    || result.why.opened_before
                    || result.keyword.is_some())
        };
        if !corrected.iter().any(known) {
            return Corrected {
                results,
                correction: None,
            };
        }
        *self
            .last_correction
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) =
            Some((fold::fold_query(query), spelling.clone()));
        Corrected {
            results: corrected,
            correction: Some(spelling),
        }
    }

    /// The spelling to search for in place of `query` within `scope`; see
    /// [`Core::search_correcting`].
    fn correction(&self, query: &str, scope: Option<Scope>) -> Option<String> {
        if matches!(
            scope,
            Some(Scope::Files | Scope::Folders | Scope::FileType(_))
        ) {
            return None;
        }
        let query = FoldedQuery::new(query)?;
        let (apps_filter, files_filter) = filters(scope);
        // The words are borrowed from the index and the Query History, so both
        // are held until the spelling is chosen. The index is always taken
        // before the Query History, and nothing holds the Query History while
        // taking the index.
        let index = self.read();
        let keywords = self.keywords().found_in(&index);
        let frequent = self.memory().frequent(&index);
        let queries = scope.is_none().then(|| self.queries());
        let mut vocabulary = correction::Vocabulary::default();
        for entry in 0..index.apps.len() {
            let flags = index.apps.flags[entry];
            if flags & (HIDDEN | DEAD | ROOT) == 0 && apps_filter.admits(flags) {
                vocabulary.add(index.apps.folded(entry), 0.0);
                if let Some(keyword) = index.quicklinks.keyword(entry) {
                    vocabulary.add(keyword, 0.0);
                }
            }
        }
        for (candidate, frecency) in frequent {
            if index.admits(&candidate, apps_filter, files_filter) {
                vocabulary.add(
                    index.names_of(&candidate).folded(candidate.index as usize),
                    frecency,
                );
            }
        }
        for (folded, is_file, entry) in keywords.folded() {
            let filter = if is_file { files_filter } else { apps_filter };
            if filter.admits(index.names_among(is_file).flags[entry as usize]) {
                vocabulary.add(folded, 0.0);
            }
        }
        for folded in queries.iter().flat_map(|queries| queries.folded()) {
            vocabulary.add(folded, 0.0);
        }
        let words: Vec<&str> = query.text.split(' ').collect();
        correction::correct(&words, &vocabulary)
    }

    /// The `limit` Items opened most, by Frecency, best first.
    fn frequent(&self, limit: usize) -> Vec<SearchResult> {
        let index = self.read();
        let keywords = self.keywords().found_in(&index);
        let mut frequent = self.memory().frequent(&index);
        frequent.sort_by(|(a, a_frecency), (b, b_frecency)| {
            b_frecency
                .total_cmp(a_frecency)
                .then_with(|| index.usual_order(a, b))
        });
        frequent.truncate(limit);
        let why = Why {
            opened_before: true,
            ..Why::default()
        };
        frequent
            .into_iter()
            .map(|(candidate, _)| index.result(&candidate, None, why.clone(), &keywords))
            .collect()
    }

    /// The Items of `scope` with nothing typed: the `limit` opened most, by
    /// Frecency, then the rest; see [`Core::search_in`].
    fn browse(&self, scope: Scope, limit: usize) -> Vec<SearchResult> {
        let (apps_filter, files_filter) = filters(Some(scope));
        let index = self.read();
        let limit = limit.min(index.apps.len() + index.files.len());
        let keywords = self.keywords().found_in(&index);
        let mut frequent = self.memory().frequent(&index);
        frequent.retain(|(candidate, _)| index.admits(candidate, apps_filter, files_filter));
        frequent.sort_by(|(a, a_frecency), (b, b_frecency)| {
            b_frecency
                .total_cmp(a_frecency)
                .then_with(|| index.usual_order(a, b))
        });
        frequent.truncate(limit);
        let rest = if apps_filter == Filter::NONE {
            index
                .scan_all(&index.files.names, files_filter, limit)
                .into_sorted()
        } else {
            let mut apps: Vec<Candidate> = (0..index.apps.len())
                .filter(|&entry| {
                    let flags = index.apps.flags[entry];
                    flags & (HIDDEN | DEAD) == 0 && apps_filter.admits(flags)
                })
                .map(|entry| Candidate {
                    tier: Tier::ExactName,
                    key: index.apps.keys[entry],
                    length: index.apps.lengths[entry],
                    index: entry as u32,
                })
                .collect();
            apps.sort_by(|a, b| {
                index
                    .apps
                    .folded(a.index as usize)
                    .cmp(index.apps.folded(b.index as usize))
                    .then(a.index.cmp(&b.index))
            });
            apps
        };
        let opened = Why {
            opened_before: true,
            ..Why::default()
        };
        let mut listed: Vec<SearchResult> = frequent
            .iter()
            .map(|(candidate, _)| index.result(candidate, None, opened.clone(), &keywords))
            .collect();
        for candidate in rest {
            if listed.len() >= limit {
                break;
            }
            let is_frequent = frequent.iter().any(|(kept, _)| {
                kept.index == candidate.index && (kept.key & FILE_KEY) == (candidate.key & FILE_KEY)
            });
            if !is_frequent {
                listed.push(index.result(&candidate, None, Why::default(), &keywords));
            }
        }
        listed
    }

    /// Keeps what is learned in the folder at `data_dir`, created when first
    /// written, and loads what was kept there, in place of anything learned
    /// so far. A file there that is missing or damaged counts as nothing
    /// learned. Without a data directory, what is learned is used but not kept.
    pub fn set_data_directory(&self, data_dir: &Path) {
        *self.memory() = Memory::open(data_dir);
        *self.queries() = QueryHistory::open(data_dir);
    }

    /// Records that the Item of `kind` at `locator` (as a Result gave it) was
    /// chosen at `at` for `query`, and saves what is learned.
    ///
    /// It counts toward the Item's Frecency, and is a Pick for the Query unless
    /// the Query is empty or blank; the Query is also recorded in the Query
    /// History (see [`Core::record_query`]). The Query is folded as for a search, so the
    /// Pick counts for it however it is written. At most 1,000 Items and 1,000
    /// Picks are kept: past that the least used Items and the Picks chosen
    /// longest ago are forgotten, and an Item whose Frecency has faded for about
    /// 100 days is forgotten with its Picks.
    ///
    /// # Errors
    ///
    /// If what is learned could not be saved in the data directory; it is
    /// still used until the Core is dropped.
    pub fn record_pick(
        &self,
        query: &str,
        kind: Kind,
        locator: &str,
        at: SystemTime,
    ) -> io::Result<()> {
        let at = files::seconds(at);
        let folded = fold::fold_query(query);
        // A Result found by a Correction teaches the typed Query, but the
        // history keeps the spelling, so no Suggestion offers a typo back.
        let history = match &*self
            .last_correction
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
        {
            Some((typed, spelling)) if *typed == folded => spelling.clone(),
            _ => query.to_owned(),
        };
        let learned = self.memory().record(folded, kind, locator, at);
        let recorded = self.queries().record(&history, at);
        learned.and(recorded)
    }

    /// Records in the Query History that a Result was chosen for `query` at
    /// `at`, as when an answer is copied, and saves it. A blank Query is not
    /// recorded, nor anything while remembering is paused. At most 500 Queries
    /// are kept; past that the least used are forgotten, and one unused for
    /// about 100 days fades out by itself.
    ///
    /// # Errors
    ///
    /// If the history could not be saved; it is still used until the Core is
    /// dropped.
    pub fn record_query(&self, query: &str, at: SystemTime) -> io::Result<()> {
        self.queries().record(query, files::seconds(at))
    }

    /// Past Queries in the Query History that start with `typed` and are longer
    /// than it, ignoring case, accents and repeated spaces, as Suggestions: the
    /// most used first, then the most recent; at most `limit`. Each is written
    /// as it was last typed.
    pub fn suggestions(&self, typed: &str, limit: usize) -> Vec<String> {
        self.queries().suggestions(typed, limit)
    }

    /// Forgets `query` from the Query History, however it is written, and
    /// saves; returns whether it was kept.
    ///
    /// # Errors
    ///
    /// If the history could not be saved.
    pub fn forget_query(&self, query: &str) -> io::Result<bool> {
        self.queries().forget(query)
    }

    /// Forgets every Query in the Query History, and saves.
    ///
    /// # Errors
    ///
    /// If the history could not be saved.
    pub fn clear_query_history(&self) -> io::Result<()> {
        self.queries().clear()
    }

    /// Pauses recording Queries, or takes it up again, and saves the choice.
    /// While paused, Queries recorded before are still suggested.
    ///
    /// # Errors
    ///
    /// If the history could not be saved; the choice holds until the Core is
    /// dropped.
    pub fn set_query_history_paused(&self, paused: bool) -> io::Result<()> {
        self.queries().set_paused(paused)
    }

    pub fn query_history_paused(&self) -> bool {
        self.queries().paused()
    }

    /// Forgets the Pick of the Item of `kind` at `locator` for `query`, and
    /// saves; returns whether there was one. The Frecency the Pick added stays.
    ///
    /// # Errors
    ///
    /// If what is learned could not be saved in the data directory.
    pub fn forget_pick(&self, query: &str, kind: Kind, locator: &str) -> io::Result<bool> {
        self.memory()
            .forget_pick(&fold::fold_query(query), kind, locator)
    }

    /// Forgets everything learned about the Item of `kind` at `locator`: its
    /// Frecency and every Pick of it, so it is no longer listed with nothing
    /// typed and ranks as if never opened. Saves, and returns whether anything
    /// was learned about it.
    ///
    /// # Errors
    ///
    /// If what is learned could not be saved in the data directory.
    pub fn forget_item(&self, kind: Kind, locator: &str) -> io::Result<bool> {
        self.memory().forget_item(kind, locator)
    }

    /// Forgets everything learned (every Pick, Frecency and so Affinity), and
    /// saves.
    ///
    /// # Errors
    ///
    /// If the data directory could not be written.
    pub fn forget_learned(&self) -> io::Result<()> {
        self.memory().forget_all()
    }
}

impl Index {
    fn add_app(&mut self, item: Item) {
        let (key, class) = match item.kind {
            Kind::SettingsPage => (AFTER_APPS_KEY, SETTINGS_PAGE),
            Kind::Command => (AFTER_APPS_KEY, COMMAND),
            Kind::Snippet => (AFTER_APPS_KEY, SNIPPET),
            _ => (APP_KEY, APP),
        };
        let entry = self.apps.push(&item.name, key, class);
        if item.kind == Kind::Snippet {
            // A dot hides a file, not a text saved as ".NET steps".
            self.apps.flags[entry as usize] &= !HIDDEN;
        }
        self.app_locators.push(item.locator);
        self.apps_changes += 1;
    }

    /// Every Item among the apps but those of `kind` and the Quicklinks.
    fn items_but(&self, kind: Kind) -> Vec<Item> {
        (0..self.apps.len())
            .filter(|&entry| ![kind, Kind::Quicklink].contains(&self.app_kind(entry)))
            .map(|entry| Item {
                kind: self.app_kind(entry),
                name: self.apps.name(entry).to_string(),
                locator: self.app_locators[entry].clone(),
            })
            .collect()
    }

    /// Lists what is among the apps anew: apps first, then settings pages,
    /// then Commands, then Snippets, each in the order of `items`, then the
    /// `quicklinks`.
    fn list_apps(&mut self, items: Vec<Item>, quicklinks: Vec<Quicklink>) {
        self.apps = Names::default();
        self.app_locators.clear();
        for kind in [Kind::App, Kind::SettingsPage, Kind::Command, Kind::Snippet] {
            for item in items.iter().filter(|item| item.kind == kind) {
                self.add_app(item.clone());
            }
        }
        for link in &quicklinks {
            let entry = self.apps.push(&link.name, AFTER_APPS_KEY, QUICKLINK);
            // A dot hides a file, not an address saved as ".NET docs".
            self.apps.flags[entry as usize] &= !HIDDEN;
            self.app_locators.push(link.locator.clone());
        }
        let first = self.apps.len() - quicklinks.len();
        self.quicklinks = Quicklinks::new(quicklinks, first);
        self.apps_epoch += 1;
        self.apps_changes += 1;
    }

    /// The Tier the entry `entry` of `names`, an Item of `kind`, matches `query`
    /// with, if any: a Quicklink with the better of its name's and its Keyword's.
    pub(crate) fn tier_of(
        &self,
        kind: Kind,
        names: &Names,
        entry: usize,
        query: &FoldedQuery,
    ) -> Option<Tier> {
        let by_name = tier_of(names, entry, query);
        if kind != Kind::Quicklink {
            return by_name;
        }
        let by_keyword = self.quicklinks.tier_by_keyword(entry, query);
        by_name.into_iter().chain(by_keyword).min()
    }

    /// The Kind of entry `entry` of the apps.
    pub(crate) fn app_kind(&self, entry: usize) -> Kind {
        match self.apps.flags[entry] & CLASS {
            SETTINGS_PAGE => Kind::SettingsPage,
            COMMAND => Kind::Command,
            QUICKLINK => Kind::Quicklink,
            SNIPPET => Kind::Snippet,
            _ => Kind::App,
        }
    }

    /// Whether a candidate passes the filter of the store it comes from.
    fn admits(&self, candidate: &Candidate, apps: Filter, files: Filter) -> bool {
        let filter = if candidate.key & FILE_KEY == 0 {
            apps
        } else {
            files
        };
        filter.admits(self.names_of(candidate).flags[candidate.index as usize])
    }

    /// The best `limit` entries of `names` that `filter` lets through, in the
    /// usual order, whatever their names: for a Scope with nothing typed.
    /// What is no Item, and names that start with a dot, are left out.
    fn scan_all(&self, names: &Names, filter: Filter, limit: usize) -> Top {
        if filter == Filter::NONE || limit == 0 {
            return Top::new(limit);
        }
        let chunks = names.len().div_ceil(ITEMS_PER_CHUNK);
        (0..chunks)
            .into_par_iter()
            .with_min_len(MIN_CHUNKS_PER_TASK)
            .fold(
                || Top::new(limit),
                |mut top, chunk| {
                    let start = chunk * ITEMS_PER_CHUNK;
                    let end = (start + ITEMS_PER_CHUNK).min(names.len());
                    for entry in start..end {
                        let flags = names.flags[entry];
                        if flags & HIDDEN != 0 || !is_item(flags) || !filter.admits(flags) {
                            continue;
                        }
                        top.offer(
                            Candidate {
                                tier: Tier::ExactName,
                                key: names.keys[entry],
                                length: names.lengths[entry],
                                index: entry as u32,
                            },
                            self,
                        );
                    }
                    top
                },
            )
            .reduce(|| Top::new(limit), |a, b| a.merge(b, self))
    }

    /// The best `limit` candidates among `names` that `filter` lets through;
    /// no Loose ones if `found_better`: a better one is known elsewhere.
    fn scan(
        &self,
        names: &Names,
        query: &FoldedQuery,
        limit: usize,
        filter: Filter,
        found_better: bool,
    ) -> Top {
        if filter == Filter::NONE {
            return Top::new(limit);
        }
        let chunks = names.len().div_ceil(ITEMS_PER_CHUNK);
        // Set once any task keeps a candidate better than Loose.
        let better_than_loose = AtomicBool::new(found_better);
        (0..chunks)
            .into_par_iter()
            .with_min_len(MIN_CHUNKS_PER_TASK)
            .fold(
                || (Top::new(limit), vec![0; ITEMS_PER_CHUNK]),
                |(mut top, mut survivors), chunk| {
                    // A Loose candidate is shown only when nothing better is found
                    // anywhere, so once any task keeps a better one, the rest stop
                    // looking for Loose ones.
                    if better_than_loose.load(AtomicOrdering::Relaxed) {
                        top.refuse_loose();
                    }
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
                        self.consider(names, start + offset as usize, query, filter, &mut top);
                    }
                    if top.keeps_better_than_loose() {
                        better_than_loose.store(true, AtomicOrdering::Relaxed);
                    }
                    (top, survivors)
                },
            )
            .map(|(top, _)| top)
            .reduce(|| Top::new(limit), |a, b| a.merge(b, self))
    }

    /// Offers entry `index` of `names`, which holds every character of the Query,
    /// to `top` if `filter` lets it through and it matches the Query well enough
    /// to be kept.
    #[inline]
    fn consider(
        &self,
        names: &Names,
        index: usize,
        query: &FoldedQuery,
        filter: Filter,
        top: &mut Top,
    ) {
        let flags = names.flags[index];
        if !filter.admits(flags) || (flags & HIDDEN != 0 && !query.starts_with_dot) {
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
        self.names_among(candidate.key & FILE_KEY != 0)
    }

    /// The names of the files and folders, or of the apps.
    pub(crate) fn names_among(&self, files: bool) -> &Names {
        if files {
            &self.files.names
        } else {
            &self.apps
        }
    }

    /// Ranked order before anything is learned: band (apps matching at
    /// Initials or better, then settings pages and Commands matching so, then
    /// everything else; see [`Candidate::band`]), then Tier, then
    /// [`Index::usual_order`].
    pub(crate) fn order(&self, a: &Candidate, b: &Candidate) -> Ordering {
        (a.band(), a.tier)
            .cmp(&(b.band(), b.tier))
            .then_with(|| self.usual_order(a, b))
    }

    /// The order within a band and Tier before anything is learned: key (apps
    /// first, then settings pages and Commands, then files and folders, the
    /// most recently modified first), then
    /// length, then alphabetical, then the order Items were added.
    pub(crate) fn usual_order(&self, a: &Candidate, b: &Candidate) -> Ordering {
        let (names_a, names_b) = (self.names_of(a), self.names_of(b));
        // The first eight bytes, read big-endian, order names as their text does
        // (a name that ends sooner is padded with zeros), so most ties are settled
        // without reading the folded text.
        let first_bytes_a = names_a.prefixes[a.index as usize].swap_bytes();
        let first_bytes_b = names_b.prefixes[b.index as usize].swap_bytes();
        (a.key, a.length, first_bytes_a)
            .cmp(&(b.key, b.length, first_bytes_b))
            .then_with(|| {
                names_a
                    .folded(a.index as usize)
                    .cmp(names_b.folded(b.index as usize))
            })
            .then(a.index.cmp(&b.index))
    }

    fn result(
        &self,
        candidate: &Candidate,
        tier: Option<Tier>,
        why: Why,
        keywords: &Keyworded,
    ) -> SearchResult {
        let index = candidate.index as usize;
        let keyword = keywords.of(candidate.key & FILE_KEY != 0, candidate.index);
        let keyword = keyword.map(str::to_string);
        if candidate.key & FILE_KEY == 0 {
            let kind = self.app_kind(index);
            let quicklink = self.quicklinks.at(index);
            SearchResult {
                kind,
                name: self.apps.name(index).to_string(),
                locator: self.app_locators[index].clone(),
                tier,
                why,
                keyword: quicklink.map_or(keyword, |link| link.keyword.clone()),
                words: None,
            }
        } else {
            let entry = candidate.index;
            SearchResult {
                kind: self.files.kind(entry).kind(),
                name: self.files.name(entry).to_string(),
                locator: self.files.locator(entry),
                tier,
                why,
                keyword,
                words: None,
            }
        }
    }
}

/// The text that would finish `typed` as `name` (Completion): the rest of
/// `name` after the part that matches what was typed, ignoring case, accents
/// and repeated spaces as a search does. `None` when `name` does not start with
/// what was typed, when nothing is left of it, or when what was typed is blank
/// or ends with a space, since the next word is then still to come.
pub fn completion(typed: &str, name: &str) -> Option<String> {
    if typed.ends_with(char::is_whitespace) {
        return None;
    }
    let wanted = fold::fold_query(typed);
    if wanted.is_empty() {
        return None;
    }
    let ends = name
        .char_indices()
        .map(|(at, _)| at)
        .skip(1)
        .chain(std::iter::once(name.len()));
    for end in ends {
        let part = &name[..end];
        if part.ends_with(char::is_whitespace) {
            continue;
        }
        let folded = fold::fold_query(part);
        if folded == wanted {
            let rest = &name[end..];
            return (!rest.is_empty()).then(|| rest.to_string());
        }
        if folded.len() > wanted.len() {
            return None;
        }
    }
    None
}

/// The Tier entry `index` of `names` matches `query` with, if any: what a scan
/// finds for it, whatever else matches.
pub(crate) fn tier_of(names: &Names, index: usize, query: &FoldedQuery) -> Option<Tier> {
    let flags = names.flags[index];
    if !is_item(flags)
        || (flags & HIDDEN != 0 && !query.starts_with_dot)
        || names.masks[index] & query.mask != query.mask
    {
        return None;
    }
    name_tier(names, index, query).or_else(|| word_tier(names, index, query, Tier::Loose))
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
    // The name's text and word starts are read only once a test of its columns
    // passes: most names a scan looks at fail every test, and reading them costs
    // more than the tests do.
    let name = || names.folded(index);
    let word_starts = || names.word_starts(index);
    // Every Query word occurs whole in the name for a WordPrefix or a Substring,
    // so the name must hold every pair of adjacent bytes in the Query's words.
    let has_pairs = names.pairs[index] & query.pairs == query.pairs;
    // A plain chain of tests: a table of checks compiles to an indirect jump that
    // mispredicts several times per Item.
    if has_pairs
        && query.may_start_words(names.word_initials[index])
        && query.starts_words_of(name(), word_starts())
    {
        Some(Tier::WordPrefix)
    } else if worst < Tier::Initials {
        None
    } else if query.may_start_initials(names.initials[index])
        && query.starts_initials_of(name(), word_starts())
    {
        Some(Tier::Initials)
    } else if worst < Tier::Substring {
        None
    } else if has_pairs && query.is_inside(name()) {
        Some(Tier::Substring)
    } else if worst < Tier::Loose {
        None
    } else if query.may_abbreviate(names.word_initials[index], names.near_pairs[index])
        && query.abbreviates(name(), word_starts())
    {
        Some(Tier::Loose)
    } else {
        None
    }
}
