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
}

/// What the settings' folders are read against, and what is indexed now.
#[derive(Debug)]
struct Following {
    /// What `~` stands for.
    home: PathBuf,
    /// Where the file index is saved.
    data_dir: Option<PathBuf>,
    indexed: Vec<PathBuf>,
    excluded: Vec<PathBuf>,
}

impl Folders {
    fn lock(&self) -> MutexGuard<'_, Option<Following>> {
        // Every change to it is a single assignment, so it is whole after a panic.
        self.following
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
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
        let indexed = values.indexed_paths(home);
        let excluded = values.excluded_paths(home);
        let result = core.index_folders(&indexed, &excluded, data_dir);
        // Kept even when nothing could be indexed, so a change to the settings
        // that names a folder that can be reached indexes it.
        *following = Some(Following {
            home: home.to_path_buf(),
            data_dir: data_dir.map(Path::to_path_buf),
            indexed,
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
        let indexed = values.indexed_paths(&following.home);
        let excluded = values.excluded_paths(&following.home);
        if indexed == following.indexed && excluded == following.excluded {
            return;
        }
        following.indexed = indexed;
        following.excluded = excluded;
        // With no folder that can be reached, nothing is indexed, as the
        // settings say; a later change can name one that can.
        let _ = core.index_folders(
            &following.indexed,
            &following.excluded,
            following.data_dir.as_deref(),
        );
    }
}
