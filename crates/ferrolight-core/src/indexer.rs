//! Keeping the file index of the indexed folders current, in the background.
//!
//! When folders are indexed, a saved index of them is loaded if there is one, so
//! they can be searched at once. A background thread then starts watching the
//! folders, reads all of them and brings the index in line (catching up on what
//! changed while nothing was running, and following what changes meanwhile; with
//! no saved index, each folder is added as soon as it is listed, see
//! [`crate::first_read`]), and from then on follows the
//! operating system reports (see [`FOLLOWED_CHANGES`]): each batch of changed
//! paths is turned into the folders to list again. If the watcher reports that it lost track (an overflow)
//! or an error, the whole folder is read again; if watching cannot start at all,
//! the whole folder is read again every few minutes instead.
//!
//! On Windows an indexed folder is not watched whole: it is watched by itself,
//! without what is inside its folders, and each folder in it whose contents are
//! read is watched whole (see [`top_folders`]). So what happens in a folder whose
//! contents are skipped, such as `AppData`, where apps write all day, is never
//! reported, wakes nothing and cannot overflow the watcher. When the watch on one
//! top folder loses track, only that top folder is read again. The folders watched
//! are worked out again whenever something is made, removed or renamed in the
//! indexed folder itself, or a watch ends, before anything is listed, so a
//! folder made there is watched before it is read; an indexed folder whose own
//! watch ended is watched again then too. What Windows marks to be left out,
//! written there, such as the registry's logs in the user folder, lists nothing.
//! The thread saves the
//! index once it has caught up, now and then after that when something was made,
//! removed or renamed, and once more when it stops.

use std::collections::HashSet;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, RwLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use notify::event::ModifyKind;
use notify::{
    Config, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, WatchPathConfig, Watcher,
};

use rayon::{ThreadPool, ThreadPoolBuilder};

use crate::disk::{folder_rules, left_out_by_attributes, Contents, Reader, Rules, USERS};
use crate::files::{seconds, EntryKind, Files};
use crate::first_read;
use crate::reconcile::{update, Changed, Outcome, Target};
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
/// How often the index is saved, if something was made, removed or renamed: at
/// most, and for each [`SAVED_AT_ONCE`] files and folders it holds, as the whole
/// of it is written. New times alone wait until the thread stops: some program is
/// always writing to a log on a drive, and the next start reads every time again.
const SAVE_EVERY: Duration = Duration::from_secs(60);
const SAVED_AT_ONCE: usize = 100_000;
/// How often the whole folder is read again when it cannot be watched: at most,
/// and only after [`REST`] times as long as the last reading took.
const READ_AGAIN_EVERY: Duration = Duration::from_secs(5 * 60);
const REST: u32 = 20;

/// What the Core and its background thread share.
#[derive(Debug, Default)]
pub(crate) struct Shared {
    pub index: RwLock<Index>,
    /// The folders being indexed. Held throughout every change to the file
    /// index, so only one change runs at a time.
    pub folders: Mutex<Option<Folders>>,
    /// Set to stop the background work, including a read in progress.
    pub cancel: AtomicBool,
    pub state: AtomicU8,
    pub unreadable_folders: AtomicUsize,
    pub non_unicode_names: AtomicUsize,
    pub loaded_saved_index: AtomicBool,
    readers: OnceLock<ThreadPool>,
    /// Lets this crate's tests stop a first reading part-way.
    #[cfg(test)]
    pub hold: crate::first_read::Hold,
    /// Lets this crate's tests watch as on Windows anywhere.
    #[cfg(test)]
    pub watch_top_folders: AtomicBool,
    /// Lets this crate's tests make watching an indexed folder again fail.
    #[cfg(test)]
    pub refuse_root_watch: AtomicBool,
}

/// The folders being indexed, and what is left out of them.
#[derive(Debug)]
pub(crate) struct Folders {
    /// No one inside another, unless that is a drive, or inside an excluded
    /// folder. The drives are last.
    pub roots: Vec<Folder>,
    /// Folders and files left out altogether, as the caller gave them.
    pub excluded: Vec<PathBuf>,
    pub data_dir: Option<PathBuf>,
    pub canonical_data_dir: Option<PathBuf>,
    /// What changed in the index since it was last saved.
    pub changed: Changed,
}

/// One indexed folder.
#[derive(Debug)]
pub(crate) struct Folder {
    /// As the caller gave it; locators start with it.
    pub root: PathBuf,
    pub root_text: String,
    /// Where the root really is, links resolved: some watchers report changes there.
    pub canonical: Option<PathBuf>,
    /// Whether it is an Item itself, found by its own name: every one is but the
    /// home folder and the drives.
    pub item: bool,
    /// Whether it is one of the computer's built-in drives.
    pub drive: bool,
    /// For a drive, the folders in it whose contents are not read with it: the
    /// home folder or one an indexed link leads to, and the `Users` folder if it
    /// holds an indexed folder.
    pub apart: Vec<PathBuf>,
    /// For a drive, the indexed folders in it that are Items themselves, so it
    /// does not list them.
    pub elsewhere: Vec<PathBuf>,
}

impl Folder {
    fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            root_text: root.to_str().unwrap_or_default().to_string(),
            canonical: std::fs::canonicalize(root).ok(),
            item: false,
            drive: false,
            apart: Vec::new(),
            elsewhere: Vec::new(),
        }
    }

    /// Where it really is, as far as that is known.
    fn place(&self) -> &Path {
        self.canonical.as_deref().unwrap_or(&self.root)
    }

    /// When it was last modified, if it is an Item and is there now.
    fn item_modified(&self) -> Option<i64> {
        if !self.item {
            return None;
        }
        let metadata = std::fs::metadata(&self.root).ok()?;
        metadata
            .is_dir()
            .then(|| metadata.modified().map_or(0, seconds))
    }
}

impl Folders {
    /// The indexed folder that `entry` of `files` is in, as its place in `roots`.
    fn root_of(&self, files: &Files, entry: u32) -> Option<usize> {
        let mut at = entry;
        while let Some(parent) = files.parent(at) {
            at = parent;
        }
        let root_text = files.root_path(at);
        self.roots
            .iter()
            .position(|root| root.root_text == root_text)
    }
}

impl Shared {
    pub fn lock_folders(&self) -> MutexGuard<'_, Option<Folders>> {
        // A panic during a change leaves the index whole (see `read_index`).
        self.folders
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

    /// The threads folders are listed on. They are not the ones searches share
    /// out their work on, where a search would wait for a whole reading to end,
    /// and are half as many as the computer has, so a long reading leaves room.
    pub fn readers(&self) -> &ThreadPool {
        self.readers.get_or_init(|| {
            let threads = std::thread::available_parallelism().map_or(1, |n| n.get().div_ceil(2));
            ThreadPoolBuilder::new()
                .num_threads(threads)
                .thread_name(|index| format!("ferrolight-read-{index}"))
                .build()
                .expect("the threads that list folders can be started")
        })
    }

    /// Whether each indexed folder is watched by itself and its top folders,
    /// rather than whole: on Windows.
    fn watches_top_folders(&self) -> bool {
        #[cfg(test)]
        if self.watch_top_folders.load(Ordering::Relaxed) {
            return true;
        }
        cfg!(windows)
    }

    /// Watches again each indexed folder whose watch ended, then brings the
    /// folders watched whole in line with the top folders of the indexed
    /// folders on disk; false if one could not be watched, so some changes
    /// will go unreported. An indexed folder that is gone is not watched until
    /// it is back. When folders are watched whole there are no top folders.
    fn rewatch(&self, watch: &mut Watch, folders: &Folders) -> bool {
        let mut everything = self.watch_roots_again(watch);
        let Some(watched) = watch.top.as_mut() else {
            return everything;
        };
        let wanted: HashSet<PathBuf> = folders
            .roots
            .iter()
            .flat_map(|folder| {
                let reader = Reader::new(folder, &folders.excluded, &self.cancel);
                let listing = reader.contents(&folder.root, Rules::Root, false);
                top_folders(&folder.root, &listing)
            })
            .collect();
        let gone: Vec<PathBuf> = watched.difference(&wanted).cloned().collect();
        for path in gone {
            // Already unwatched if it was removed.
            let _ = watch.watcher.unwatch(&path);
            watched.remove(&path);
        }
        let new: Vec<PathBuf> = wanted.difference(watched).cloned().collect();
        for path in new {
            let config =
                WatchPathConfig::new(RecursiveMode::Recursive).with_user_data(tag_of(&path));
            match watch.watcher.watch_with(&path, config) {
                Ok(()) => {
                    watched.insert(path);
                }
                // Gone again, or unreadable and so not indexed inside either.
                Err(error) if is_gone_or_refused(&error) => {}
                Err(_) => everything = false,
            }
        }
        everything
    }

    /// Watches again each indexed folder whose watch ended; false if one that
    /// is there could not be watched, so changes at its top go unreported.
    fn watch_roots_again(&self, watch: &mut Watch) -> bool {
        let mode = if watch.top.is_some() {
            RecursiveMode::NonRecursive
        } else {
            RecursiveMode::Recursive
        };
        let mut everything = true;
        for (root, watched) in watch.roots.iter_mut().filter(|(_, watched)| !*watched) {
            #[cfg(test)]
            if self.refuse_root_watch.load(Ordering::Relaxed) {
                everything = false;
                continue;
            }
            match watch.watcher.watch(root, mode) {
                Ok(()) => *watched = true,
                // Gone: watched again once it is back and reported at its parent.
                Err(error) if is_gone(&error) => {}
                // Unreadable, or anything else: its changes go unreported.
                Err(_) => everything = false,
            }
        }
        everything
    }

    fn counts(&self) -> Counts {
        Counts {
            unreadable_folders: self.unreadable_folders.load(Ordering::Relaxed) as u64,
            non_unicode_names: self.non_unicode_names.load(Ordering::Relaxed) as u64,
        }
    }

    /// Starts indexing each of `roots`, then of `drives`, that is a folder,
    /// leaving out what is at `excluded`: loads a saved index of them from
    /// `data_dir` if there is one,
    /// then leaves the rest to a background thread. Each of `roots` but `home`
    /// is an Item itself.
    pub fn start(
        self: &Arc<Self>,
        home: Option<&Path>,
        roots: &[PathBuf],
        drives: &[PathBuf],
        excluded: &[PathBuf],
        data_dir: Option<&Path>,
    ) -> io::Result<Indexer> {
        let paths = self.load(home, roots, drives, excluded, data_dir)?;
        let (sender, messages) = mpsc::channel();
        let shared = Arc::clone(self);
        let watcher_sender = sender.clone();
        let thread = std::thread::Builder::new()
            .name("ferrolight-index".to_string())
            .spawn(move || shared.run(&paths, watcher_sender, messages))?;
        Ok(Indexer {
            thread: Some(thread),
            sender,
            shared: Arc::clone(self),
        })
    }

    /// Sets the folders to index, and loads a saved index of them, as
    /// [`Shared::start`] describes; gives the folders to watch.
    fn load(
        &self,
        home: Option<&Path>,
        roots: &[PathBuf],
        drives: &[PathBuf],
        excluded: &[PathBuf],
        data_dir: Option<&Path>,
    ) -> io::Result<Vec<PathBuf>> {
        let roots = indexable(home, roots, drives, excluded);
        if roots.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "no folder to index can be reached, or every one is excluded",
            ));
        }
        let mut folders = self.lock_folders();
        self.cancel.store(false, Ordering::Relaxed);
        let root_texts: Vec<&str> = roots.iter().map(|root| root.root_text.as_str()).collect();
        // Loaded only if it holds at least one of the folders indexed now.
        let loaded = data_dir
            .and_then(|data_dir| saved::load(data_dir, &root_texts))
            .filter(|(files, _)| {
                root_texts
                    .iter()
                    .any(|root| files.find_root(root).is_some())
            });
        self.loaded_saved_index
            .store(loaded.is_some(), Ordering::Relaxed);
        let mut files = match loaded {
            Some((mut files, counts)) => {
                self.unreadable_folders
                    .store(counts.unreadable_folders as usize, Ordering::Relaxed);
                self.non_unicode_names
                    .store(counts.non_unicode_names as usize, Ordering::Relaxed);
                // Excluded since it was saved: left out before anyone searches.
                for path in excluded {
                    files.remove_path(path);
                }
                // On a drive, and added since: listed by itself from now on.
                for path in roots.iter().flat_map(|root| &root.elsewhere) {
                    if let Some(entry) = files.find_item(path) {
                        files.remove(entry);
                    }
                }
                files
            }
            None => {
                self.unreadable_folders.store(0, Ordering::Relaxed);
                self.non_unicode_names.store(0, Ordering::Relaxed);
                Files::default()
            }
        };
        for root in &roots {
            let entry = files.root(&root.root_text);
            files.set_root_item(entry, root.item_modified());
        }
        write_index(&self.index).files = files;
        let paths: Vec<PathBuf> = roots.iter().map(|root| root.root.clone()).collect();
        *folders = Some(Folders {
            roots,
            excluded: excluded.to_vec(),
            data_dir: data_dir.map(Path::to_path_buf),
            canonical_data_dir: data_dir.and_then(|dir| std::fs::canonicalize(dir).ok()),
            changed: Changed::Nothing,
        });
        drop(folders);
        self.set_state(IndexState::Scanning);
        Ok(paths)
    }

    /// The background thread: catch up, then follow changes until stopped.
    fn run(&self, roots: &[PathBuf], sender: Sender<Message>, messages: Receiver<Message>) {
        let mut watch = watch(roots, sender, self.watches_top_folders());
        // Whether every change is reported: if not, the folder is read again now and then.
        let mut watching = match watch.as_mut() {
            Some(watch) => match self.lock_folders().as_ref() {
                Some(folders) => self.rewatch(watch, folders),
                None => true,
            },
            None => false,
        };
        let started = Instant::now();
        watching &= self.catch_up(&messages, watch.as_mut()) == Followed::Everything;
        let mut reading_took = started.elapsed();
        if self.cancel.load(Ordering::Relaxed) {
            self.finish(watch);
            return;
        }
        // Saved as soon as it has caught up, so a first reading is kept if the
        // app ends uncleanly, and its save is not left for the periodic one to
        // do later, while the app sits unused. Nothing is written if the saved
        // index loaded was already current. A failed save is tried again later.
        let _ = self.save_if_changed(Changed::Times);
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
                    if self.follow(batch, watch.as_mut()) == Followed::NotEverything && watching {
                        watching = false;
                        self.set_state(IndexState::NotWatching);
                    }
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
            if !watching && last_read.elapsed() >= READ_AGAIN_EVERY.max(reading_took * REST) {
                if let (Some(watch), Some(folders)) = (watch.as_mut(), self.lock_folders().as_ref())
                {
                    self.rewatch(watch, folders);
                }
                let started = Instant::now();
                self.catch_up(&messages, watch.as_mut());
                reading_took = started.elapsed();
                last_read = Instant::now();
            }
            // Told to stop while reading.
            if self.cancel.load(Ordering::Relaxed) {
                break;
            }
            if last_save.elapsed() >= save_every(read_index(&self.index).files.len()) {
                // A failed save is tried again next time; the index itself is fine.
                let _ = self.save_if_changed(Changed::Items);
                last_save = Instant::now();
            }
        }
        self.finish(watch);
    }

    fn finish(&self, watch: Option<Watch>) {
        drop(watch);
        let _ = self.save_if_changed(Changed::Times);
        self.set_state(IndexState::Idle);
    }

    /// Acts on a batch of reported changes.
    fn follow(
        &self,
        batch: Vec<notify::Result<notify::Event>>,
        mut watch: Option<&mut Watch>,
    ) -> Followed {
        if let Some(watch) = watch.as_mut() {
            watch.forget_ended(&batch);
        }
        let mut paths = Vec::new();
        // Folders whose changes the watcher lost track of: each is read whole.
        let mut lost = Vec::new();
        // Where something was made, removed or renamed, or a watch ended: at
        // the top of an indexed folder, its top folders are worked out again.
        let mut reshaped = Vec::new();
        let mut read_all = false;
        let mut followed = Followed::Everything;
        for change in batch {
            match change {
                // On Windows a top folder's own watch says when it lost track: only
                // that top folder is read whole. Any other watch could be anywhere.
                Ok(event) if event.need_rescan() && event.paths.is_empty() => {
                    match event
                        .user_data()
                        .and_then(|tag| watch.as_deref()?.top_folder(tag))
                    {
                        Some(top) => {
                            reshaped.push(top.clone());
                            lost.push(top);
                        }
                        None => read_all = true,
                    }
                }
                Ok(event) if event.need_rescan() => {
                    reshaped.extend(event.paths.iter().cloned());
                    lost.extend(event.paths);
                }
                Ok(event) => {
                    if reshapes(&event.kind) {
                        reshaped.extend(event.paths.iter().cloned());
                    }
                    paths.extend(event.paths);
                }
                Err(error) => match error.kind {
                    // A folder that vanished, or that cannot be read and so cannot
                    // be watched either: its own listing says as much.
                    notify::ErrorKind::PathNotFound => {
                        reshaped.extend(error.paths.iter().cloned());
                        paths.extend(error.paths);
                    }
                    notify::ErrorKind::Io(ref io)
                        if io.kind() == io::ErrorKind::PermissionDenied =>
                    {
                        reshaped.extend(error.paths.iter().cloned());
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
        let mut folders_guard = self.lock_folders();
        let Some(folders) = folders_guard.as_mut() else {
            return followed;
        };
        // What Windows marks to be left out, written directly in an indexed
        // folder, as the registry's logs in the user folder are, is never an
        // Item: nothing needs listing for it, unless the index holds it, as when
        // a folder there was marked Hidden just now.
        let at_top = |path: &PathBuf| {
            let parent = path.parent();
            folders
                .roots
                .iter()
                .any(|folder| parent == Some(folder.root.as_path()))
        };
        {
            let index = read_index(&self.index);
            let left_out = |path: &PathBuf| {
                at_top(path)
                    && left_out_by_attributes(path)
                    && !matches!(locate(&index.files, folders, path), Some((_, true)))
            };
            paths.retain(|path| !left_out(path));
            reshaped.retain(|path| !left_out(path));
        }
        // Watched before anything is listed, so nothing made meanwhile is missed.
        if let Some(watch) = watch {
            let at_the_top = reshaped.iter().any(|path| {
                at_top(path) || folders.roots.iter().any(|folder| *path == folder.root)
            });
            if (read_all || at_the_top) && !self.rewatch(watch, folders) {
                followed = Followed::NotEverything;
            }
        }
        let targets = if read_all {
            None
        } else {
            targets_for(&read_index(&self.index).files, folders, &paths, &lost)
        };
        let Some(targets) = targets else {
            drop(folders_guard);
            self.reconcile();
            return followed;
        };
        if targets.is_empty() {
            return followed;
        }
        // Each folder's targets are read as on the device its indexed folder is on.
        let mut by_root: Vec<(usize, Vec<Target>)> = Vec::new();
        {
            let index = read_index(&self.index);
            for target in targets {
                let Some(root) = folders.root_of(&index.files, target.entry) else {
                    continue;
                };
                match by_root.iter_mut().find(|(at, _)| *at == root) {
                    Some((_, targets)) => targets.push(target),
                    None => by_root.push((root, vec![target])),
                }
            }
        }
        for (root, targets) in by_root {
            let reader = Reader::new(&folders.roots[root], &folders.excluded, &self.cancel);
            let outcome = self
                .readers()
                .install(|| update(&self.index, &reader, &targets));
            if let Outcome::Done { changed } = outcome {
                folders.changed = folders.changed.max(changed);
                self.update_root_item(&folders.roots[root]);
            }
        }
        compact_if_needed(&self.index);
        followed
    }

    /// Reads every indexed folder whole and brings the index in line with it,
    /// acting meanwhile on what the watcher reports: reading the drives can take
    /// minutes, and a file saved in the home folder is found at once all the same.
    fn catch_up(&self, messages: &Receiver<Message>, mut watch: Option<&mut Watch>) -> Followed {
        let mut followed = Followed::Everything;
        self.reconcile_between(|| {
            // Told to stop, the reading has been cancelled as well.
            let Ok(Message::Change(first)) = messages.try_recv() else {
                return;
            };
            if let Some(batch) = collect_batch(first, messages) {
                if self.follow(batch, watch.as_deref_mut()) == Followed::NotEverything {
                    followed = Followed::NotEverything;
                }
            }
        });
        followed
    }

    /// Reads every indexed folder whole and brings the index in line with it.
    pub fn reconcile(&self) {
        self.reconcile_between(|| {});
    }

    /// As [`Self::reconcile`], calling `between` after each step once every
    /// indexed folder has been read at least once: a change followed in one that
    /// has not been would read the whole of it.
    fn reconcile_between(&self, mut between: impl FnMut()) {
        let Some(steps) = self
            .lock_folders()
            .as_ref()
            .map(|folders| self.steps(folders))
        else {
            return;
        };
        let mut unreadable_folders = 0;
        let mut non_unicode_names = 0;
        let mut any_changed = Changed::Nothing;
        for (at, step) in steps.iter().enumerate() {
            let mut guard = self.lock_folders();
            let Some(folders) = guard.as_mut() else {
                return;
            };
            let Some(folder) = folders.roots.get(step.root) else {
                return;
            };
            let entry = {
                let files = &read_index(&self.index).files;
                let root = files.find_root(&folder.root_text);
                match &step.part {
                    Part::Folder(name) => root.and_then(|root| files.child(root, name)),
                    _ => root,
                }
            };
            let Some(entry) = entry else {
                continue;
            };
            let reader = Reader::new(folder, &folders.excluded, &self.cancel);
            // Looked at again: another thread can have read it since the steps were worked out.
            let holds_nothing = read_index(&self.index).files.children(entry).is_empty();
            let outcome = if step.first_reading && holds_nothing {
                // Nothing to compare with: add each folder as soon as it is listed.
                first_read::read(self, &reader, entry, &folder.root)
            } else {
                let deep = step.part != Part::Top;
                self.readers()
                    .install(|| update(&self.index, &reader, &[Target { entry, deep }]))
            };
            let Outcome::Done { changed } = outcome else {
                return;
            };
            self.update_root_item(folder);
            unreadable_folders += reader.unreadable_folders.into_inner();
            non_unicode_names += reader.non_unicode_names.into_inner();
            folders.changed = folders.changed.max(changed);
            any_changed = any_changed.max(changed);
            compact_if_needed(&self.index);
            drop(guard);
            if !steps[at + 1..].iter().any(|step| step.first_reading) {
                between();
            }
        }
        self.unreadable_folders
            .store(unreadable_folders, Ordering::Relaxed);
        self.non_unicode_names
            .store(non_unicode_names, Ordering::Relaxed);
        if any_changed != Changed::Nothing {
            // After a whole reading, give back the room the index grew into.
            let _folders = self.lock_folders();
            write_index(&self.index).files.shrink_to_fit();
        }
    }

    /// The steps a whole reading is made in: those never read before first.
    ///
    /// A drive read before is brought in line one of its folders at a time, as
    /// what is listed is held in memory until it has been compared; a folder
    /// moved between two of them while nothing was running is then taken for
    /// one removed and one added.
    fn steps(&self, folders: &Folders) -> Vec<Step> {
        let files = &read_index(&self.index).files;
        let mut steps = Vec::new();
        for (root, folder) in folders.roots.iter().enumerate() {
            let held = files
                .find_root(&folder.root_text)
                .map_or(&[][..], |root| files.children(root));
            let first_reading = held.is_empty();
            let mut add = |part| {
                steps.push(Step {
                    root,
                    part,
                    first_reading,
                });
            };
            if first_reading || !folder.drive {
                add(Part::Whole);
                continue;
            }
            // A folder found only now is read whole with the top.
            add(Part::Top);
            for &entry in held {
                if files.kind(entry) == EntryKind::Folder {
                    add(Part::Folder(files.name(entry).to_string()));
                }
            }
        }
        steps.sort_by_key(|step| !step.first_reading);
        steps
    }

    /// Makes the root of `folder` an Item while the folder is on disk, if it is
    /// to be one.
    fn update_root_item(&self, folder: &Folder) {
        if !folder.item {
            return;
        }
        // Before the index is held: a network drive can be slow to answer.
        let modified = folder.item_modified();
        let files = &mut write_index(&self.index).files;
        if let Some(root) = files.find_root(&folder.root_text) {
            files.set_root_item(root, modified);
        }
    }

    /// Saves the index to the data directory now.
    pub fn save(&self) -> io::Result<()> {
        let mut folders = self.lock_folders();
        let Some(folders) = folders.as_mut() else {
            return Err(io::Error::other("no folder is being indexed"));
        };
        self.save_folders(folders)
    }

    /// Saves the index if what changed since it was last saved is `least` or more.
    fn save_if_changed(&self, least: Changed) -> io::Result<()> {
        let mut folders = self.lock_folders();
        match folders.as_mut() {
            Some(folders) if folders.changed >= least && folders.data_dir.is_some() => {
                self.save_folders(folders)
            }
            _ => Ok(()),
        }
    }

    fn save_folders(&self, folders: &mut Folders) -> io::Result<()> {
        let Some(data_dir) = &folders.data_dir else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the folders were indexed without a data directory",
            ));
        };
        let bytes = {
            let index = read_index(&self.index);
            let roots: Vec<u32> = folders
                .roots
                .iter()
                .filter_map(|folder| index.files.find_root(&folder.root_text))
                .collect();
            saved::encode(&index.files, &roots, self.counts())
        };
        saved::write(data_dir, &bytes)?;
        folders.changed = Changed::Nothing;
        Ok(())
    }
}

/// How often an index of `entries` files and folders is saved while it changes.
fn save_every(entries: usize) -> Duration {
    SAVE_EVERY.mul_f64((entries as f64 / SAVED_AT_ONCE as f64).max(1.0))
}

/// One step of reading every indexed folder whole.
struct Step {
    /// The indexed folder's place in [`Folders::roots`].
    root: usize,
    part: Part,
    /// The index holds nothing of the indexed folder yet.
    first_reading: bool,
}

/// What of an indexed folder a [`Step`] reads.
#[derive(PartialEq)]
enum Part {
    Whole,
    /// What is directly inside it.
    Top,
    /// The folder of this name directly inside it, whole.
    Folder(String),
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

/// What is watched.
struct Watch {
    watcher: RecommendedWatcher,
    /// Each indexed folder, and whether it is watched now: a watch the watcher
    /// ended, as Windows does when it cannot watch a folder again after a
    /// change, is made again by [`Shared::rewatch`].
    roots: Vec<(PathBuf, bool)>,
    /// When each indexed folder is watched by itself and its top folders: the
    /// top folders watched whole now.
    top: Option<HashSet<PathBuf>>,
}

impl Watch {
    /// The top folder watched now whose watch carries `tag`.
    fn top_folder(&self, tag: u64) -> Option<PathBuf> {
        self.top
            .as_ref()?
            .iter()
            .find(|top| tag_of(top) == tag)
            .cloned()
    }

    /// Forgets the indexed folders and top folders the watcher stopped
    /// watching in `batch`, as they were removed, renamed or failed, so they
    /// are watched again if wanted.
    fn forget_ended(&mut self, batch: &[notify::Result<notify::Event>]) {
        for change in batch {
            let ended: &[PathBuf] = match change {
                Ok(event)
                    if matches!(
                        event.kind,
                        EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_))
                    ) =>
                {
                    &event.paths
                }
                Err(error) => &error.paths,
                Ok(_) => &[],
            };
            for path in ended {
                let root = self.roots.iter_mut().find(|(root, _)| root == path);
                let was_watched = match root {
                    Some((_, watched)) => std::mem::replace(watched, false),
                    None => self.top.as_mut().is_some_and(|top| top.remove(path)),
                };
                if was_watched {
                    // Already unwatched if the watcher ended it; else let go of it.
                    let _ = self.watcher.unwatch(path);
                }
            }
        }
    }
}

/// The tag the watch on the top folder at `path` carries, so a report that it
/// lost track of changes says which top folder to read again.
// shortcut: two top folders whose paths hash alike would be mistaken for each other, 1 in 2^64.
fn tag_of(path: &Path) -> u64 {
    BuildHasherDefault::<DefaultHasher>::default().hash_one(path)
}

/// Whether a change of `kind` can make, remove or rename a folder; a write, or
/// a change to metadata, cannot. A kind the watcher could not tell might.
fn reshapes(kind: &EventKind) -> bool {
    matches!(
        kind,
        EventKind::Create(_)
            | EventKind::Remove(_)
            | EventKind::Modify(ModifyKind::Name(_))
            | EventKind::Any
            | EventKind::Other
    )
}

/// Whether watching failed because the folder is gone or cannot be read.
fn is_gone_or_refused(error: &notify::Error) -> bool {
    is_gone(error)
        || matches!(&error.kind, notify::ErrorKind::Io(io) if io.kind() == io::ErrorKind::PermissionDenied)
}

/// Whether watching failed because the folder is gone.
fn is_gone(error: &notify::Error) -> bool {
    match &error.kind {
        notify::ErrorKind::PathNotFound => true,
        notify::ErrorKind::Io(io) => io.kind() == io::ErrorKind::NotFound,
        _ => false,
    }
}

/// The folders in the indexed folder at `root`, as `listing` holds them, that
/// are watched whole when the indexed folder is watched by its top folders:
/// each one whose contents are read.
pub(crate) fn top_folders(root: &Path, listing: &Contents) -> Vec<PathBuf> {
    let Contents::Listed(listed) = listing else {
        return Vec::new();
    };
    let root_name = root.file_name().and_then(|name| name.to_str());
    listed
        .iter()
        .filter(|scanned| matches!(scanned.contents, Contents::NotListed))
        .filter(|scanned| folder_rules(&scanned.name, root_name, true) == Rules::Read)
        .map(|scanned| root.join(&scanned.name))
        .collect()
}

/// Starts watching each of `roots`: everything inside them, or with
/// `top_folders` only themselves (their top folders are watched by
/// [`Shared::rewatch`], which also tries again to watch one that could not be
/// watched here). `None` if nothing can be watched on this computer.
fn watch(roots: &[PathBuf], sender: Sender<Message>, top_folders: bool) -> Option<Watch> {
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
    let mode = if top_folders {
        RecursiveMode::NonRecursive
    } else {
        RecursiveMode::Recursive
    };
    let roots = roots
        .iter()
        .map(|root| (root.clone(), watcher.watch(root, mode).is_ok()))
        .collect();
    Some(Watch {
        watcher,
        roots,
        top: top_folders.then(HashSet::new),
    })
}

/// The folders to list again for changes reported at `paths`: the folder each
/// path is in, and the path itself if it is a folder. A path the index does not
/// hold yet leads to the deepest folder it does hold on the way. The folders at
/// `lost`, whose changes the watcher lost track of, are read whole. `None` when
/// the whole indexed folder must be read again.
fn targets_for(
    files: &Files,
    folders: &Folders,
    paths: &[PathBuf],
    lost: &[PathBuf],
) -> Option<Vec<Target>> {
    let mut shallow = HashSet::new();
    let mut deep = HashSet::new();
    for path in lost {
        let holds_a_root = folders.roots.iter().any(|folder| {
            folder.root.starts_with(path)
                || folder
                    .canonical
                    .as_ref()
                    .is_some_and(|canonical| canonical.starts_with(path))
        });
        if holds_a_root {
            return None;
        }
        match locate(files, folders, path) {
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
        match locate(files, folders, path) {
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
/// `None` for a path outside the indexed folders, in an excluded folder or in
/// the data directory.
fn locate(files: &Files, folders: &Folders, path: &Path) -> Option<(u32, bool)> {
    let in_data_dir = [&folders.data_dir, &folders.canonical_data_dir]
        .into_iter()
        .flatten()
        .any(|data_dir| path.starts_with(data_dir));
    if in_data_dir {
        // Saving the index must not count as a change to save again.
        return None;
    }
    let path = folders.roots.iter().find_map(|folder| {
        let relative = path.strip_prefix(&folder.root).ok().or_else(|| {
            folder
                .canonical
                .as_ref()
                .and_then(|canonical| path.strip_prefix(canonical).ok())
        })?;
        Some(Path::new(&folder.root_text).join(relative))
    })?;
    if folders
        .excluded
        .iter()
        .any(|excluded| path.starts_with(excluded))
    {
        // Nothing in it is indexed, so nothing there needs listing again.
        return None;
    }
    files.find(&path)
}

/// Each of `roots`, then of `drives`, that can be indexed: a folder that can be
/// reached, whose path is valid Unicode, that is not inside one kept before it
/// or inside or at an excluded path; one of `roots` inside a drive is kept. The
/// first of two the same is kept. A drive macOS starts up from holds its system,
/// and is left out. Each of `roots` but `home` is an Item.
fn indexable(
    home: Option<&Path>,
    roots: &[PathBuf],
    drives: &[PathBuf],
    excluded: &[PathBuf],
) -> Vec<Folder> {
    let reachable = |root: &&PathBuf| {
        std::fs::metadata(root).is_ok_and(|metadata| metadata.is_dir())
            && root.to_str().is_some()
            && !excluded.iter().any(|excluded| root.starts_with(excluded))
    };
    let mut kept = outermost(&roots.iter().filter(reachable).collect::<Vec<_>>());
    for folder in &mut kept {
        folder.item = home != Some(&folder.root);
    }
    let is_start_up = |drive: &Path| drive.join("System/Library/CoreServices").is_dir();
    for drive in drives.iter().filter(reachable) {
        let mut folder = Folder::new(drive);
        let is_in = |other: &Folder| folder.place().starts_with(other.place());
        if kept.iter().any(is_in) || is_start_up(drive) {
            continue;
        }
        folder.drive = true;
        for other in &kept {
            if other.item {
                folder.elsewhere.push(other.root.clone());
            }
            let Ok(inside) = other.place().strip_prefix(folder.place()) else {
                continue;
            };
            let there = folder.root.join(inside);
            // The same path, or on Windows and macOS the same in other letters;
            // where a link leads is another path, which the drive lists.
            if other.item && there.as_os_str().eq_ignore_ascii_case(&other.root) {
                folder.elsewhere.push(there);
            } else {
                folder.apart.push(there);
            }
            if inside.starts_with(USERS) {
                folder.apart.push(folder.root.join(USERS));
            }
        }
        kept.push(folder);
    }
    kept
}

/// Each of `reachable` that is not inside another; the first of two the same.
fn outermost(reachable: &[&PathBuf]) -> Vec<Folder> {
    let mut kept: Vec<Folder> = Vec::new();
    for (at, root) in reachable.iter().enumerate() {
        let inside_another = reachable.iter().enumerate().any(|(other_at, other)| {
            other_at != at && root.starts_with(other) && (*other != *root || other_at < at)
        });
        if inside_another {
            continue;
        }
        kept.push(Folder::new(root));
    }
    kept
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

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::atomic::Ordering;
    use std::sync::mpsc::{self, Receiver};
    use std::time::{Duration, Instant, UNIX_EPOCH};

    use notify::event::{Flag, ModifyKind};
    use notify::{Event, EventKind, Watcher};

    use super::{save_every, tag_of, top_folders, watch, Changed, Followed, Message, Watch};
    use crate::disk::{Contents, Scanned};
    use crate::files::EntryKind;
    use crate::test_support::{eventually, found, TempFolder};
    use crate::{read_index, Core, IndexState, Kind};

    fn scanned(name: &str, kind: EntryKind, contents: Contents) -> Scanned {
        Scanned {
            name: name.to_string(),
            kind,
            modified: 0,
            contents,
        }
    }

    #[test]
    fn the_top_folders_watched_are_the_ones_whose_contents_are_read() {
        let root = Path::new("/home/someone");
        let listing = Contents::Listed(vec![
            scanned("Documents", EntryKind::Folder, Contents::NotListed),
            scanned("notes.txt", EntryKind::File, Contents::Skipped),
            scanned(".cache", EntryKind::Folder, Contents::NotListed),
            scanned("node_modules", EntryKind::Folder, Contents::NotListed),
            // Skipped for its attributes, as a Hidden `AppData` is.
            scanned("Hidden", EntryKind::Folder, Contents::Skipped),
            scanned("Downloads", EntryKind::Folder, Contents::NotListed),
        ]);

        let mut watched = top_folders(root, &listing);
        watched.sort();

        assert_eq!(
            watched,
            [root.join("Documents"), root.join("Downloads")].map(PathBuf::from)
        );
        assert!(top_folders(root, &Contents::Unreadable).is_empty());
    }

    /// A Core that watches as on Windows, indexing `tree`, once it is watching.
    fn watching_by_top_folders(tree: &TempFolder) -> Core {
        let core = Core::new();
        core.shared.watch_top_folders.store(true, Ordering::Relaxed);
        core.index_folder(tree.path(), None).unwrap();
        eventually("watching", || {
            core.index_status().state == IndexState::Watching
        });
        core
    }

    #[test]
    fn watched_by_its_top_folders_a_change_deep_in_one_is_followed() {
        let tree = TempFolder::new("topwatch-deep");
        tree.file("Documents/Taxes/2025/receipt.txt");
        let core = watching_by_top_folders(&tree);

        tree.file("Documents/Taxes/2025/fresh idea.txt");

        eventually("the new file is found", || {
            found(&core, "fresh") == [(Kind::File, tree.at("Documents/Taxes/2025/fresh idea.txt"))]
        });
    }

    #[test]
    fn watched_by_its_top_folders_a_folder_made_at_the_top_is_watched_too() {
        let tree = TempFolder::new("topwatch-new");
        tree.file("Documents/receipt.txt");
        let core = watching_by_top_folders(&tree);

        std::fs::create_dir(tree.at("Projects")).unwrap();
        eventually("the new folder is found", || {
            found(&core, "projects") == [(Kind::Folder, tree.at("Projects"))]
        });
        tree.file("Projects/Deeper/fresh idea.txt");

        eventually("the file made in it later is found", || {
            found(&core, "fresh") == [(Kind::File, tree.at("Projects/Deeper/fresh idea.txt"))]
        });
    }

    #[test]
    fn watched_by_its_top_folders_a_top_folder_renamed_is_followed_under_its_new_name() {
        let tree = TempFolder::new("topwatch-rename");
        tree.file("Before/receipt.txt");
        let core = watching_by_top_folders(&tree);

        std::fs::rename(tree.at("Before"), tree.at("After")).unwrap();
        eventually("the folder is found by its new name", || {
            found(&core, "receipt") == [(Kind::File, tree.at("After/receipt.txt"))]
        });
        tree.file("After/fresh idea.txt");

        eventually("a file made in it is found at its new path", || {
            found(&core, "fresh") == [(Kind::File, tree.at("After/fresh idea.txt"))]
        });
    }

    #[test]
    fn watched_by_its_top_folders_a_top_folder_removed_and_made_again_is_watched_again() {
        let tree = TempFolder::new("topwatch-again");
        tree.file("Inbox/old.txt");
        let core = watching_by_top_folders(&tree);

        std::fs::remove_dir_all(tree.at("Inbox")).unwrap();
        eventually("the folder is gone", || found(&core, "inbox").is_empty());
        std::fs::create_dir(tree.at("Inbox")).unwrap();
        eventually("the folder is back", || {
            found(&core, "inbox") == [(Kind::Folder, tree.at("Inbox"))]
        });
        tree.file("Inbox/fresh idea.txt");

        eventually("a file made in it is found", || {
            found(&core, "fresh") == [(Kind::File, tree.at("Inbox/fresh idea.txt"))]
        });
    }

    #[test]
    fn watched_by_its_top_folders_nothing_is_found_inside_a_top_folder_whose_contents_are_skipped()
    {
        let tree = TempFolder::new("topwatch-skipped");
        tree.file(".cache/old.txt");
        tree.file("Documents/receipt.txt");
        let core = watching_by_top_folders(&tree);

        tree.file(".cache/fresh idea.txt");
        tree.file("Documents/fresh note.txt");

        eventually("the file in Documents is found", || {
            found(&core, "fresh") == [(Kind::File, tree.at("Documents/fresh note.txt"))]
        });
    }

    /// A Core indexing `tree`, read whole and watched as on Windows, with no
    /// thread following what the watcher reports: each test hands
    /// [`super::Shared::follow`] the reports it wants acted on. What the watcher
    /// reports itself arrives at the receiver given back, and is acted on by nothing.
    fn followed_by_hand(tree: &TempFolder) -> (Core, Watch, Receiver<Message>) {
        let core = Core::new();
        let shared = &core.shared;
        shared.watch_top_folders.store(true, Ordering::Relaxed);
        let roots = shared
            .load(
                Some(tree.path()),
                &[tree.path().to_path_buf()],
                &[],
                &[],
                None,
            )
            .unwrap();
        let (sender, reports) = mpsc::channel();
        let mut watch = watch(&roots, sender, true).expect("the folder can be watched");
        assert!(shared.rewatch(&mut watch, shared.lock_folders().as_ref().unwrap()));
        shared.reconcile();
        (core, watch, reports)
    }

    #[test]
    fn on_a_drive_holding_the_home_folder_nothing_beside_it_or_windows_own_is_watched() {
        let drive = TempFolder::new("topwatch-drive");
        drive.file("Users/me/Documents/plan.txt");
        drive.file("Users/me/.cache/junk.txt");
        drive.file("Users/someone else/plan.txt");
        drive.file("Windows/plan.txt");
        drive.file("Sayusha/plan.txt");
        let core = Core::new();
        let shared = &core.shared;
        shared.watch_top_folders.store(true, Ordering::Relaxed);

        let roots = shared
            .load(
                Some(&drive.at("Users/me")),
                &[drive.at("Users/me")],
                &[drive.path().into()],
                &[],
                None,
            )
            .unwrap();
        let (sender, _reports) = mpsc::channel();
        let mut watch = watch(&roots, sender, true).expect("the folders can be watched");
        assert!(shared.rewatch(&mut watch, shared.lock_folders().as_ref().unwrap()));

        assert_eq!(roots, [drive.at("Users/me"), drive.path().into()]);
        let mut watched: Vec<PathBuf> = watch.top.unwrap().into_iter().collect();
        watched.sort();
        assert_eq!(
            watched,
            [drive.at("Sayusha"), drive.at("Users/me/Documents")]
        );
    }

    #[test]
    fn a_change_is_followed_while_a_drive_is_still_compared_with_the_saved_index() {
        let home = TempFolder::new("between-home");
        home.file("plan.txt");
        let drive = TempFolder::new("between-drive");
        for folder in ["Music", "Photos", "Work"] {
            drive.file(&format!("{folder}/{folder} plan.txt"));
        }
        // One with nothing in it is as one never read, and holds up nothing.
        let empty = TempFolder::new("between-empty");
        let core = Core::new();
        let shared = &core.shared;
        shared
            .load(
                Some(home.path()),
                &[home.path().into()],
                &[drive.path().into(), empty.path().into()],
                &[],
                None,
            )
            .unwrap();

        // Read for the first time, a drive is not interrupted.
        let mut calls = 0;
        shared.reconcile_between(|| calls += 1);
        assert_eq!(calls, 1);

        // The empty drive, the home folder, the other drive's top, and each folder still in it.
        let mut found_after = Vec::new();
        let saved = home.at("letter.txt");
        shared.reconcile_between(|| {
            if found_after.is_empty() {
                std::fs::write(&saved, "").unwrap();
                std::fs::remove_dir_all(drive.at("Work")).unwrap();
                let changes = vec![written(saved.clone()), written(drive.at("Work"))];
                shared.follow(changes, None);
            }
            found_after.push(found(&core, "letter").len());
        });
        assert_eq!(found_after, [1; 5]);
        assert_eq!(found(&core, "work"), []);
        assert_eq!(found(&core, "music").len(), 2);
    }

    #[test]
    fn read_by_two_threads_at_once_every_file_is_found_once() {
        let trees: Vec<TempFolder> = (0..12).map(|_| TempFolder::new("read-twice")).collect();
        let roots: Vec<PathBuf> = trees.iter().map(|tree| tree.path().into()).collect();
        for tree in &trees {
            tree.file("Trips/plan.jpg");
        }
        for _ in 0..20 {
            let core = Core::new();
            core.shared.load(None, &roots, &[], &[], None).unwrap();
            let ready = std::sync::Barrier::new(3);

            std::thread::scope(|scope| {
                for _ in 0..3 {
                    scope.spawn(|| {
                        ready.wait();
                        core.shared.reconcile();
                    });
                }
            });

            assert_eq!(found(&core, "plan").len(), trees.len());
        }
    }

    #[test]
    fn what_is_reported_while_catching_up_is_acted_on_before_it_ends() {
        let tree = TempFolder::new("catch-up");
        let plan = tree.file("plan.txt");
        let (core, mut watch, _) = followed_by_hand(&tree);
        let (sender, messages) = mpsc::channel();
        sender.send(Message::Change(written(plan))).unwrap();

        let followed = core.shared.catch_up(&messages, Some(&mut watch));

        assert_eq!(followed, Followed::Everything);
        assert!(messages.try_recv().is_err(), "nothing is left to act on");
    }

    #[test]
    fn one_folder_that_cannot_be_watched_leaves_the_others_watched() {
        let tree = TempFolder::new("watch-some");
        let (sender, _reports) = mpsc::channel();

        let watch = watch(&[tree.path().into(), tree.at("Not There")], sender, false);

        let watched: Vec<bool> = watch.unwrap().roots.iter().map(|root| root.1).collect();
        assert_eq!(watched, [true, false]);
    }

    #[test]
    fn while_it_runs_the_index_is_saved_for_what_was_made_and_not_for_what_was_written_to() {
        let tree = TempFolder::new("save-worth");
        let data = TempFolder::new("save-worth-data");
        let log = tree.file("Logs/service.log");
        let core = Core::new();
        core.index_folder(tree.path(), Some(data.path())).unwrap();
        eventually("watching", || {
            core.index_status().state == IndexState::Watching
        });
        let saved = || std::fs::read(data.path().join("file-index.bin")).unwrap();
        let first = saved();
        let written_at = |time: i64| {
            let files = &read_index(&core.shared.index).files;
            let entry = files.find(Path::new(&log)).unwrap().0;
            files.modified(entry) == time
        };

        std::fs::File::options()
            .write(true)
            .open(&log)
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(1_000_000_000))
            .unwrap();
        eventually("the time is followed", || written_at(1_000_000_000));
        core.shared.save_if_changed(Changed::Items).unwrap();
        assert_eq!(saved(), first, "not saved for a time alone");

        tree.file("Logs/new.log");
        eventually("the new file is found", || {
            found(&core, "new.log") == [(Kind::File, tree.at("Logs/new.log"))]
        });
        core.shared.save_if_changed(Changed::Items).unwrap();
        let second = saved();
        assert_ne!(second, first, "saved for a new file");

        std::fs::File::options()
            .write(true)
            .open(&log)
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(1_100_000_000))
            .unwrap();
        eventually("the time is followed", || written_at(1_100_000_000));
        drop(core);
        assert_ne!(saved(), second, "the time is kept once it stops");
    }

    #[test]
    fn a_large_index_is_saved_less_often_as_all_of_it_is_written() {
        assert_eq!(save_every(0), Duration::from_secs(60));
        assert_eq!(save_every(100_000), Duration::from_secs(60));
        assert_eq!(save_every(1_000_000), Duration::from_secs(600));
    }

    #[test]
    fn a_search_does_not_wait_for_the_threads_that_list_folders() {
        let tree = TempFolder::new("busy-readers");
        tree.file("plan.txt");
        let core = Core::new();
        core.index_folder(tree.path(), None).unwrap();
        core.reconcile();
        let (release, held) = mpsc::channel::<()>();
        let held = std::sync::Mutex::new(held);

        std::thread::scope(|scope| {
            // Every thread that lists folders is busy until the search is done.
            let readers = core.shared.readers();
            scope.spawn(|| readers.broadcast(|_| held.lock().unwrap().recv().is_err()));
            assert_eq!(found(&core, "plan"), [(Kind::File, tree.at("plan.txt"))]);
            drop(release);
        });
    }

    /// What `notify` reports on Windows when the watcher's buffer overflowed:
    /// it lost track of changes, and cannot say where.
    fn lost_track_of_everything() -> notify::Result<Event> {
        Ok(Event::new(EventKind::Other).set_flag(Flag::Rescan))
    }

    /// What `notify` reports on Windows when the buffer of the watch on the top
    /// folder at `folder` overflowed: that watch lost track of changes.
    fn lost_track_in(folder: &Path) -> notify::Result<Event> {
        Ok(Event::new(EventKind::Other)
            .set_flag(Flag::Rescan)
            .set_user_data(tag_of(folder)))
    }

    #[test]
    fn when_a_top_folders_watch_lost_track_only_that_top_folder_is_read_again() {
        let tree = TempFolder::new("lost-one");
        tree.file("Documents/receipt.txt");
        tree.file("Downloads/setup.exe");
        let (core, mut watch, _unread) = followed_by_hand(&tree);
        // Never reported: what the watcher reports is acted on by nothing here.
        tree.file("Downloads/Unzipped/lost note.txt");
        tree.file("Documents/lost plan.txt");

        let followed = core
            .shared
            .follow(vec![lost_track_in(&tree.at("Downloads"))], Some(&mut watch));

        assert_eq!(followed, Followed::Everything);
        assert_eq!(
            found(&core, "lost"),
            [(Kind::File, tree.at("Downloads/Unzipped/lost note.txt"))],
            "Documents, whose watch lost nothing, is not read again"
        );
    }

    fn is_watched(watch: &Watch, folder: &Path) -> bool {
        watch.top.as_ref().unwrap().contains(folder)
    }

    #[test]
    fn when_the_watcher_lost_track_of_everything_every_folder_is_read_again_and_a_new_top_folder_watched(
    ) {
        let tree = TempFolder::new("lost-everything");
        tree.file("Documents/receipt.txt");
        let (core, mut watch, _unread) = followed_by_hand(&tree);
        // Never reported: what the watcher reports is acted on by nothing here.
        tree.file("Documents/Taxes/2025/lost note.txt");
        tree.file("Projects/lost plan.txt");
        assert!(found(&core, "lost").is_empty());

        let followed = core
            .shared
            .follow(vec![lost_track_of_everything()], Some(&mut watch));

        assert_eq!(followed, Followed::Everything);
        assert_eq!(
            found(&core, "lost"),
            [
                (Kind::File, tree.at("Documents/Taxes/2025/lost note.txt")),
                (Kind::File, tree.at("Projects/lost plan.txt")),
            ]
        );
        assert!(
            is_watched(&watch, &tree.at("Projects")),
            "a top folder made while changes were lost is watched"
        );
    }

    #[test]
    fn a_top_folder_whose_watch_failed_is_read_again_and_watched_again() {
        let tree = TempFolder::new("watch-failed");
        tree.file("Documents/receipt.txt");
        let (core, mut watch, reports) = followed_by_hand(&tree);
        let documents = tree.at("Documents");
        assert!(is_watched(&watch, &documents));
        tree.file("Documents/Deep/lost note.txt");
        // As when Windows ends a watch, its buffer gone or its handle closed:
        // the folder is no longer watched, and an error names it.
        watch.watcher.unwatch(&documents).unwrap();
        let failed = notify::Error::generic("the watch ended").add_path(documents.clone());

        let followed = core.shared.follow(vec![Err(failed)], Some(&mut watch));

        assert_eq!(followed, Followed::Everything);
        assert_eq!(
            found(&core, "lost"),
            [(Kind::File, tree.at("Documents/Deep/lost note.txt"))]
        );
        assert!(is_watched(&watch, &documents));
        // And the new watch works: a file made in it later is reported.
        assert!(
            is_reported(&reports, &tree, "Documents/Deep/fresh idea.txt"),
            "a file made in the folder watched again was not reported within 15 s"
        );
    }

    /// Whether a file made at `relative` in `tree` now is reported within 15 s,
    /// once what was reported before is set aside.
    fn is_reported(reports: &Receiver<Message>, tree: &TempFolder, relative: &str) -> bool {
        while reports.try_recv().is_ok() {}
        tree.file(relative);
        let made: PathBuf = relative.split('/').collect();
        let started = Instant::now();
        loop {
            match reports.recv_timeout(Duration::from_millis(100)) {
                // Ends with it: some watchers report the path with links resolved.
                Ok(Message::Change(Ok(event)))
                    if event.paths.iter().any(|path| path.ends_with(&made)) =>
                {
                    return true;
                }
                _ if started.elapsed() > Duration::from_secs(15) => return false,
                _ => {}
            }
        }
    }

    /// What `notify` reports on Windows when it cannot watch `folder` again
    /// after a change, as when its permissions changed: it has stopped watching it.
    fn watch_refused(folder: &Path) -> notify::Result<Event> {
        let refused = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        Err(notify::Error::io(refused).add_path(folder.to_path_buf()))
    }

    #[test]
    fn an_indexed_folder_whose_watch_failed_is_watched_again_and_what_changed_at_its_top_read() {
        let tree = TempFolder::new("root-watch-failed");
        tree.file("Documents/receipt.txt");
        let (core, mut watch, reports) = followed_by_hand(&tree);
        let root = tree.path().to_path_buf();
        // As Windows ends the watch: the folder is no longer watched, and an error names it.
        watch.watcher.unwatch(&root).unwrap();
        tree.file("lost note.txt");

        let followed = core
            .shared
            .follow(vec![watch_refused(&root)], Some(&mut watch));

        assert_eq!(followed, Followed::Everything);
        assert_eq!(
            found(&core, "lost"),
            [(Kind::File, tree.at("lost note.txt"))]
        );
        assert!(
            is_reported(&reports, &tree, "fresh idea.txt"),
            "a file made in the indexed folder watched again was not reported within 15 s"
        );
    }

    #[test]
    fn an_indexed_folder_that_cannot_be_watched_again_is_not_every_change_followed() {
        let tree = TempFolder::new("root-watch-refused");
        tree.file("Documents/receipt.txt");
        let (core, mut watch, _unread) = followed_by_hand(&tree);
        let root = tree.path().to_path_buf();
        watch.watcher.unwatch(&root).unwrap();
        core.shared.refuse_root_watch.store(true, Ordering::Relaxed);

        let followed = core
            .shared
            .follow(vec![watch_refused(&root)], Some(&mut watch));

        assert_eq!(followed, Followed::NotEverything);
    }

    #[test]
    fn an_indexed_folder_that_cannot_be_watched_again_the_index_says_it_is_not_watching() {
        let tree = TempFolder::new("root-watch-refused-state");
        tree.file("Documents/receipt.txt");
        let core = watching_by_top_folders(&tree);
        core.shared.refuse_root_watch.store(true, Ordering::Relaxed);

        let indexer = core.indexer.lock().unwrap();
        indexer
            .as_ref()
            .unwrap()
            .sender
            .send(Message::Change(watch_refused(tree.path())))
            .unwrap();
        drop(indexer);

        eventually("not watching", || {
            core.index_status().state == IndexState::NotWatching
        });
    }

    /// What `notify` reports when the file at `path` was written to.
    fn written(path: PathBuf) -> notify::Result<Event> {
        Ok(Event::new(EventKind::Modify(ModifyKind::Any)).add_path(path))
    }

    #[test]
    fn a_file_written_at_the_top_does_not_work_out_the_top_folders_again() {
        let tree = TempFolder::new("written-at-top");
        tree.file("Documents/receipt.txt");
        tree.file("notes.txt");
        let (core, mut watch, _unread) = followed_by_hand(&tree);
        // Never reported: what the watcher reports is acted on by nothing here.
        std::fs::create_dir(tree.at("Projects")).unwrap();

        let followed = core
            .shared
            .follow(vec![written(tree.at("notes.txt"))], Some(&mut watch));

        assert_eq!(followed, Followed::Everything);
        assert!(
            !is_watched(&watch, &tree.at("Projects")),
            "writing a file at the top listed the indexed folder again to watch its top folders"
        );
    }

    /// Like `ntuser.dat.LOG1` in the user folder, which Windows writes whenever
    /// it saves the person's part of the registry: a file it marks Hidden and
    /// System, which the index leaves out, so a change to it lists nothing.
    #[cfg(windows)]
    #[test]
    fn a_change_to_a_file_windows_hides_at_the_top_lists_nothing() {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Storage::FileSystem::SetFileAttributesW;

        use crate::disk::attributes::{HIDDEN, SYSTEM};

        let tree = TempFolder::new("hidden-at-top");
        tree.file("Documents/receipt.txt");
        let (core, mut watch, _unread) = followed_by_hand(&tree);
        tree.file("ntuser.dat.LOG1");
        let log = tree.at("ntuser.dat.LOG1");
        let wide: Vec<u16> = log.as_os_str().encode_wide().chain([0]).collect();
        // SAFETY: `wide` is a NUL-terminated path.
        assert_ne!(
            unsafe { SetFileAttributesW(wide.as_ptr(), HIDDEN | SYSTEM) },
            0
        );
        // Never reported: found only if the indexed folder is listed again.
        tree.file("sneaky.txt");

        let followed = core.shared.follow(vec![written(log)], Some(&mut watch));

        assert_eq!(followed, Followed::Everything);
        assert!(
            found(&core, "sneaky").is_empty(),
            "a change to a Hidden and System file at the top listed the indexed folder again"
        );
    }

    #[test]
    fn out_of_watches_every_folder_is_read_again_and_not_every_change_is_followed() {
        let tree = TempFolder::new("out-of-watches");
        tree.file("Documents/receipt.txt");
        let (core, mut watch, _unread) = followed_by_hand(&tree);
        tree.file("Documents/Deep/lost note.txt");
        let out_of_watches = notify::Error::new(notify::ErrorKind::MaxFilesWatch);

        let followed = core
            .shared
            .follow(vec![Err(out_of_watches)], Some(&mut watch));

        assert_eq!(followed, Followed::NotEverything);
        assert_eq!(
            found(&core, "lost"),
            [(Kind::File, tree.at("Documents/Deep/lost note.txt"))]
        );
    }

    #[test]
    fn out_of_watches_the_index_says_it_is_not_watching() {
        let tree = TempFolder::new("out-of-watches-state");
        tree.file("Documents/receipt.txt");
        let core = watching_by_top_folders(&tree);

        let indexer = core.indexer.lock().unwrap();
        let out_of_watches = notify::Error::new(notify::ErrorKind::MaxFilesWatch);
        indexer
            .as_ref()
            .unwrap()
            .sender
            .send(Message::Change(Err(out_of_watches)))
            .unwrap();
        drop(indexer);

        eventually("not watching", || {
            core.index_status().state == IndexState::NotWatching
        });
    }
}
