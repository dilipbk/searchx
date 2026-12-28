//! Helpers shared by the tests that index real folders on disk.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

use ferrolight_core::{Core, Kind};

/// A folder of its own under the system's temporary folder, removed when dropped.
pub struct TempFolder {
    path: PathBuf,
}

impl TempFolder {
    pub fn new(label: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();
        let path = std::env::temp_dir().join(format!(
            "ferrolight-{label}-{}-{}-{nanos}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The path of `relative`, written with `/` between its parts.
    pub fn at(&self, relative: &str) -> PathBuf {
        relative
            .split('/')
            .fold(self.path.clone(), |path, part| path.join(part))
    }

    /// Creates an empty file at `relative`, and the folders it is in.
    pub fn file(&self, relative: &str) -> PathBuf {
        let path = self.at(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"").unwrap();
        path
    }

    /// Creates the folder at `relative`, and the folders it is in.
    pub fn folder(&self, relative: &str) -> PathBuf {
        let path = self.at(relative);
        fs::create_dir_all(&path).unwrap();
        path
    }

    pub fn remove(&self, relative: &str) {
        let path = self.at(relative);
        if path.is_dir() {
            fs::remove_dir_all(path).unwrap();
        } else {
            fs::remove_file(path).unwrap();
        }
    }

    pub fn rename(&self, from: &str, to: &str) {
        fs::rename(self.at(from), self.at(to)).unwrap();
    }

    /// Sets the modification time of `relative` to `days` days before a fixed day.
    pub fn touch(&self, relative: &str, days: u64) {
        let file = fs::File::options()
            .write(true)
            .open(self.at(relative))
            .unwrap();
        file.set_modified(days_ago(days)).unwrap();
    }

    /// Sets a folder's modified time, as [`touch`](Self::touch) does a file's.
    /// Windows brings the time it lists for a folder up to date only some time
    /// after something is made in it, unless it is set.
    pub fn touch_folder(&self, relative: &str, days: u64) {
        let mut options = fs::File::options();
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // FILE_WRITE_ATTRIBUTES, and FILE_FLAG_BACKUP_SEMANTICS, which opens a folder.
            options.access_mode(0x0100).custom_flags(0x0200_0000);
        }
        #[cfg(not(windows))]
        options.read(true);
        let folder = options.open(self.at(relative)).unwrap();
        folder.set_modified(days_ago(days)).unwrap();
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        // Windows may hold a just-closed folder for a moment; try a few times.
        for _ in 0..10 {
            if fs::remove_dir_all(&self.path).is_ok() || !self.path.exists() {
                return;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
}

/// A fixed moment `days` days before a reference day.
pub fn days_ago(days: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_750_000_000 - days * 86_400)
}

/// The Kinds and locators of every Result for a Query, sorted by locator, so a
/// test can check what is found without depending on the ranked order.
pub fn found(core: &Core, query: &str) -> Vec<(Kind, PathBuf)> {
    let mut found: Vec<(Kind, PathBuf)> = core
        .search(query, usize::MAX)
        .into_iter()
        .map(|result| (result.kind, PathBuf::from(result.locator)))
        .collect();
    found.sort_by(|a, b| a.1.cmp(&b.1));
    found
}

pub fn file(path: PathBuf) -> (Kind, PathBuf) {
    (Kind::File, path)
}

pub fn folder(path: PathBuf) -> (Kind, PathBuf) {
    (Kind::Folder, path)
}

/// Waits up to fifteen seconds for `query` to find exactly `expected`, as the
/// index follows changes on disk by itself, and fails with what it found instead.
pub fn eventually_found(core: &Core, query: &str, expected: &[(Kind, PathBuf)]) {
    let started = Instant::now();
    loop {
        let now = found(core, query);
        if now == expected {
            return;
        }
        if started.elapsed() > Duration::from_secs(15) {
            panic!("after 15 s, {query:?} finds {now:?}, not {expected:?}");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Waits up to fifteen seconds for `condition` to hold.
pub fn eventually(what: &str, mut condition: impl FnMut() -> bool) {
    let started = Instant::now();
    while !condition() {
        if started.elapsed() > Duration::from_secs(15) {
            panic!("after 15 s, still not {what}");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}
