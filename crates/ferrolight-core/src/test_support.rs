//! Helpers for this crate's tests that index real folders on disk.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::{Core, Kind};

/// A folder of its own under the system's temporary folder, removed when dropped.
pub(crate) struct TempFolder(PathBuf);

impl TempFolder {
    pub(crate) fn new(label: &str) -> Self {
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

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    /// The path of `relative`, written with `/` between its parts.
    pub(crate) fn at(&self, relative: &str) -> PathBuf {
        relative
            .split('/')
            .fold(self.0.clone(), |path, part| path.join(part))
    }

    /// Creates an empty file at `relative`, and the folders it is in.
    pub(crate) fn file(&self, relative: &str) {
        let path = self.at(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, b"").unwrap();
    }

    pub(crate) fn remove(&self, relative: &str) {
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

/// The Kinds and locators of every Result for a Query, sorted by locator.
pub(crate) fn found(core: &Core, query: &str) -> Vec<(Kind, PathBuf)> {
    let mut found: Vec<(Kind, PathBuf)> = core
        .search(query, usize::MAX)
        .into_iter()
        .map(|result| (result.kind, PathBuf::from(result.locator)))
        .collect();
    found.sort_by(|a, b| a.1.cmp(&b.1));
    found
}

/// Waits up to fifteen seconds for `condition` to hold.
pub(crate) fn eventually(what: &str, mut condition: impl FnMut() -> bool) {
    let started = Instant::now();
    while !condition() {
        assert!(
            started.elapsed() < Duration::from_secs(15),
            "after 15 s, still not {what}"
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}
