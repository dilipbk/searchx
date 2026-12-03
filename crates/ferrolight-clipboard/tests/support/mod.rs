//! Helpers shared by the tests of the clipboard history store.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ferrolight_clipboard::{ClipboardStore, EntryId, EntrySummary, Recorded, Settings, SourceApp};

/// The key the app would keep in the keychain.
pub const KEY: [u8; 32] = [7; 32];

pub const MINUTE: u64 = 60;
pub const HOUR: u64 = 60 * MINUTE;
pub const DAY: u64 = 24 * HOUR;

/// A moment `seconds` after a fixed starting time, as the app passes it in.
pub fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(1_800_000_000 + seconds)
}

/// A folder of its own under the system's temporary folder, removed when dropped.
pub struct TempFolder {
    path: PathBuf,
}

impl TempFolder {
    pub fn new(label: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();
        let path = std::env::temp_dir().join(format!(
            "ferrolight-clipboard-{label}-{}-{}-{nanos}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Opens the store in `folder` with [`KEY`] and the default settings.
pub fn open(folder: &TempFolder) -> ClipboardStore {
    ClipboardStore::open(folder.path(), KEY, Settings::default()).unwrap()
}

/// The id of an entry that recording added.
pub fn added(recorded: Recorded) -> EntryId {
    match recorded {
        Recorded::Added(id) => id,
        other => panic!("expected the entry to be added, but it was {other:?}"),
    }
}

/// The previews of listed entries, in order.
pub fn previews(listed: &[EntrySummary]) -> Vec<&str> {
    listed
        .iter()
        .map(|summary| summary.preview.as_str())
        .collect()
}

/// An app things are copied from, with its identifier and display name.
pub fn app(identifier: &str, name: &str) -> SourceApp {
    SourceApp {
        identifier: Some(identifier.to_string()),
        name: Some(name.to_string()),
    }
}
