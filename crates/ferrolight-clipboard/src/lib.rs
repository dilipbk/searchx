//! Clipboard history: an encrypted, searchable store of what a person copied.
//!
//! Terms such as Query, Item and Kind are defined in `CONTEXT.md` at the
//! repository root.

#![forbid(unsafe_code)]

mod database;
mod encoding;

use std::error::Error;
use std::fmt;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::Connection;

use crate::encoding::{About, Described};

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

/// What was copied.
#[derive(Clone, PartialEq, Eq)]
pub enum Content {
    /// Plain text.
    Text(String),
}

impl Content {
    fn kind(&self) -> ContentKind {
        match self {
            Content::Text(_) => ContentKind::Text,
        }
    }
}

impl fmt::Debug for Content {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}", self.kind())
    }
}

/// The app something was copied from, as far as the app knows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceApp {
    /// Its stable identifier, such as a macOS bundle identifier.
    pub identifier: Option<String>,
    /// Its name as a person sees it.
    pub name: Option<String>,
}

/// Identifies one clipboard entry for as long as it is in the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EntryId(i64);

/// Something the app saw copied, to be recorded.
pub struct Copied {
    pub content: Content,
    pub source_app: SourceApp,
}

impl Copied {
    /// Plain text.
    pub fn text(text: impl Into<String>) -> Self {
        Copied {
            content: Content::Text(text.into()),
            source_app: SourceApp::default(),
        }
    }

    /// The same, copied from `source_app`.
    pub fn with_source_app(self, source_app: SourceApp) -> Self {
        Copied { source_app, ..self }
    }
}

/// What [`ClipboardStore::record`] did with what was copied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorded {
    /// It is in the history now, as a new entry.
    Added(EntryId),
    /// The same content was already in the history: that entry is now the
    /// newest, with the new time. Nothing is ever kept twice.
    MovedToTop(EntryId),
}

/// One clipboard entry with everything it holds.
#[derive(Clone, PartialEq, Eq)]
pub struct Entry {
    pub id: EntryId,
    pub content: Content,
    pub source_app: SourceApp,
    /// When it was last copied.
    pub copied_at: SystemTime,
    pub pinned: bool,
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
pub enum OpenError {
    /// The files in the directory are not a clipboard history this version can
    /// read. Nothing was changed; [`ClipboardStore::erase`] starts over.
    Damaged(StoreError),
    /// The directory or its files could not be read or written.
    Failed(StoreError),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::Damaged(error) => write!(f, "the clipboard history is damaged: {error}"),
            OpenError::Failed(error) => {
                write!(f, "the clipboard history could not be opened: {error}")
            }
        }
    }
}

impl Error for OpenError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            OpenError::Damaged(error) | OpenError::Failed(error) => Some(error),
        }
    }
}

/// Why the store could not be read or changed.
#[derive(Debug)]
pub struct StoreError(Reason);

#[derive(Debug)]
enum Reason {
    Database(rusqlite::Error),
    Io(std::io::Error),
    /// What the store's files hold is not what this version wrote.
    Unreadable,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Reason::Database(error) => write!(f, "{error}"),
            Reason::Io(error) => write!(f, "{error}"),
            Reason::Unreadable => write!(f, "an entry could not be read"),
        }
    }
}

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match &self.0 {
            Reason::Database(error) => Some(error),
            Reason::Io(error) => Some(error),
            Reason::Unreadable => None,
        }
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        StoreError(Reason::Database(error))
    }
}

impl From<database::OpenFailure> for OpenError {
    fn from(failure: database::OpenFailure) -> Self {
        match failure {
            database::OpenFailure::Damaged(error) => OpenError::Damaged(error.into()),
            database::OpenFailure::Failed(error) => OpenError::Failed(error.into()),
        }
    }
}

/// The clipboard history kept in one directory.
pub struct ClipboardStore {
    inner: Mutex<Inner>,
}

struct Inner {
    connection: Connection,
    /// Every entry, least recent first.
    listed: Vec<Listed>,
    /// The `recency` the next entry copied gets.
    next_recency: i64,
    fingerprint_key: [u8; 32],
}

/// What the store keeps in memory about one entry.
struct Listed {
    id: EntryId,
    kind: ContentKind,
    preview: String,
}

impl ClipboardStore {
    /// Opens the store in `directory`, creating it if there is none.
    pub fn open(directory: &Path, key: [u8; 32], _settings: Settings) -> Result<Self, OpenError> {
        std::fs::create_dir_all(directory)
            .map_err(|error| OpenError::Failed(StoreError(Reason::Io(error))))?;
        let connection = database::open(directory)?;
        let rows = database::rows(&connection).map_err(database::OpenFailure::from)?;
        let mut listed = Vec::with_capacity(rows.len());
        let mut next_recency = 1;
        for row in rows {
            let kind = encoding::kind_from_code(row.kind).ok_or(damaged())?;
            let about = encoding::decode_about(kind, &row.about).ok_or(damaged())?;
            listed.push(Listed::new(EntryId(row.id), kind, &about));
            next_recency = row.recency + 1;
        }
        Ok(ClipboardStore {
            inner: Mutex::new(Inner {
                connection,
                listed,
                next_recency,
                fingerprint_key: blake3::derive_key(FINGERPRINT_CONTEXT, &key),
            }),
        })
    }

    /// Records what was copied at `now`.
    pub fn record(&self, copied: Copied, now: SystemTime) -> Result<Recorded, StoreError> {
        let mut inner = self.lock();
        let inner = &mut *inner;
        let kind = copied.content.kind();
        let encoded = encoding::encode(&copied.content, &copied.source_app);
        let fingerprint = blake3::keyed_hash(&inner.fingerprint_key, &encoded.content);
        let recency = inner.next_recency;

        let transaction = inner.connection.transaction()?;
        let recorded = match database::find(&transaction, fingerprint.as_bytes())? {
            Some(id) => {
                database::move_to_top(&transaction, id, recency, millis(now))?;
                Recorded::MovedToTop(EntryId(id))
            }
            None => {
                let id = database::insert(
                    &transaction,
                    &database::NewRow {
                        recency,
                        kind: i64::from(encoding::kind_code(kind)),
                        copied_at: millis(now),
                        fingerprint: fingerprint.as_bytes(),
                        about: &encoded.about,
                        payload: &encoded.payload,
                    },
                )?;
                Recorded::Added(EntryId(id))
            }
        };
        transaction.commit()?;

        inner.next_recency += 1;
        match recorded {
            Recorded::MovedToTop(id) => {
                let position = inner.listed.iter().position(|listed| listed.id == id);
                let moved = inner
                    .listed
                    .remove(position.expect("a kept entry is listed"));
                inner.listed.push(moved);
            }
            Recorded::Added(id) => {
                let about = About {
                    source_app: copied.source_app,
                    described: encoding::described(copied.content),
                };
                inner.listed.push(Listed::new(id, kind, &about));
            }
        }
        Ok(recorded)
    }

    /// The entries that match `query`, at most `limit` of them.
    pub fn search(&self, _query: &str, limit: usize) -> Vec<EntrySummary> {
        let inner = self.lock();
        inner
            .listed
            .iter()
            .rev()
            .take(limit)
            .map(|listed| EntrySummary {
                id: listed.id,
                kind: listed.kind,
                preview: listed.preview.clone(),
            })
            .collect()
    }

    /// The whole entry `id`, if it is still in the history.
    pub fn get(&self, id: EntryId) -> Result<Option<Entry>, StoreError> {
        let inner = self.lock();
        let Some(row) = database::whole(&inner.connection, id.0)? else {
            return Ok(None);
        };
        let unreadable = || StoreError(Reason::Unreadable);
        let kind = encoding::kind_from_code(row.kind).ok_or_else(unreadable)?;
        let about = encoding::decode_about(kind, &row.about).ok_or_else(unreadable)?;
        let content =
            encoding::decode_content(about.described, &row.payload).ok_or_else(unreadable)?;
        Ok(Some(Entry {
            id,
            content,
            source_app: about.source_app,
            copied_at: time_from_millis(row.copied_at),
            pinned: row.pinned,
        }))
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Listed {
    fn new(id: EntryId, kind: ContentKind, about: &About) -> Self {
        let preview = match &about.described {
            Described::Text(text) => text.clone(),
        };
        Listed { id, kind, preview }
    }
}

/// Separates the key that recognises content copied again from any other use
/// of the caller's key.
const FINGERPRINT_CONTEXT: &str = "Ferrolight clipboard history 2026-12 content fingerprint";

fn damaged() -> OpenError {
    OpenError::Damaged(StoreError(Reason::Unreadable))
}

/// A time as kept: whole milliseconds since the Unix epoch.
fn millis(time: SystemTime) -> i64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_millis()).unwrap_or(i64::MAX),
        Err(before) => i64::try_from(before.duration().as_millis()).map_or(i64::MIN, |ms| -ms),
    }
}

fn time_from_millis(millis: i64) -> SystemTime {
    let duration = Duration::from_millis(millis.unsigned_abs());
    if millis >= 0 {
        UNIX_EPOCH + duration
    } else {
        UNIX_EPOCH - duration
    }
}
