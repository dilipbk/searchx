//! Clipboard history joined to the boundary: the encrypted store the app opens
//! with the key it keeps in the keychain, what the app records into it, and the
//! entries the clipboard Scope lists.
//!
//! The store is open while the person keeps a clipboard history and closed
//! while it is off. Everything here is safe to use from many threads at once:
//! opening, closing and erasing wait for calls on the store to end, and the
//! store synchronises the rest itself.

use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ferrolight_clipboard::{
    ClipboardStore, ContentKind, Copied, Entry, EntryId, EntrySummary, EntryType, OpenError,
    Recorded, Settings,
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
#[derive(Clone, PartialEq, Eq)]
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
    pub entry_type: Option<EntryType>,
    pub has_picture: bool,
    pub pinned: bool,
}

/// The clipboard history, while it is open, and how long it keeps entries.
pub(crate) struct Clipboard {
    store: RwLock<Option<ClipboardStore>>,
    /// How many days an unpinned entry is kept after it was last copied, for
    /// the history open now and any opened later.
    retention_days: AtomicU32,
}

impl Default for Clipboard {
    /// No history open; entries kept for the store's default of 30 days.
    fn default() -> Self {
        Clipboard {
            store: RwLock::new(None),
            retention_days: AtomicU32::new(Settings::default().retention_days),
        }
    }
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

    /// Opens the history in `directory` with `key`, closing any open before,
    /// and forgets the entries it kept past the retention period.
    pub fn open(&self, directory: &Path, key: [u8; 32]) -> Opening {
        let mut store = self.write();
        *store = None;
        let settings = Settings {
            retention_days: self.retention_days.load(Ordering::Relaxed),
        };
        match ClipboardStore::open(directory, key, settings) {
            Ok(opened) => {
                forget_expired(&opened);
                *store = Some(opened);
                Opening::Opened
            }
            Err(OpenError::WrongKey) => Opening::WrongKey,
            Err(OpenError::Damaged(_)) => Opening::Damaged,
            Err(OpenError::Failed(_)) => Opening::Failed,
        }
    }

    /// Closes the history, if one is open: nothing is recorded or listed until
    /// it is opened again, and what it holds stays on disk.
    pub fn close(&self) {
        *self.write() = None;
    }

    /// Closes the history, if one is open, and erases the one in `directory`,
    /// leaving other files there alone. True once erased, also when there was
    /// none.
    pub fn erase(&self, directory: &Path) -> bool {
        let mut store = self.write();
        *store = None;
        ClipboardStore::erase(directory).is_ok()
    }

    /// Entry `id` whole, if a history is open and holds it and it can be read.
    pub fn entry(&self, id: i64) -> Option<Entry> {
        let store = self.read();
        store.as_ref()?.get(EntryId::from_number(id)).ok()?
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
    /// pinned first, then the others, each newest first. While no history is
    /// open, or it holds nothing, one notice saying so instead.
    ///
    /// Entries past the retention period are forgotten first, so one kept while
    /// nothing was copied for days is not listed. With none to forget, that is
    /// a look over the list in memory and writes nothing.
    pub fn rows(&self, words: &str, limit: usize) -> Vec<ClipboardRow> {
        let store = self.read();
        let Some(store) = store.as_ref() else {
            return vec![notice(HISTORY_IS_OFF, HOW_TO_TURN_IT_ON)];
        };
        forget_expired(store);
        if store.search("", 1).is_empty() {
            let hint = if store.is_paused() {
                HOW_TO_RESUME
            } else {
                HOW_IT_FILLS_UP
            };
            return vec![notice(NOTHING_COPIED, hint)];
        }
        store.search(words, limit).into_iter().map(row).collect()
    }

    /// Pins or unpins entry `id`. False if no history is open, it holds no such
    /// entry, or it could not be written.
    pub fn pin(&self, id: i64, pinned: bool) -> bool {
        self.read()
            .as_ref()
            .is_some_and(|store| store.pin(EntryId::from_number(id), pinned).unwrap_or(false))
    }

    /// Deletes entry `id`. False if no history is open, it holds no such entry,
    /// or it could not be written.
    pub fn delete(&self, id: i64) -> bool {
        self.read()
            .as_ref()
            .is_some_and(|store| store.delete(EntryId::from_number(id)).unwrap_or(false))
    }

    /// Puts back the entry deleted last, and returns its id. 0 if there is none
    /// to put back, no history is open, or it could not be written.
    pub fn undo_delete(&self) -> i64 {
        self.read()
            .as_ref()
            .and_then(|store| store.undo_delete().ok().flatten())
            .map_or(0, EntryId::number)
    }

    /// Forgets the entries deleted, so they can no longer be put back. False if
    /// no history is open.
    pub fn forget_deleted(&self) -> bool {
        self.read()
            .as_ref()
            .map(|store| store.forget_deleted())
            .is_some()
    }

    /// Deletes every unpinned entry, or with `pinned_too` every entry. False if
    /// no history is open or it could not be written.
    pub fn clear(&self, pinned_too: bool) -> bool {
        self.read().as_ref().is_some_and(|store| {
            if pinned_too {
                store.clear_everything().is_ok()
            } else {
                store.clear().is_ok()
            }
        })
    }

    /// Pauses or resumes recording. False if no history is open or it could not
    /// be written.
    pub fn set_paused(&self, paused: bool) -> bool {
        self.read()
            .as_ref()
            .is_some_and(|store| store.set_paused(paused).is_ok())
    }

    /// Whether recording is paused; false while no history is open.
    pub fn is_paused(&self) -> bool {
        self.read().as_ref().is_some_and(ClipboardStore::is_paused)
    }

    /// How many days unpinned entries are kept now.
    #[cfg(test)]
    pub fn retention_days(&self) -> u32 {
        self.retention_days.load(Ordering::Relaxed)
    }

    /// Keeps unpinned entries for `days` after they were last copied, in the
    /// history open now, which forgets older ones at once, and in any opened
    /// later. False, changing nothing, for zero days.
    pub fn set_retention(&self, days: u32) -> bool {
        if days == 0 {
            return false;
        }
        self.retention_days.store(days, Ordering::Relaxed);
        if let Some(store) = self.read().as_ref() {
            store.set_retention(days);
            forget_expired(store);
        }
        true
    }
}

/// Forgets the unpinned entries of `store` last copied before its retention
/// period, by the system clock. A failure to write is left for the next try.
fn forget_expired(store: &ClipboardStore) {
    let _ = store.prune(SystemTime::now());
}

/// The hint while the history holds nothing and recording is paused. Names
/// where Ferrolight's menu is: the menu bar on a Mac, the notification area's
/// icon on Windows. Linux shares the Windows wording until its own design
/// session decides where its menu is; not every Linux desktop has a
/// notification area.
const HOW_TO_RESUME: &str = if cfg!(target_os = "macos") {
    "Clipboard history is paused; resume it from the Ferrolight menu"
} else {
    "Clipboard history is paused; resume it from Ferrolight's icon in the notification area"
};

/// What the clipboard Scope shows while no history is open.
const HISTORY_IS_OFF: &str = "Clipboard history is off";
/// Names where Ferrolight's menu is, as `HOW_TO_RESUME` does.
const HOW_TO_TURN_IT_ON: &str = if cfg!(target_os = "macos") {
    "Turn it on from the Ferrolight menu in the menu bar"
} else {
    "Turn it on from Ferrolight's icon in the notification area"
};

/// What the clipboard Scope shows while the history holds nothing.
const NOTHING_COPIED: &str = "Nothing copied yet";
const HOW_IT_FILLS_UP: &str = "What you copy in any app is listed here";

/// A notice listed instead of entries: a row with no entry, its hint as its note.
fn notice(name: &str, hint: &str) -> ClipboardRow {
    ClipboardRow {
        name: name.to_string(),
        note: hint.to_string(),
        entry_id: 0,
        copied_at_ms: 0,
        source_app: String::new(),
        content_kind: None,
        entry_type: None,
        has_picture: false,
        pinned: false,
    }
}

/// What an entry is listed as: its preview, or for an image, which has none,
/// "Image" and its size in pixels if known, and for text of nothing but
/// spaces, "Blank text".
fn name(summary: &EntrySummary) -> String {
    match (summary.kind, summary.dimensions) {
        (ContentKind::Image, Some(size)) => format!("Image {} × {}", size.width, size.height),
        (ContentKind::Image, None) => "Image".to_string(),
        _ if summary.preview.is_empty() => "Blank text".to_string(),
        _ => summary.preview.clone(),
    }
}

fn row(summary: EntrySummary) -> ClipboardRow {
    ClipboardRow {
        name: name(&summary),
        note: String::new(),
        entry_id: summary.id.number(),
        copied_at_ms: millis(summary.copied_at),
        source_app: summary.source_app_name.unwrap_or_default(),
        content_kind: Some(summary.kind),
        entry_type: Some(summary.entry_type),
        has_picture: summary.has_picture,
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
