//! Helpers shared by the tests of the boundary.

#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// A folder of its own under the system's temporary folder, removed when dropped.
pub struct TempFolder {
    pub path: PathBuf,
}

impl TempFolder {
    pub fn new(label: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();
        let path = std::env::temp_dir().join(format!(
            "ferrolight-ffi-{label}-{}-{}-{nanos}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    /// The folder's own path as text.
    pub fn text(&self) -> &str {
        self.path.to_str().unwrap()
    }

    /// The path of `relative`, written with `/` between its parts, as text.
    pub fn at(&self, relative: &str) -> String {
        let path = relative
            .split('/')
            .fold(self.path.clone(), |path, part| path.join(part));
        path.to_str().unwrap().to_string()
    }

    /// Creates an empty file at `relative`, and the folders it is in; returns its path.
    pub fn file(&self, relative: &str) -> String {
        let path = self.at(relative);
        fs::create_dir_all(PathBuf::from(&path).parent().unwrap()).unwrap();
        fs::write(&path, b"").unwrap();
        path
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        // Windows may hold a just-closed folder for a moment; try a few times.
        for _ in 0..10 {
            if fs::remove_dir_all(&self.path).is_ok() || !self.path.exists() {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
    }
}

/// Waits up to fifteen seconds for `condition` to hold, as the index fills by itself.
pub fn eventually(what: &str, mut condition: impl FnMut() -> bool) {
    let started = Instant::now();
    while !condition() {
        assert!(
            started.elapsed() < Duration::from_secs(15),
            "after 15 s, still not {what}"
        );
        thread::sleep(Duration::from_millis(50));
    }
}
