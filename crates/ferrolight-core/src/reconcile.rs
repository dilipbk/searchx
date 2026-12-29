//! Bringing the file index in line with the disk.
//!
//! An update lists some folders on disk without holding the index, compares
//! each listing with what the index holds under a read lock, and then applies the
//! differences in short chunks under the write lock, so searches carry on in
//! between. Only one update runs at a time: the caller holds the Core's update
//! lock throughout, so entry numbers stay valid from comparing to applying.
//!
//! A folder that disappeared from one place and appeared in another within the
//! same update is taken to have been moved, as long as the pairing is clear (the
//! same name, or the only folder removed and the only one added): it is moved in
//! the index, keeping everything inside it, and what it holds is then compared
//! with the new listing, so even a wrong pairing ends in the right index.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::RwLock;

use rayon::prelude::*;

use crate::disk::{Contents, Reader, Rules, Scanned};
use crate::files::{EntryKind, Files};
use crate::{read_index, write_index, Index};

/// How many changes are applied per hold of the write lock.
pub(crate) const CHANGES_PER_LOCK: usize = 2048;

/// What to bring in line with the disk: a folder of the index (or its root) and
/// whether every folder inside it is listed too.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Target {
    pub entry: u32,
    pub deep: bool,
}

/// What changed in the index, the least first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Changed {
    Nothing,
    /// Only when files or folders were last modified.
    Times,
    /// Which files and folders there are, or where.
    Items,
}

/// What became of an update.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The index matches what was listed.
    Done { changed: Changed },
    /// The update was cancelled before anything was applied.
    Cancelled,
}

/// Where an added entry goes: an entry already in the index, or the `n`th folder
/// added by this update.
#[derive(Debug, Clone, Copy)]
enum Parent {
    Existing(u32),
    Added(usize),
}

#[derive(Debug)]
enum Change {
    Modified(u32, i64),
    Move {
        entry: u32,
        parent: u32,
        name: String,
    },
    Add {
        parent: Parent,
        name: String,
        kind: EntryKind,
        modified: i64,
        /// For a folder, which added folder it is.
        number: Option<usize>,
    },
    Remove(u32),
}

/// The differences found so far between the index and the listings.
#[derive(Default)]
struct Plan {
    moves: Vec<Change>,
    changes: Vec<Change>,
    removals: Vec<Change>,
    /// Folders gone from where the index has them: perhaps moved.
    removed_folders: Vec<u32>,
    /// Folders found where the index has none: perhaps moved there.
    added_folders: Vec<(u32, Scanned)>,
    added_count: usize,
}

/// Brings the folders in `targets` in line with the disk.
pub(crate) fn update(index: &RwLock<Index>, reader: &Reader, targets: &[Target]) -> Outcome {
    // Where each target is, and whether its contents are read at all.
    let located: Vec<(Target, PathBuf, Rules)> = {
        let index = read_index(index);
        let files = &index.files;
        targets
            .iter()
            .filter(|target| {
                (target.entry as usize) < files.len()
                    && !files.is_dead(target.entry)
                    && files.kind(target.entry) == EntryKind::Folder
            })
            .map(|&target| {
                let path = files.path(target.entry);
                let rules = if files.is_root(target.entry) {
                    Rules::Root
                } else {
                    let in_root = files
                        .parent(target.entry)
                        .is_some_and(|parent| files.is_root(parent));
                    reader.rules_at(&path, in_root)
                };
                (target, path, rules)
            })
            .collect()
    };
    let listings: Vec<(Target, Contents)> = located
        .into_par_iter()
        .map(|(target, path, rules)| (target, reader.contents(&path, rules, target.deep)))
        .collect();
    if reader.cancelled() {
        return Outcome::Cancelled;
    }

    let mut plan = Plan::default();
    {
        let index = read_index(index);
        for (target, contents) in listings {
            // A folder that vanished is dealt with from the folder it was in.
            if !matches!(contents, Contents::Gone) || index.files.is_root(target.entry) {
                plan.compare(&index.files, target.entry, contents);
            }
        }
    }
    // Folders found by a shallow listing are listed whole before they are added.
    // Each with whether it is directly inside the indexed folder.
    let paths: Vec<Option<(PathBuf, bool)>> = {
        let index = read_index(index);
        plan.added_folders
            .iter()
            .map(|(parent, scanned)| {
                matches!(scanned.contents, Contents::NotListed).then(|| {
                    (
                        index.files.path(*parent).join(&scanned.name),
                        index.files.is_root(*parent),
                    )
                })
            })
            .collect()
    };
    plan.added_folders
        .par_iter_mut()
        .zip(paths)
        .for_each(|((_, scanned), path)| {
            if let Some((path, in_root)) = path {
                scanned.contents = reader.contents(&path, reader.rules_at(&path, in_root), true);
            }
        });
    if reader.cancelled() {
        return Outcome::Cancelled;
    }
    let changes = {
        let index = read_index(index);
        plan.pair_moves(&index.files)
    };
    let changed = changes
        .iter()
        .map(|change| match change {
            Change::Modified(..) => Changed::Times,
            _ => Changed::Items,
        })
        .max()
        .unwrap_or(Changed::Nothing);
    apply(index, changes);
    Outcome::Done { changed }
}

impl Plan {
    /// Compares what the index holds in `folder` with `contents` on disk.
    fn compare(&mut self, files: &Files, folder: u32, contents: Contents) {
        match contents {
            Contents::NotListed => {}
            Contents::Skipped | Contents::Unreadable | Contents::Gone => {
                for &child in files.children(folder) {
                    self.remove(files, child);
                }
            }
            Contents::Listed(listed) => {
                let mut held: HashMap<&str, u32> = files
                    .children(folder)
                    .iter()
                    .map(|&child| (files.name(child), child))
                    .collect();
                for scanned in listed {
                    match held.remove(scanned.name.as_str()) {
                        Some(child) if files.kind(child) == scanned.kind => {
                            if files.modified(child) != scanned.modified {
                                self.changes.push(Change::Modified(child, scanned.modified));
                            }
                            if scanned.kind == EntryKind::Folder {
                                self.compare(files, child, scanned.contents);
                            }
                        }
                        Some(child) => {
                            self.remove(files, child);
                            self.add(Parent::Existing(folder), scanned);
                        }
                        None => self.add(Parent::Existing(folder), scanned),
                    }
                }
                for child in held.into_values() {
                    self.remove(files, child);
                }
            }
        }
    }

    fn remove(&mut self, files: &Files, entry: u32) {
        if files.kind(entry) == EntryKind::Folder {
            self.removed_folders.push(entry);
        } else {
            self.removals.push(Change::Remove(entry));
        }
    }

    fn add(&mut self, parent: Parent, scanned: Scanned) {
        match (parent, scanned.kind) {
            (Parent::Existing(parent), EntryKind::Folder) => {
                self.added_folders.push((parent, scanned));
            }
            _ => self.add_whole(parent, scanned),
        }
    }

    /// Adds `scanned` and everything listed inside it.
    fn add_whole(&mut self, parent: Parent, scanned: Scanned) {
        let number = (scanned.kind == EntryKind::Folder).then(|| {
            self.added_count += 1;
            self.added_count - 1
        });
        self.changes.push(Change::Add {
            parent,
            name: scanned.name,
            kind: scanned.kind,
            modified: scanned.modified,
            number,
        });
        if let (Some(number), Contents::Listed(listed)) = (number, scanned.contents) {
            for inside in listed {
                self.add_whole(Parent::Added(number), inside);
            }
        }
    }

    /// Pairs removed folders with added ones that look like the same folder moved,
    /// and returns every change in the order it is applied: moves first, then
    /// additions and updates, then removals.
    fn pair_moves(mut self, files: &Files) -> Vec<Change> {
        let removed = std::mem::take(&mut self.removed_folders);
        let added = std::mem::take(&mut self.added_folders);
        let mut removed: Vec<Option<u32>> = removed.into_iter().map(Some).collect();
        let mut added: Vec<Option<(u32, Scanned)>> = added.into_iter().map(Some).collect();
        let mut pairs = Vec::new();
        // The same name, removed once and added once.
        let mut by_name: HashMap<&str, (Vec<usize>, Vec<usize>)> = HashMap::new();
        for (at, entry) in removed.iter().enumerate() {
            let name = files.name(entry.unwrap());
            by_name.entry(name).or_default().0.push(at);
        }
        for (at, folder) in added.iter().enumerate() {
            let name = folder.as_ref().unwrap().1.name.as_str();
            if let Some(found) = by_name.get_mut(name) {
                found.1.push(at);
            }
        }
        for (removed_at, added_at) in by_name.into_values() {
            if let ([removed_at], [added_at]) = (removed_at.as_slice(), added_at.as_slice()) {
                pairs.push((*removed_at, *added_at));
            }
        }
        for &(removed_at, added_at) in &pairs {
            let entry = removed[removed_at].take().unwrap();
            let (parent, scanned) = added[added_at].take().unwrap();
            self.move_folder(files, entry, parent, scanned);
        }
        // Otherwise, the only folder removed and the only one added: a rename.
        let left_removed: Vec<u32> = removed.into_iter().flatten().collect();
        let left_added: Vec<(u32, Scanned)> = added.into_iter().flatten().collect();
        if let ([entry], [_]) = (left_removed.as_slice(), left_added.as_slice()) {
            let (parent, scanned) = left_added.into_iter().next().unwrap();
            self.move_folder(files, *entry, parent, scanned);
        } else {
            for entry in left_removed {
                self.removals.push(Change::Remove(entry));
            }
            for (parent, scanned) in left_added {
                self.add_whole(Parent::Existing(parent), scanned);
            }
        }
        let mut changes = self.moves;
        changes.append(&mut self.changes);
        changes.append(&mut self.removals);
        changes
    }

    /// Moves `entry` to where `scanned` was found, then compares what it holds.
    fn move_folder(&mut self, files: &Files, entry: u32, parent: u32, scanned: Scanned) {
        self.moves.push(Change::Move {
            entry,
            parent,
            name: scanned.name,
        });
        if files.modified(entry) != scanned.modified {
            self.changes.push(Change::Modified(entry, scanned.modified));
        }
        let mut inside = Plan {
            added_count: self.added_count,
            ..Plan::default()
        };
        inside.compare(files, entry, scanned.contents);
        // Nothing inside a moved folder is paired again.
        for folder in std::mem::take(&mut inside.removed_folders) {
            inside.removals.push(Change::Remove(folder));
        }
        for (parent, scanned) in std::mem::take(&mut inside.added_folders) {
            inside.add_whole(Parent::Existing(parent), scanned);
        }
        self.added_count = inside.added_count;
        self.moves.append(&mut inside.moves);
        self.changes.append(&mut inside.changes);
        self.removals.append(&mut inside.removals);
    }
}

/// Applies `changes` in order, a chunk per hold of the write lock. A change to an
/// entry removed meanwhile is dropped, with everything added inside it.
fn apply(index: &RwLock<Index>, changes: Vec<Change>) {
    let mut added: Vec<u32> = Vec::new();
    let mut changes = changes.into_iter().peekable();
    while changes.peek().is_some() {
        let mut index = write_index(index);
        let files = &mut index.files;
        for change in changes.by_ref().take(CHANGES_PER_LOCK) {
            match change {
                Change::Modified(entry, modified) => {
                    if !files.is_dead(entry) {
                        files.set_modified(entry, modified);
                    }
                }
                Change::Move {
                    entry,
                    parent,
                    name,
                } => {
                    if !files.is_dead(entry)
                        && !files.is_dead(parent)
                        && !files.is_inside(parent, entry)
                    {
                        files.move_to(entry, parent, &name);
                    }
                }
                Change::Add {
                    parent,
                    name,
                    kind,
                    modified,
                    number,
                } => {
                    let parent = match parent {
                        Parent::Existing(parent) => Some(parent).filter(|&p| !files.is_dead(p)),
                        Parent::Added(number) => {
                            added.get(number).copied().filter(|&e| e != u32::MAX)
                        }
                    };
                    let entry = parent.map(|parent| files.add(parent, &name, kind, modified));
                    if let Some(number) = number {
                        if added.len() <= number {
                            added.resize(number + 1, u32::MAX);
                        }
                        added[number] = entry.unwrap_or(u32::MAX);
                    }
                }
                Change::Remove(entry) => {
                    if !files.is_dead(entry) {
                        files.remove(entry);
                    }
                }
            }
        }
    }
}
