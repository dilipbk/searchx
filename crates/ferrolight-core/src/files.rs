//! The file index: every file and folder Item, as a tree.
//!
//! Each entry keeps only its own name and a link to the folder it is in; a
//! locator is built on demand by walking up to the root. Renaming or moving a
//! folder therefore changes one entry, however much it holds. A root is named
//! like any folder, by the last part of its path, and its whole path is kept
//! beside the tree.
//!
//! Removed entries are marked dead in place, so entry numbers stay stable and a
//! search simply never matches them; once dead entries or leftover text make up
//! a large share, the whole index is rebuilt without them ([`Files::compacted`]).

use std::collections::HashMap;
use std::path::{Component, Path, PathBuf, MAIN_SEPARATOR};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::names::{is_item, push, Names, FOLDER, ROOT};
use crate::Kind;

/// No parent: the entry is a root.
const NO_PARENT: u32 = u32::MAX;

/// The order key bit that marks a file or folder: they come after apps within a Tier.
pub(crate) const FILE_KEY: u64 = 1 << 63;

/// The order key of a file or folder last modified at `modified`, in seconds
/// since 1970: the more recent, the lower. Earlier times count as 1970.
pub(crate) fn recency_key(modified: i64) -> u64 {
    FILE_KEY | (i64::MAX - modified.max(0)) as u64
}

/// The modification time an order key was made from.
fn modified_of(key: u64) -> i64 {
    i64::MAX - (key & !FILE_KEY) as i64
}

/// Seconds since 1970, negative before it.
pub(crate) fn seconds(time: SystemTime) -> i64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_secs()).unwrap_or(i64::MAX),
        Err(before) => -i64::try_from(before.duration().as_secs()).unwrap_or(i64::MAX),
    }
}

/// Whether an entry is a file or a folder; a link or a package counts as a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntryKind {
    File,
    Folder,
}

impl EntryKind {
    pub fn kind(self) -> Kind {
        match self {
            EntryKind::File => Kind::File,
            EntryKind::Folder => Kind::Folder,
        }
    }
}

/// Which file index this is: a number no other file index in this process had,
/// so an entry number remembered with it is known to still mean the same entry.
/// Rebuilding the index without its dead entries ([`Files::compacted`]) or
/// loading a saved one gives a new epoch, since entry numbers change then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Epoch(u64);

impl Default for Epoch {
    fn default() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Epoch(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// An entry in no folder of the index, and where it is.
#[derive(Debug)]
struct Root {
    entry: u32,
    path: String,
}

#[derive(Debug, Default)]
pub(crate) struct Files {
    pub names: Names,
    /// The folder each entry is in, or [`NO_PARENT`] for a root.
    parents: Vec<u32>,
    /// What each folder or root that holds anything holds.
    children: HashMap<u32, Vec<u32>>,
    roots: Vec<Root>,
    /// Live files and folders, roots counted only while they are Items.
    files: usize,
    folders: usize,
    dead: usize,
    epoch: Epoch,
    /// How many times an entry was added, moved or removed, so a path that was
    /// not found is looked for again only once something changed.
    changes: u64,
}

impl Files {
    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn files(&self) -> usize {
        self.files
    }

    pub fn folders(&self) -> usize {
        self.folders
    }

    pub fn epoch(&self) -> Epoch {
        self.epoch
    }

    /// Changes whenever an entry is added, moved or removed.
    pub fn changes(&self) -> u64 {
        self.changes
    }

    pub fn kind(&self, entry: u32) -> EntryKind {
        if self.names.flags[entry as usize] & (FOLDER | ROOT) != 0 {
            EntryKind::Folder
        } else {
            EntryKind::File
        }
    }

    pub fn is_root(&self, entry: u32) -> bool {
        self.names.flags[entry as usize] & ROOT != 0
    }

    /// Whether `entry` can be found: not removed, nor a root that is no Item.
    pub fn is_item(&self, entry: u32) -> bool {
        is_item(self.names.flags[entry as usize])
    }

    pub fn is_dead(&self, entry: u32) -> bool {
        self.names.is_dead(entry as usize)
    }

    pub fn name(&self, entry: u32) -> &str {
        self.names.name(entry as usize)
    }

    pub fn modified(&self, entry: u32) -> i64 {
        modified_of(self.names.keys[entry as usize])
    }

    pub fn parent(&self, entry: u32) -> Option<u32> {
        match self.parents[entry as usize] {
            NO_PARENT => None,
            parent => Some(parent),
        }
    }

    pub fn children(&self, entry: u32) -> &[u32] {
        self.children.get(&entry).map_or(&[], Vec::as_slice)
    }

    /// The root at exactly `path`, added if there is none yet, as no Item.
    pub fn root(&mut self, path: &str) -> u32 {
        if let Some(root) = self.find_root(path) {
            return root;
        }
        // The top of a drive or a network share has no name but its path.
        let name = Path::new(path).file_name().and_then(|name| name.to_str());
        let entry = self.names.push(name.unwrap_or(path), FILE_KEY, ROOT);
        self.changes += 1;
        self.parents.push(NO_PARENT);
        self.roots.push(Root {
            entry,
            path: path.to_string(),
        });
        entry
    }

    /// The root at exactly `path`, if there is one.
    pub fn find_root(&self, path: &str) -> Option<u32> {
        self.roots
            .iter()
            .find(|root| root.path == path)
            .map(|root| root.entry)
    }

    /// The path of the root `entry`; empty if it is not one.
    pub fn root_path(&self, entry: u32) -> &str {
        self.roots
            .iter()
            .find(|root| root.entry == entry)
            .map_or("", |root| &root.path)
    }

    /// Makes `root` a folder Item last modified at `modified`, or no Item.
    pub fn set_root_item(&mut self, root: u32, modified: Option<i64>) {
        if let Some(modified) = modified {
            self.set_modified(root, modified);
        }
        if self.is_item(root) == modified.is_some() {
            return;
        }
        self.changes += 1;
        self.names.flags[root as usize] ^= FOLDER;
        if modified.is_some() {
            self.folders += 1;
        } else {
            self.folders -= 1;
        }
        // Written again, as whether it can match is worked out with its name.
        let name = self.name(root).to_string();
        self.names.rename(root as usize, &name);
    }

    /// Adds a file or folder named `name` inside `parent`.
    pub fn add(&mut self, parent: u32, name: &str, kind: EntryKind, modified: i64) -> u32 {
        let flags = match kind {
            EntryKind::File => 0,
            EntryKind::Folder => FOLDER,
        };
        let entry = self.names.push(name, recency_key(modified), flags);
        self.changes += 1;
        push(&mut self.parents, parent);
        self.children.entry(parent).or_default().push(entry);
        match kind {
            EntryKind::File => self.files += 1,
            EntryKind::Folder => self.folders += 1,
        }
        entry
    }

    pub fn set_modified(&mut self, entry: u32, modified: i64) {
        self.names.keys[entry as usize] = recency_key(modified);
    }

    /// Moves `entry` into `parent` under `name`. What it holds goes with it.
    pub fn move_to(&mut self, entry: u32, parent: u32, name: &str) {
        self.changes += 1;
        self.detach(entry);
        self.parents[entry as usize] = parent;
        self.children.entry(parent).or_default().push(entry);
        if self.name(entry) != name {
            self.names.rename(entry as usize, name);
        }
    }

    /// Removes `entry` and everything inside it.
    pub fn remove(&mut self, entry: u32) {
        self.changes += 1;
        self.detach(entry);
        let mut pending = vec![entry];
        while let Some(entry) = pending.pop() {
            if let Some(children) = self.children.remove(&entry) {
                pending.extend(children);
            }
            if self.is_root(entry) {
                self.roots.retain(|root| root.entry != entry);
            }
            if self.is_item(entry) {
                match self.kind(entry) {
                    EntryKind::File => self.files -= 1,
                    EntryKind::Folder => self.folders -= 1,
                }
            }
            self.names.kill(entry as usize);
            self.dead += 1;
        }
    }

    /// Takes `entry` out of its parent's list of children.
    fn detach(&mut self, entry: u32) {
        if let Some(parent) = self.parent(entry) {
            if let Some(siblings) = self.children.get_mut(&parent) {
                if let Some(at) = siblings.iter().position(|&child| child == entry) {
                    siblings.swap_remove(at);
                }
                if siblings.is_empty() {
                    self.children.remove(&parent);
                }
            }
        }
    }

    /// Whether `entry` is `folder` or anywhere inside it.
    pub fn is_inside(&self, entry: u32, folder: u32) -> bool {
        let mut at = Some(entry);
        while let Some(entry) = at {
            if entry == folder {
                return true;
            }
            at = self.parent(entry);
        }
        false
    }

    /// The entry named `name` inside `folder`.
    pub fn child(&self, folder: u32, name: &str) -> Option<u32> {
        self.children(folder)
            .iter()
            .copied()
            .find(|&child| self.name(child) == name)
    }

    /// The entry at `path`, and whether it was found whole: if not, the deepest
    /// entry on the way to it. `None` if `path` is under no root.
    pub fn find(&self, path: &Path) -> Option<(u32, bool)> {
        // The deepest root the path is under, should one root hold another.
        let (root, rest) = self
            .roots
            .iter()
            .filter_map(|root| {
                path.strip_prefix(&root.path)
                    .ok()
                    .map(|rest| (root.entry, rest))
            })
            .min_by_key(|(_, rest)| rest.components().count())?;
        Some(self.walk(root, rest))
    }

    /// The file or folder Item at `path`, in whichever root holds it.
    pub fn find_item(&self, path: &Path) -> Option<u32> {
        self.roots.iter().find_map(|root| {
            let rest = path.strip_prefix(&root.path).ok()?;
            match self.walk(root.entry, rest) {
                (entry, true) if self.is_item(entry) => Some(entry),
                _ => None,
            }
        })
    }

    /// The entry `rest` leads to from `root`, and whether it was found whole:
    /// if not, the deepest entry on the way to it.
    fn walk(&self, root: u32, rest: &Path) -> (u32, bool) {
        let mut entry = root;
        for component in rest.components() {
            let Component::Normal(name) = component else {
                return (entry, false);
            };
            match name.to_str().and_then(|name| self.child(entry, name)) {
                Some(child) => entry = child,
                None => return (entry, false),
            }
        }
        (entry, true)
    }

    /// The full path of `entry`, in the platform's native form.
    pub fn locator(&self, entry: u32) -> String {
        let mut chain = Vec::new();
        let mut at = entry;
        while let Some(parent) = self.parent(at) {
            chain.push(at);
            at = parent;
        }
        let mut locator = self.root_path(at).to_string();
        for &entry in chain.iter().rev() {
            if !locator.ends_with(MAIN_SEPARATOR) && !locator.ends_with('/') {
                locator.push(MAIN_SEPARATOR);
            }
            locator.push_str(self.name(entry));
        }
        locator
    }

    pub fn path(&self, entry: u32) -> PathBuf {
        PathBuf::from(self.locator(entry))
    }

    /// Whether dead entries or leftover text are worth rebuilding the index for.
    pub fn needs_compacting(&self) -> bool {
        (self.dead > 64 * 1024 && self.dead > self.len() / 4) || self.names.has_much_garbage()
    }

    /// A copy without dead entries or leftover text, in the same order.
    pub fn compacted(&self) -> Files {
        let (names, numbers) = self.names.compacted(|entry| !self.names.is_dead(entry));
        let renumber = |entry: u32| numbers[entry as usize];
        let mut parents = Vec::with_capacity(names.len());
        for (entry, &parent) in self.parents.iter().enumerate() {
            if numbers[entry] != u32::MAX {
                parents.push(if parent == NO_PARENT {
                    NO_PARENT
                } else {
                    renumber(parent)
                });
            }
        }
        let children = self
            .children
            .iter()
            .map(|(&folder, children)| {
                (
                    renumber(folder),
                    children.iter().map(|&child| renumber(child)).collect(),
                )
            })
            .collect();
        Files {
            names,
            parents,
            children,
            roots: self
                .roots
                .iter()
                .map(|root| Root {
                    entry: renumber(root.entry),
                    path: root.path.clone(),
                })
                .collect(),
            files: self.files,
            folders: self.folders,
            dead: 0,
            epoch: Epoch::default(),
            changes: 0,
        }
    }

    /// Gives back memory reserved for growth.
    pub fn shrink_to_fit(&mut self) {
        self.names.shrink_to_fit();
        self.parents.shrink_to_fit();
        for children in self.children.values_mut() {
            children.shrink_to_fit();
        }
        self.children.shrink_to_fit();
    }

    /// Adds a file or folder at `path`, as if found on disk, or updates the one
    /// there. Its parent folder is made a root if the index does not hold it.
    pub fn add_path(&mut self, kind: EntryKind, path: &Path, modified: i64) {
        let (Some(parent_path), Some(name)) = (path.parent(), path.file_name()) else {
            return;
        };
        let Some(name) = name.to_str() else {
            return;
        };
        let parent = match self.find(parent_path) {
            Some((parent, true)) if self.kind(parent) == EntryKind::Folder => parent,
            _ => match parent_path.to_str() {
                Some(parent_path) => self.root(parent_path),
                None => return,
            },
        };
        match self.child(parent, name) {
            Some(existing) if self.kind(existing) == kind => {
                self.set_modified(existing, modified);
            }
            Some(existing) => {
                self.remove(existing);
                self.add(parent, name, kind, modified);
            }
            None => {
                self.add(parent, name, kind, modified);
            }
        }
    }

    /// Removes the file or folder at `path` and everything inside it.
    pub fn remove_path(&mut self, path: &Path) -> bool {
        match self.find(path) {
            Some((entry, true)) if !self.is_root(entry) => {
                self.remove(entry);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Files;

    #[test]
    fn a_root_is_named_by_the_last_part_of_its_path_or_by_all_of_it_at_the_top() {
        let mut files = Files::default();
        for (path, name) in [("/media/Photos", "Photos"), ("/", "/")] {
            let root = files.root(path);
            files.set_root_item(root, Some(0));

            assert_eq!(files.name(root), name);
            assert_eq!(files.locator(root), path);
        }
        assert_eq!(files.folders(), 2);
    }

    #[test]
    fn rebuilt_without_what_was_removed_an_added_folder_is_still_an_item() {
        let mut files = Files::default();
        let gone = files.root("/media/Gone");
        files.set_root_item(gone, Some(0));
        let photos = files.root("/media/Photos");
        files.set_root_item(photos, Some(0));
        files.remove(gone);

        let files = files.compacted();

        let photos = files.find_item("/media/Photos".as_ref()).unwrap();
        assert_eq!(files.locator(photos), "/media/Photos");
        assert_eq!((files.len(), files.folders()), (1, 1));
    }
}
