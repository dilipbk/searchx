//! Clipboard history joined to the boundary: the encrypted store the app opens
//! with the key it keeps in the keychain, what the app records into it, and the
//! entries the clipboard Scope lists.
//!
//! The store is open while the person keeps a clipboard history and closed
//! while it is off. Everything here is safe to use from many threads at once:
//! opening, closing and erasing wait for calls on the store to end, and the
//! store synchronises the rest itself.

use std::path::Path;
use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ferrolight_clipboard::{
    ClipboardStore, ContentKind, Copied, EntrySummary, OpenError, Recorded, Settings,
};

/// What opening the clipboard history did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Opening {
    Opened,
    /// The history in the directory was made with another key.
    WrongKey,
    /// The files in the directory are not a history this version can read.
    Damaged,
    /// The directory or its files could not be read or written.
    Failed,
}

/// Why something copied was not recorded, besides the store's own refusals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NotRecorded {
    /// No history is open: the person keeps none.
    Off,
    /// The history could not be written.
    Failed,
}

/// One entry, or a notice, as the clipboard Scope lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ClipboardRow {
    /// The entry's preview, or a notice's text.
    pub name: String,
    /// A notice's hint; empty for an entry.
    pub note: String,
    /// The entry's id as a number; 0 for a notice.
    pub entry_id: i64,
    /// When the entry was last copied, in milliseconds since 1970.
    pub copied_at_ms: i64,
    /// The name of the app it was copied from; empty if unknown.
    pub source_app: String,
    pub content_kind: Option<ContentKind>,
    pub pinned: bool,
}

/// The clipboard history, while it is open.
#[derive(Default)]
pub(crate) struct Clipboard {
    store: RwLock<Option<ClipboardStore>>,
}

impl Clipboard {
    fn read(&self) -> RwLockReadGuard<'_, Option<ClipboardStore>> {
        self.store
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn write(&self) -> RwLockWriteGuard<'_, Option<ClipboardStore>> {
        self.store
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Opens the history in `directory` with `key`, closing any open before.
    pub fn open(&self, directory: &Path, key: [u8; 32]) -> Opening {
        let mut store = self.write();
        *store = None;
        match ClipboardStore::open(directory, key, Settings::default()) {
            Ok(opened) => {
                *store = Some(opened);
                Opening::Opened
            }
            Err(OpenError::WrongKey) => Opening::WrongKey,
            Err(OpenError::Damaged(_)) => Opening::Damaged,
            Err(OpenError::Failed(_)) => Opening::Failed,
        }
    }

    /// Records `copied`, copied at `copied_at`.
    pub fn record(&self, copied: Copied, copied_at: SystemTime) -> Result<Recorded, NotRecorded> {
        let store = self.read();
        let store = store.as_ref().ok_or(NotRecorded::Off)?;
        store
            .record(copied, copied_at)
            .map_err(|_| NotRecorded::Failed)
    }

    /// What the clipboard Scope lists for `words`: the entries that match them,
    /// pinned first, then the others, each newest first.
    pub fn rows(&self, words: &str, limit: usize) -> Vec<ClipboardRow> {
        let store = self.read();
        let Some(store) = store.as_ref() else {
            return Vec::new();
        };
        store.search(words, limit).into_iter().map(row).collect()
    }
}

fn row(summary: EntrySummary) -> ClipboardRow {
    ClipboardRow {
        name: summary.preview,
        note: String::new(),
        entry_id: summary.id.number(),
        copied_at_ms: millis(summary.copied_at),
        source_app: summary.source_app_name.unwrap_or_default(),
        content_kind: Some(summary.kind),
        pinned: summary.pinned,
    }
}

/// A time as milliseconds since 1970, negative before.
pub(crate) fn millis(time: SystemTime) -> i64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_millis()).unwrap_or(i64::MAX),
        Err(before) => i64::try_from(before.duration().as_millis()).map_or(i64::MIN, |ms| -ms),
    }
}

/// The time `millis` milliseconds after 1970 (before, if negative), or `None`
/// if this system's clock cannot hold it.
pub(crate) fn time_from_millis(millis: i64) -> Option<SystemTime> {
    let duration = Duration::from_millis(millis.unsigned_abs());
    if millis >= 0 {
        UNIX_EPOCH.checked_add(duration)
    } else {
        UNIX_EPOCH.checked_sub(duration)
    }
}
