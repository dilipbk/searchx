//! The first reading of a folder into an index that holds nothing of it yet.
//!
//! With nothing to compare against, each folder's entries are added to the index
//! as soon as that folder has been listed, so searches find them while the rest
//! is still being read, and the counts in the status grow as it goes.
//!
//! Folders are listed in parallel. Each listing is sent to the thread that asked
//! for the reading, which adds the entries, a batch per hold of the write lock.
//! The threads that list never touch the index: a search holds the read lock
//! while it waits for those same threads, so one of them waiting for the write
//! lock could stall both. A folder is listed only after the listing it appears
//! in has been sent, so its entry is always added before its contents.
//!
//! What is skipped follows the same rules as every other reading (see
//! [`crate::disk`]). Changes made meanwhile are reported by the watcher, which
//! started before the reading, and are followed once it ends.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

use crate::disk::{folder_rules, Contents, Reader, Rules};
use crate::files::EntryKind;
use crate::indexer::Shared;
use crate::reconcile::{Outcome, CHANGES_PER_LOCK};
use crate::write_index;

#[cfg(test)]
pub(crate) use hold::Hold;

/// What one folder holds, as listed.
struct Listing {
    /// The folder's number in this reading; the indexed folder is 0.
    folder: usize,
    entries: Vec<Entry>,
}

struct Entry {
    name: String,
    kind: EntryKind,
    modified: i64,
    /// For a folder whose contents are listed next, its number in this reading.
    number: Option<usize>,
}

/// Reads the whole folder at `path`, held in the index as `root` with nothing
/// in it yet, adding what each folder holds as soon as it is listed.
pub(crate) fn read(shared: &Shared, reader: &Reader, root: u32, path: &Path) -> Outcome {
    let (sender, listings) = mpsc::channel();
    let numbers = AtomicUsize::new(1);
    let changed = rayon::in_place_scope(|scope| {
        let first = sender.clone();
        let path = path.to_path_buf();
        let numbers = &numbers;
        scope.spawn(move |scope| list(scope, reader, path, Rules::Root, 0, numbers, first));
        // Only the listings hold senders now: the channel ends with the last of them.
        drop(sender);
        add_as_listed(shared, reader, root, listings)
    });
    if reader.cancelled() {
        Outcome::Cancelled
    } else {
        Outcome::Done { changed }
    }
}

/// Lists the folder at `path`, numbered `number`, sends what it holds, then
/// lists each folder in it whose contents are read.
fn list<'scope>(
    scope: &rayon::Scope<'scope>,
    reader: &'scope Reader,
    path: PathBuf,
    rules: Rules,
    number: usize,
    numbers: &'scope AtomicUsize,
    sender: Sender<Listing>,
) {
    let Contents::Listed(listed) = reader.contents(&path, rules, false) else {
        return;
    };
    let folder_name = path.file_name().and_then(|name| name.to_str());
    let mut next = Vec::new();
    let entries = listed
        .into_iter()
        .map(|scanned| {
            let rules = match scanned.contents {
                Contents::NotListed => folder_rules(&scanned.name, folder_name),
                _ => Rules::SkipContents,
            };
            let number = (rules != Rules::SkipContents).then(|| {
                let number = numbers.fetch_add(1, Ordering::Relaxed);
                next.push((path.join(&scanned.name), rules, number));
                number
            });
            Entry {
                name: scanned.name,
                kind: scanned.kind,
                modified: scanned.modified,
                number,
            }
        })
        .collect();
    // Sent before any folder in it is listed, so it is added first.
    if sender
        .send(Listing {
            folder: number,
            entries,
        })
        .is_err()
    {
        // The reading was given up.
        return;
    }
    for (path, rules, number) in next {
        let sender = sender.clone();
        scope.spawn(move |scope| list(scope, reader, path, rules, number, numbers, sender));
    }
}

/// Adds each listing as it arrives, until the last is in or the reading is
/// cancelled; returns whether anything was added.
fn add_as_listed(shared: &Shared, reader: &Reader, root: u32, listings: Receiver<Listing>) -> bool {
    // The entry each numbered folder became.
    let mut folders: Vec<u32> = vec![root];
    let mut changed = false;
    while let Ok(first) = listings.recv() {
        // Whatever else has arrived meanwhile goes in under the same holds.
        let mut batch = vec![first];
        let mut entries = batch[0].entries.len();
        while entries < CHANGES_PER_LOCK {
            match listings.try_recv() {
                Ok(listing) => {
                    entries += listing.entries.len();
                    batch.push(listing);
                }
                Err(_) => break,
            }
        }
        if reader.cancelled() {
            return changed;
        }
        let mut index = write_index(&shared.index);
        let mut in_this_hold = 0;
        for listing in batch {
            // Every folder's entry is added before its listing arrives.
            let Some(&folder) = folders.get(listing.folder).filter(|&&f| f != u32::MAX) else {
                continue;
            };
            #[cfg(test)]
            {
                let name = index.files.name(folder).to_string();
                drop(index);
                shared.hold.wait_if_held(&name);
                index = write_index(&shared.index);
            }
            for entry in listing.entries {
                if in_this_hold == CHANGES_PER_LOCK {
                    // Let searches in between.
                    drop(index);
                    index = write_index(&shared.index);
                    in_this_hold = 0;
                }
                let added = index
                    .files
                    .add(folder, &entry.name, entry.kind, entry.modified);
                if let Some(number) = entry.number {
                    if folders.len() <= number {
                        folders.resize(number + 1, u32::MAX);
                    }
                    folders[number] = added;
                }
                in_this_hold += 1;
                changed = true;
            }
        }
    }
    changed
}

/// A way for a test to stop the first reading part-way, so it can look at the
/// index while the reading is not done. It exists only in this crate's own test
/// build: nothing outside the crate can reach it, and the app's build has none.
#[cfg(test)]
mod hold {
    use std::sync::{Condvar, Mutex, MutexGuard};
    use std::time::{Duration, Instant};

    /// The longest a hold waits for its release, and a test for the hold to be
    /// reached, so a failing test never leaves the reading stuck.
    const LONGEST: Duration = Duration::from_secs(15);

    #[derive(Debug, Default)]
    pub(crate) struct Hold {
        state: Mutex<State>,
        changed: Condvar,
    }

    #[derive(Debug, Default)]
    struct State {
        /// The name of the folder whose contents are held back.
        folder: Option<String>,
        reached: bool,
    }

    impl Hold {
        /// The hold's state; a test that failed while holding it leaves it usable.
        fn state(&self) -> MutexGuard<'_, State> {
            self.state
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
        }

        /// Holds the reading just before it adds what the folder named `folder` holds.
        pub fn set(&self, folder: &str) {
            let mut state = self.state();
            state.folder = Some(folder.to_string());
            state.reached = false;
        }

        /// Lets the reading go on.
        pub fn release(&self) {
            self.state().folder = None;
            self.changed.notify_all();
        }

        /// Waits until the reading is held, failing the test after a while.
        pub fn wait_until_reached(&self) {
            let started = Instant::now();
            let mut state = self.state();
            while !state.reached && started.elapsed() < LONGEST {
                state = self.wait(state);
            }
            let reached = state.reached;
            drop(state);
            assert!(
                reached,
                "after {LONGEST:?} the reading had not reached the held folder"
            );
        }

        /// Called by the reading before it adds what the folder named `name`
        /// holds: waits there while that folder is held.
        pub fn wait_if_held(&self, name: &str) {
            let started = Instant::now();
            let mut state = self.state();
            if state.folder.as_deref() != Some(name) {
                return;
            }
            state.reached = true;
            self.changed.notify_all();
            while state.folder.as_deref() == Some(name) && started.elapsed() < LONGEST {
                state = self.wait(state);
            }
        }

        fn wait<'a>(&self, state: MutexGuard<'a, State>) -> MutexGuard<'a, State> {
            match self.changed.wait_timeout(state, LONGEST / 100) {
                Ok((state, _)) => state,
                Err(poisoned) => poisoned.into_inner().0,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    use super::Hold;
    use crate::{Core, IndexState, Kind};

    /// A folder of its own under the system's temporary folder, removed when dropped.
    struct TempFolder(PathBuf);

    impl TempFolder {
        fn new(label: &str) -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let path = std::env::temp_dir().join(format!(
                "ferrolight-unit-{label}-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }

        /// The path of `relative`, written with `/` between its parts.
        fn at(&self, relative: &str) -> PathBuf {
            relative
                .split('/')
                .fold(self.0.clone(), |path, part| path.join(part))
        }

        /// Creates an empty file at `relative`, and the folders it is in.
        fn file(&self, relative: &str) {
            let path = self.at(relative);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"").unwrap();
        }

        fn remove(&self, relative: &str) {
            fs::remove_file(self.at(relative)).unwrap();
        }
    }

    impl Drop for TempFolder {
        fn drop(&mut self) {
            for _ in 0..10 {
                if fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }

    /// Lets the reading go on when a test ends, even by failing, so the Core can stop.
    struct Release<'a>(&'a Hold);

    impl Drop for Release<'_> {
        fn drop(&mut self) {
            self.0.release();
        }
    }

    /// The Kinds and locators of every Result for a Query, sorted by locator.
    fn found(core: &Core, query: &str) -> Vec<(Kind, PathBuf)> {
        let mut found: Vec<(Kind, PathBuf)> = core
            .search(query, usize::MAX)
            .into_iter()
            .map(|result| (result.kind, PathBuf::from(result.locator)))
            .collect();
        found.sort_by(|a, b| a.1.cmp(&b.1));
        found
    }

    /// Waits up to fifteen seconds for `condition` to hold.
    fn eventually(what: &str, mut condition: impl FnMut() -> bool) {
        let started = Instant::now();
        while !condition() {
            assert!(
                started.elapsed() < Duration::from_secs(15),
                "after 15 s, still not {what}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// `top.txt` at the top, then `Early/early.txt`, then `Early/Late/late.txt`:
    /// a folder is listed only after the one it is in, so when the reading is held
    /// before adding what `Late` holds, everything else has been added.
    fn nested_tree(label: &str) -> TempFolder {
        let tree = TempFolder::new(label);
        tree.file("top.txt");
        tree.file("Early/early.txt");
        tree.file("Early/Late/late.txt");
        tree
    }

    #[test]
    fn a_first_reading_adds_each_folder_once_listed_so_its_files_are_found_while_it_goes_on() {
        let tree = nested_tree("streamed");
        let core = Core::new();
        core.shared.hold.set("Late");
        let _release = Release(&core.shared.hold);

        core.index_folder(tree.path(), None).unwrap();
        core.shared.hold.wait_until_reached();

        let status = core.index_status();
        assert_eq!(status.state, IndexState::Scanning);
        assert_eq!((status.files, status.folders), (2, 2));
        assert_eq!(
            found(&core, "early"),
            [
                (Kind::Folder, tree.at("Early")),
                (Kind::File, tree.at("Early/early.txt")),
            ]
        );
        assert_eq!(
            found(&core, "late"),
            [(Kind::Folder, tree.at("Early/Late"))]
        );

        core.shared.hold.release();
        eventually("watching", || {
            core.index_status().state == IndexState::Watching
        });

        let status = core.index_status();
        assert_eq!((status.files, status.folders), (3, 2));
        assert_eq!(
            found(&core, "late"),
            [
                (Kind::Folder, tree.at("Early/Late")),
                (Kind::File, tree.at("Early/Late/late.txt")),
            ]
        );
    }

    #[test]
    fn changes_made_during_a_first_reading_are_followed_once_it_ends() {
        let tree = nested_tree("streamedchanges");
        let core = Core::new();
        core.shared.hold.set("Late");
        let _release = Release(&core.shared.hold);
        core.index_folder(tree.path(), None).unwrap();
        core.shared.hold.wait_until_reached();

        // In a folder already added, at the top, and in the folder held back.
        tree.file("Early/new.txt");
        tree.remove("top.txt");
        tree.file("Early/Late/later.txt");
        core.shared.hold.release();

        eventually("the changes are followed", || {
            found(&core, "new") == [(Kind::File, tree.at("Early/new.txt"))]
                && found(&core, "top").is_empty()
                && found(&core, "later") == [(Kind::File, tree.at("Early/Late/later.txt"))]
        });
        let status = core.index_status();
        assert_eq!((status.files, status.folders), (4, 2));
    }
}
