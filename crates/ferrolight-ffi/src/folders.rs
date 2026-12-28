//! Indexing the folders the settings name, and indexing them again whenever
//! those settings change, so the interface never has to.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};

use ferrolight_core::Core;
use ferrolight_settings::Settings as Values;

/// The folders indexed as the settings name them, once the interface has asked
/// for that; none while it has not, or after it indexed one folder by hand.
#[derive(Debug, Default)]
pub(crate) struct Folders {
    following: Mutex<Option<Following>>,
    /// The person's own folders, such as Documents, wherever the system says
    /// they are: `~` stands for each that is outside every indexed folder too.
    own: Mutex<Vec<PathBuf>>,
    /// The computer's built-in drives, as the system lists them.
    drives: Mutex<Vec<PathBuf>>,
}

/// What the settings' folders are read against, and what is indexed now.
#[derive(Debug)]
struct Following {
    /// What `~` stands for.
    home: PathBuf,
    /// Where the file index is saved.
    data_dir: Option<PathBuf>,
    indexed: Vec<PathBuf>,
    drives: Vec<PathBuf>,
    excluded: Vec<PathBuf>,
}

impl Folders {
    fn lock(&self) -> MutexGuard<'_, Option<Following>> {
        // Every change to it is a single assignment, so it is whole after a panic.
        self.following
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Sets the person's own folders, for the next time the folders are indexed.
    pub(crate) fn set_own(&self, own: Vec<PathBuf>) {
        // A single assignment, so it is whole after a panic.
        *self
            .own
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = own;
    }

    /// Sets the computer's built-in drives, for the next time the folders are
    /// indexed.
    pub(crate) fn set_drives(&self, drives: Vec<PathBuf>) {
        // A single assignment, so it is whole after a panic.
        *self
            .drives
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = drives;
    }

    /// The built-in drives, if `values` index them: while they name `home`, so
    /// that someone who chose other folders alone has only those searched.
    fn drives(&self, values: &Values, home: &Path) -> Vec<PathBuf> {
        let names_home = || values.indexed_paths(home).iter().any(|f| f == home);
        if !values.built_in_drives || !names_home() {
            return Vec::new();
        }
        self.drives
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// The folders `values` name, with `~` as `home`, and, when they name
    /// `home` itself, the person's own folders, so those moved out of it, as
    /// Documents moved to another drive, are indexed too.
    fn indexed(&self, values: &Values, home: &Path) -> Vec<PathBuf> {
        let mut indexed = values.indexed_paths(home);
        if indexed.iter().any(|folder| folder == home) {
            let own = self
                .own
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            // One inside another indexed folder is indexed with it, once.
            indexed.extend(own.iter().cloned());
        }
        indexed
    }

    /// Indexes the folders `values` name, with `~` as `home`, saving the index
    /// in `data_dir`, and follows the settings from now on.
    pub(crate) fn index(
        &self,
        core: &Core,
        values: &Values,
        home: &Path,
        data_dir: Option<&Path>,
    ) -> io::Result<()> {
        let mut following = self.lock();
        let indexed = self.indexed(values, home);
        let drives = self.drives(values, home);
        let excluded = values.excluded_paths(home);
        let result =
            core.index_folders_and_drives(Some(home), &indexed, &drives, &excluded, data_dir);
        // Kept even when nothing could be indexed, so a change to the settings
        // that names a folder that can be reached indexes it.
        *following = Some(Following {
            home: home.to_path_buf(),
            data_dir: data_dir.map(Path::to_path_buf),
            indexed,
            drives,
            excluded,
        });
        result
    }

    /// Stops following the settings, as the interface now indexes a folder of
    /// its own choosing.
    pub(crate) fn stop_following(&self) {
        *self.lock() = None;
    }

    /// Indexes the folders `values` name, if they are not the ones indexed now
    /// and the settings are being followed.
    pub(crate) fn follow(&self, core: &Core, values: &Values) {
        let mut following = self.lock();
        let Some(following) = following.as_mut() else {
            return;
        };
        let indexed = self.indexed(values, &following.home);
        let drives = self.drives(values, &following.home);
        let excluded = values.excluded_paths(&following.home);
        if indexed == following.indexed
            && drives == following.drives
            && excluded == following.excluded
        {
            return;
        }
        following.indexed = indexed;
        following.drives = drives;
        following.excluded = excluded;
        // With no folder that can be reached, nothing is indexed, as the
        // settings say; a later change can name one that can.
        let _ = core.index_folders_and_drives(
            Some(&following.home),
            &following.indexed,
            &following.drives,
            &following.excluded,
            following.data_dir.as_deref(),
        );
    }
}
