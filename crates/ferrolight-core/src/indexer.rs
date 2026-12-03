//! Keeping the file index of one folder current, in the background.
//!
//! When a folder is indexed, a saved index for it is loaded if there is one, so
//! it can be searched at once. A background thread then starts watching the
//! folder, reads all of it and brings the index in line (catching up on what
//! changed while nothing was running; with no saved index, each folder is added
//! as soon as it is listed, see [`crate::first_read`]), and from then on follows the
//! operating system reports (see [`FOLLOWED_CHANGES`]): each batch of changed
//! paths is turned into the folders to list again. If the watcher reports that it lost track (an overflow)
//! or an error, the whole folder is read again; if watching cannot start at all,
//! the whole folder is read again every few minutes instead. The thread saves the
//! index now and then when it changed, and once more when it stops.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use notify::{Config, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher};

use crate::disk::Reader;
use crate::files::{EntryKind, Files};
use crate::first_read;
use crate::reconcile::{update, Outcome, Target};
use crate::saved::{self, Counts};
use crate::{read_index, write_index, Index, IndexState};

/// The changes followed as they happen: what is created, removed, renamed or
/// written to, and changes to metadata, such as a modification time set without
/// writing or a folder becoming readable. Opening and reading are not followed.
const FOLLOWED_CHANGES: EventKindMask = EventKindMask::CORE;

/// After a change is reported, how long to wait for more before acting on them.
const QUIET: Duration = Duration::from_millis(100);
/// The longest a batch of changes is held before it is acted on.
const LONGEST_BATCH: Duration = Duration::from_secs(1);
/// A batch of more changes than this is a flood, such as a large copy, and is
/// held for up to [`LONGEST_FLOOD`] instead, so the same folders are not listed
/// again and again while it lasts.
const FLOOD: usize = 1_000;
const LONGEST_FLOOD: Duration = Duration::from_secs(5);
/// How often the index is saved, if it changed.
const SAVE_EVERY: Duration = Duration::from_secs(60);
/// How often the whole folder is read again when it cannot be watched.
const READ_AGAIN_EVERY: Duration = Duration::from_secs(5 * 60);

/// What the Core and its background thread share.
#[derive(Debug, Default)]
pub(crate) struct Shared {
    pub index: RwLock<Index>,
    /// The folder being indexed. Held throughout every change to the file index,
    /// so only one change runs at a time.
    pub folder: Mutex<Option<Folder>>,
    /// Set to stop the background work, including a read in progress.
    pub cancel: AtomicBool,
    pub state: AtomicU8,
    pub unreadable_folders: AtomicUsize,
    pub non_unicode_names: AtomicUsize,
    pub loaded_saved_index: AtomicBool,
    /// Lets this crate's tests stop a first reading part-way.
    #[cfg(test)]
    pub hold: crate::first_read::Hold,
}

/// The folder being indexed.
#[derive(Debug)]
pub(crate) struct Folder {
    /// As the caller gave it; locators start with it.
    pub root: PathBuf,
    pub root_text: String,
    /// Where the root really is, links resolved: some watchers report changes there.
    pub canonical: Option<PathBuf>,
    pub data_dir: Option<PathBuf>,
    pub canonical_data_dir: Option<PathBuf>,
    /// Whether the index changed since it was last saved.
    pub changed: bool,
}

impl Shared {
    pub fn lock_folder(&self) -> MutexGuard<'_, Option<Folder>> {
        // A panic during a change leaves the index whole (see `read_index`).
        self.folder
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    pub fn set_state(&self, state: IndexState) {
        self.state.store(state as u8, Ordering::Relaxed);
    }

    pub fn state(&self) -> IndexState {
        match self.state.load(Ordering::Relaxed) {
            1 => IndexState::Scanning,
            2 => IndexState::Watching,
            3 => IndexState::NotWatching,
            _ => IndexState::Idle,
        }
    }

    fn counts(&self) -> Counts {
        Counts {
            unreadable_folders: self.unreadable_folders.load(Ordering::Relaxed) as u64,
            non_unicode_names: self.non_unicode_names.load(Ordering::Relaxed) as u64,
        }
    }

    /// Starts indexing `root`: loads its saved index from `data_dir` if there is
    /// one, then leaves the rest to a background thread.
    pub fn start(self: &Arc<Self>, root: &Path, data_dir: Option<&Path>) -> io::Result<Indexer> {
        if !std::fs::metadata(root)?.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "only a folder can be indexed",
            ));
        }
        let root_text = root
            .to_str()
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "the folder's path is not valid Unicode",
                )
            })?
            .to_string();
        let mut folder = self.lock_folder();
        self.cancel.store(false, Ordering::Relaxed);
        let loaded = data_dir.and_then(|data_dir| saved::load(data_dir, &root_text));
        self.loaded_saved_index
            .store(loaded.is_some(), Ordering::Relaxed);
        let files = match loaded {
            Some((files, counts)) => {
                self.unreadable_folders
                    .store(counts.unreadable_folders as usize, Ordering::Relaxed);
                self.non_unicode_names
                    .store(counts.non_unicode_names as usize, Ordering::Relaxed);
                files
            }
            None => {
                self.unreadable_folders.store(0, Ordering::Relaxed);
                self.non_unicode_names.store(0, Ordering::Relaxed);
                let mut files = Files::default();
                files.root(&root_text);
                files
            }
        };
        write_index(&self.index).files = files;
        *folder = Some(Folder {
            root: root.to_path_buf(),
            root_text,
            canonical: std::fs::canonicalize(root).ok(),
            data_dir: data_dir.map(Path::to_path_buf),
            canonical_data_dir: data_dir.and_then(|dir| std::fs::canonicalize(dir).ok()),
            changed: false,
        });
        drop(folder);
        self.set_state(IndexState::Scanning);

        let (sender, messages) = mpsc::channel();
        let shared = Arc::clone(self);
        let watcher_sender = sender.clone();
        let root = root.to_path_buf();
        let thread = std::thread::Builder::new()
            .name("ferrolight-index".to_string())
            .spawn(move || shared.run(&root, watcher_sender, messages))?;
        Ok(Indexer {
            thread: Some(thread),
            sender,
            shared: Arc::clone(self),
        })
    }

    /// The background thread: catch up, then follow changes until stopped.
    fn run(&self, root: &Path, sender: Sender<Message>, messages: Receiver<Message>) {
        let watcher = watch(root, sender);
        self.reconcile();
        if self.cancel.load(Ordering::Relaxed) {
            self.finish(watcher);
            return;
        }
        // Whether every change is reported: if not, the folder is read again now and then.
        let mut watching = watcher.is_some();
        self.set_state(if watching {
            IndexState::Watching
        } else {
            IndexState::NotWatching
        });
        let mut last_save = Instant::now();
        let mut last_read = Instant::now();
        loop {
            match messages.recv_timeout(SAVE_EVERY.min(READ_AGAIN_EVERY)) {
                Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => break,
                Ok(Message::Change(first)) => {
                    let Some(batch) = collect_batch(first, &messages) else {
                        break;
                    };
                    if self.follow(batch) == Followed::NotEverything && watching {
                        watching = false;
                        self.set_state(IndexState::NotWatching);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            if !watching && last_read.elapsed() >= READ_AGAIN_EVERY {
                self.reconcile();
                last_read = Instant::now();
            }
            if last_save.elapsed() >= SAVE_EVERY {
                // A failed save is tried again next time; the index itself is fine.
                let _ = self.save_if_changed();
                last_save = Instant::now();
            }
        }
        self.finish(watcher);
    }

    fn finish(&self, watcher: Option<RecommendedWatcher>) {
        drop(watcher);
        let _ = self.save_if_changed();
        self.set_state(IndexState::Idle);
    }

    /// Acts on a batch of reported changes.
    fn follow(&self, batch: Vec<notify::Result<notify::Event>>) -> Followed {
        let mut paths = Vec::new();
        // Folders whose changes the watcher lost track of: each is read whole.
        let mut lost = Vec::new();
        let mut read_all = false;
        let mut followed = Followed::Everything;
        for change in batch {
            match change {
                Ok(event) if event.need_rescan() && event.paths.is_empty() => read_all = true,
                Ok(event) if event.need_rescan() => lost.extend(event.paths),
                Ok(event) => paths.extend(event.paths),
                Err(error) => match error.kind {
                    // A folder that vanished, or that cannot be read and so cannot
                    // be watched either: its own listing says as much.
                    notify::ErrorKind::PathNotFound => paths.extend(error.paths),
                    notify::ErrorKind::Io(ref io)
                        if io.kind() == io::ErrorKind::PermissionDenied =>
                    {
                        paths.extend(error.paths);
                    }
                    // Out of watches: from now on some changes go unreported.
                    notify::ErrorKind::MaxFilesWatch => {
                        followed = Followed::NotEverything;
                        read_all = true;
                    }
                    // The watcher lost track: only reading everything again is safe.
                    _ => read_all = true,
                },
            }
        }
        let mut folder_guard = self.lock_folder();
        let Some(folder) = folder_guard.as_mut() else {
            return followed;
        };
        let targets = if read_all {
            None
        } else {
            targets_for(&read_index(&self.index).files, folder, &paths, &lost)
        };
        let Some(targets) = targets else {
            drop(folder_guard);
            self.reconcile();
            return followed;
        };
        if targets.is_empty() {
            return followed;
        }
        let reader = Reader::new(&folder.root, &self.cancel);
        if let Outcome::Done { changed } = update(&self.index, &reader, &targets) {
            folder.changed |= changed;
        }
        compact_if_needed(&self.index);
        followed
    }

    /// Reads the whole folder and brings the index in line with it.
    pub fn reconcile(&self) {
        let mut folder = self.lock_folder();
        let Some(folder) = folder.as_mut() else {
            return;
        };
        let Some(root) = read_index(&self.index).files.find_root(&folder.root_text) else {
            return;
        };
        let reader = Reader::new(&folder.root, &self.cancel);
        let first_reading = read_index(&self.index).files.children(root).is_empty();
        let outcome = if first_reading {
            // Nothing to compare with: add each folder as soon as it is listed.
            first_read::read(self, &reader, root, &folder.root)
        } else {
            let targets = [Target {
                entry: root,
                deep: true,
            }];
            update(&self.index, &reader, &targets)
        };
        if let Outcome::Done { changed } = outcome {
            folder.changed |= changed;
            self.unreadable_folders
                .store(reader.unreadable_folders.into_inner(), Ordering::Relaxed);
            self.non_unicode_names
                .store(reader.non_unicode_names.into_inner(), Ordering::Relaxed);
            compact_if_needed(&self.index);
            if changed {
                // After a whole reading, give back the room the index grew into.
                write_index(&self.index).files.shrink_to_fit();
            }
        }
    }

    /// Saves the index to the data directory now.
    pub fn save(&self) -> io::Result<()> {
        let mut folder = self.lock_folder();
        let Some(folder) = folder.as_mut() else {
            return Err(io::Error::other("no folder is being indexed"));
        };
        self.save_folder(folder)
    }

    fn save_if_changed(&self) -> io::Result<()> {
        let mut folder = self.lock_folder();
        match folder.as_mut() {
            Some(folder) if folder.changed && folder.data_dir.is_some() => self.save_folder(folder),
            _ => Ok(()),
        }
    }

    fn save_folder(&self, folder: &mut Folder) -> io::Result<()> {
        let Some(data_dir) = &folder.data_dir else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the folder was indexed without a data directory",
            ));
        };
        let bytes = {
            let index = read_index(&self.index);
            let Some(root) = index.files.find_root(&folder.root_text) else {
                return Err(io::Error::other("the index holds no such folder"));
            };
            saved::encode(&index.files, root, self.counts())
        };
        saved::write(data_dir, &bytes)?;
        folder.changed = false;
        Ok(())
    }
}

/// Rebuilds the file index without its removed entries once they are many.
/// The caller holds the folder lock, so nothing else changes the index meanwhile.
pub(crate) fn compact_if_needed(index: &RwLock<Index>) {
    let compacted = {
        let index = read_index(index);
        if !index.files.needs_compacting() {
            return;
        }
        index.files.compacted()
    };
    write_index(index).files = compacted;
}

/// Whether a watcher still reports every change.
#[derive(Debug, PartialEq, Eq)]
enum Followed {
    Everything,
    NotEverything,
}

/// A message to the background thread.
enum Message {
    Change(notify::Result<notify::Event>),
    Stop,
}

/// `first` and every change reported soon after it; `None` if told to stop.
fn collect_batch(
    first: notify::Result<notify::Event>,
    messages: &Receiver<Message>,
) -> Option<Vec<notify::Result<notify::Event>>> {
    let mut batch = vec![first];
    let started = Instant::now();
    loop {
        let longest = if batch.len() > FLOOD {
            LONGEST_FLOOD
        } else {
            LONGEST_BATCH
        };
        if started.elapsed() >= longest {
            break;
        }
        match messages.recv_timeout(QUIET) {
            Ok(Message::Change(change)) => batch.push(change),
            Ok(Message::Stop) | Err(RecvTimeoutError::Disconnected) => return None,
            Err(RecvTimeoutError::Timeout) => break,
        }
    }
    Some(batch)
}

/// Starts watching `root` and everything inside it, or `None` if that is not
/// possible here.
fn watch(root: &Path, sender: Sender<Message>) -> Option<RecommendedWatcher> {
    let config = Config::default()
        .with_follow_symlinks(false)
        .with_event_kinds(FOLLOWED_CHANGES);
    let mut watcher = RecommendedWatcher::new(
        move |change| {
            // The thread has stopped if this fails; nothing is left to tell.
            let _ = sender.send(Message::Change(change));
        },
        config,
    )
    .ok()?;
    watcher.watch(root, RecursiveMode::Recursive).ok()?;
    Some(watcher)
}

/// The folders to list again for changes reported at `paths`: the folder each
/// path is in, and the path itself if it is a folder. A path the index does not
/// hold yet leads to the deepest folder it does hold on the way. The folders at
/// `lost`, whose changes the watcher lost track of, are read whole. `None` when
/// the whole indexed folder must be read again.
fn targets_for(
    files: &Files,
    folder: &Folder,
    paths: &[PathBuf],
    lost: &[PathBuf],
) -> Option<Vec<Target>> {
    let mut shallow = HashSet::new();
    let mut deep = HashSet::new();
    for path in lost {
        if folder.root.starts_with(path)
            || folder
                .canonical
                .as_ref()
                .is_some_and(|canonical| canonical.starts_with(path))
        {
            return None;
        }
        match locate(files, folder, path) {
            Some((entry, _)) if files.kind(entry) == EntryKind::Folder => {
                if files.is_root(entry) {
                    return None;
                }
                deep.insert(entry);
            }
            Some((entry, _)) => {
                // A file or package: the folder it is in is read whole.
                match files.parent(entry) {
                    Some(parent) if !files.is_root(parent) => deep.insert(parent),
                    _ => return None,
                };
            }
            None => {}
        }
    }
    for path in paths {
        match locate(files, folder, path) {
            Some((entry, true)) => {
                if files.kind(entry) == EntryKind::Folder {
                    shallow.insert(entry);
                }
                if let Some(parent) = files.parent(entry) {
                    shallow.insert(parent);
                }
            }
            Some((entry, false)) if files.kind(entry) == EntryKind::Folder => {
                shallow.insert(entry);
            }
            _ => {}
        }
    }
    // What is inside a folder read whole is read with it, and must not be read
    // twice: both readings would add the same new entries.
    let inside_deep = |entry: u32, itself: bool| {
        deep.iter()
            .any(|&folder| (itself || folder != entry) && files.is_inside(entry, folder))
    };
    let mut targets: Vec<Target> = deep
        .iter()
        .filter(|&&entry| !inside_deep(entry, false))
        .map(|&entry| Target { entry, deep: true })
        .collect();
    targets.extend(
        shallow
            .into_iter()
            .filter(|&entry| !inside_deep(entry, true))
            .map(|entry| Target { entry, deep: false }),
    );
    Some(targets)
}

/// The entry at `path`, reported by the watcher, as [`Files::find`] finds it;
/// `None` for a path outside the indexed folder or in the data directory.
fn locate(files: &Files, folder: &Folder, path: &Path) -> Option<(u32, bool)> {
    let in_data_dir = [&folder.data_dir, &folder.canonical_data_dir]
        .into_iter()
        .flatten()
        .any(|data_dir| path.starts_with(data_dir));
    if in_data_dir {
        // Saving the index must not count as a change to save again.
        return None;
    }
    let relative = path.strip_prefix(&folder.root).ok().or_else(|| {
        folder
            .canonical
            .as_ref()
            .and_then(|canonical| path.strip_prefix(canonical).ok())
    })?;
    files.find(&Path::new(&folder.root_text).join(relative))
}

/// The background thread of an indexed folder; stopping it is dropping this.
#[derive(Debug)]
pub(crate) struct Indexer {
    thread: Option<JoinHandle<()>>,
    sender: Sender<Message>,
    shared: Arc<Shared>,
}

impl std::fmt::Debug for Message {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Message")
    }
}

impl Drop for Indexer {
    fn drop(&mut self) {
        self.shared.cancel.store(true, Ordering::Relaxed);
        let _ = self.sender.send(Message::Stop);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
