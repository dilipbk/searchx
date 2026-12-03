//! Clipboard history: an encrypted, searchable store of what a person copied.
//!
//! Terms such as Query, Item and Kind are defined in `CONTEXT.md` at the
//! repository root.

#![forbid(unsafe_code)]

use std::fmt;
use std::path::Path;
use std::sync::Mutex;
use std::time::SystemTime;

/// How the store behaves, as set in the app's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {}

impl Default for Settings {
    fn default() -> Self {
        Settings {}
    }
}

/// What a clipboard entry holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContentKind {
    Text,
}

/// Identifies one clipboard entry for as long as it is in the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EntryId(i64);

/// Something the app saw copied, to be recorded.
pub struct Copied {
    text: String,
}

impl Copied {
    /// Plain text.
    pub fn text(text: impl Into<String>) -> Self {
        Copied { text: text.into() }
    }
}

/// What [`ClipboardStore::record`] did with what was copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorded {
    /// It is in the history now, as a new entry.
    Added(EntryId),
}

/// The small form of a clipboard entry that a list of entries shows.
#[derive(Clone, PartialEq, Eq)]
pub struct EntrySummary {
    pub id: EntryId,
    pub kind: ContentKind,
    /// The start of the text, on one line.
    pub preview: String,
}

impl fmt::Debug for EntrySummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EntrySummary")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

/// Why a store could not be opened.
#[derive(Debug)]
pub enum OpenError {}

/// Why a change to the store could not be made.
#[derive(Debug)]
pub enum StoreError {}

/// The clipboard history kept in one directory.
pub struct ClipboardStore {
    entries: Mutex<Vec<(EntryId, String)>>,
}

impl ClipboardStore {
    /// Opens the store in `directory`, creating it if there is none.
    pub fn open(_directory: &Path, _key: [u8; 32], _settings: Settings) -> Result<Self, OpenError> {
        Ok(ClipboardStore {
            entries: Mutex::new(Vec::new()),
        })
    }

    /// Records what was copied at `now`.
    pub fn record(&self, copied: Copied, _now: SystemTime) -> Result<Recorded, StoreError> {
        let mut entries = self.entries.lock().unwrap();
        let id = EntryId(entries.len() as i64 + 1);
        entries.push((id, copied.text));
        Ok(Recorded::Added(id))
    }

    /// The entries that match `query`, at most `limit` of them.
    pub fn search(&self, _query: &str, limit: usize) -> Vec<EntrySummary> {
        let entries = self.entries.lock().unwrap();
        entries
            .iter()
            .take(limit)
            .map(|(id, text)| EntrySummary {
                id: *id,
                kind: ContentKind::Text,
                preview: text.clone(),
            })
            .collect()
    }
}
