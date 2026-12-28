//! Clipboard history: an encrypted, searchable store of what a person copied.
//!
//! Terms such as Query, Item and Kind are defined in `CONTEXT.md` at the
//! repository root.

#![forbid(unsafe_code)]

mod colour;
mod content;
mod database;
mod encoding;
mod entry_type;
mod fold;
pub mod limits;
mod seal;

pub use crate::colour::Notation;
pub use crate::content::{Content, ContentKind, Copied, Dimensions, ImageFormat, SourceApp};
pub use crate::entry_type::EntryType;

use std::collections::HashSet;
use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use zeroize::Zeroize;

use crate::encoding::{About, Described};
use crate::seal::{Keys, Part};

/// How the store behaves, as set in the app's settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    /// How many days an unpinned entry is kept after it was last copied.
    pub retention_days: u32,
}

impl Default for Settings {
    /// History kept for 30 days.
    fn default() -> Self {
        Settings { retention_days: 30 }
    }
}

/// Identifies one clipboard entry for as long as it is in the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EntryId(i64);

impl EntryId {
    /// The number this id is handed out as, such as across the app's boundary.
    /// It names the same entry for as long as the entry is in the history, also
    /// after the store is opened again, and is never given to another entry.
    pub fn number(self) -> i64 {
        self.0
    }

    /// The id handed out as `number`. A number no entry has names nothing:
    /// getting, pinning and deleting it find no entry.
    pub fn from_number(number: i64) -> Self {
        EntryId(number)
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
    /// It was not recorded, for this reason.
    Refused(Refusal),
}

/// Why something copied was not recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// It was marked as concealed, as password managers mark passwords.
    Concealed,
    /// It was marked as transient: meant to be pasted once and not remembered.
    Transient,
    /// Recording is paused.
    Paused,
    /// It holds nothing: no text, no image bytes, no files.
    Empty,
    /// It is larger than the [`limits`] allow.
    TooLarge,
    /// The pinned entries alone leave no room for it within
    /// [`limits::MAX_ENTRIES`] and [`limits::MAX_TOTAL_BYTES`], so something
    /// pinned would have to be deleted.
    Full,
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

impl fmt::Debug for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Entry")
            .field("id", &self.id)
            .field("content", &self.content)
            .field("copied_at", &self.copied_at)
            .field("pinned", &self.pinned)
            .finish_non_exhaustive()
    }
}

/// The small form of a clipboard entry that a list of entries shows.
#[derive(Clone, PartialEq, Eq)]
pub struct EntrySummary {
    pub id: EntryId,
    pub kind: ContentKind,
    /// What it is to a person, for the icon beside it.
    pub entry_type: EntryType,
    /// Whether it has a picture of its own to show in place of an icon: an
    /// image, or one image file or app alone.
    pub has_picture: bool,
    /// The start of the text, on one line. Empty for an image.
    pub preview: String,
    /// An image's size, if known.
    pub dimensions: Option<Dimensions>,
    /// The name of the app it was copied from, if known.
    pub source_app_name: Option<String>,
    /// When it was last copied.
    pub copied_at: SystemTime,
    pub pinned: bool,
}

impl fmt::Debug for EntrySummary {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EntrySummary")
            .field("id", &self.id)
            .field("kind", &self.kind)
            .field("copied_at", &self.copied_at)
            .field("pinned", &self.pinned)
            .finish_non_exhaustive()
    }
}

/// Why a store could not be opened.
#[derive(Debug)]
pub enum OpenError {
    /// The store in the directory was made with another key. Nothing was changed.
    WrongKey,
    /// The files in the directory are not a clipboard history this version can
    /// read. Nothing was changed; [`ClipboardStore::erase`] starts over.
    Damaged(StoreError),
    /// The directory or its files could not be read or written.
    Failed(StoreError),
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            OpenError::WrongKey => write!(f, "the clipboard history was made with another key"),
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
            OpenError::WrongKey => None,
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
    /// What the store's files hold is not what this version wrote with this key.
    Unreadable,
    /// The operating system gave no random numbers for encrypting.
    NoRandomness,
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.0 {
            Reason::Database(error) => write!(f, "{error}"),
            Reason::Io(error) => write!(f, "{error}"),
            Reason::Unreadable => write!(f, "an entry could not be read"),
            Reason::NoRandomness => write!(f, "the operating system gave no random numbers"),
        }
    }
}

impl Error for StoreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match &self.0 {
            Reason::Database(error) => Some(error),
            Reason::Io(error) => Some(error),
            Reason::Unreadable | Reason::NoRandomness => None,
        }
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        StoreError(Reason::Database(error))
    }
}

impl From<seal::NoRandomness> for StoreError {
    fn from(_: seal::NoRandomness) -> Self {
        StoreError(Reason::NoRandomness)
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
    /// The entries deleted one by one that can still be put back, last deleted
    /// last: held only in memory, and sealed as they were in the database.
    deleted: Vec<(database::WholeRow, Listed)>,
    /// The `recency` the next entry copied gets.
    next_recency: i64,
    keys: Arc<Keys>,
    paused: bool,
    retention_days: u32,
}

impl Inner {
    fn listed_mut(&mut self, id: EntryId) -> Option<&mut Listed> {
        self.listed
            .iter_mut()
            .find(|listed| listed.summary.id == id)
    }

    /// Deletes the unpinned entries last copied more than the retention period
    /// before `now`, and returns how many there were.
    fn prune(&mut self, now: SystemTime) -> Result<usize, StoreError> {
        let retention = Duration::from_secs(u64::from(self.retention_days) * 24 * 60 * 60);
        let Some(oldest_kept) = now.checked_sub(retention) else {
            return Ok(0);
        };
        let expired: Vec<EntryId> = self
            .listed
            .iter()
            .filter(|listed| !listed.summary.pinned && listed.summary.copied_at < oldest_kept)
            .map(|listed| listed.summary.id)
            .collect();
        self.delete(&expired)?;
        Ok(expired.len())
    }

    /// Deletes the entries `ids`.
    fn delete(&mut self, ids: &[EntryId]) -> Result<(), StoreError> {
        if ids.is_empty() {
            return Ok(());
        }
        let transaction = self.connection.transaction()?;
        for id in ids {
            database::delete(&transaction, id.0)?;
        }
        transaction.commit()?;
        self.listed
            .retain(|listed| !ids.contains(&listed.summary.id));
        self.give_back_space();
        Ok(())
    }

    /// Shrinks the database file if much of it is deleted entries. If that
    /// fails, as on a full disk, the history is whole all the same and the next
    /// deletion tries again.
    fn give_back_space(&self) {
        let _ = database::give_back_space(&self.connection);
    }

    /// The least recently copied unpinned entries to delete so that one more, of
    /// `bytes`, fits within [`limits::MAX_ENTRIES`] and `max_total_bytes`; `None`
    /// if deleting every unpinned one would not make room.
    fn to_make_room(&self, bytes: usize, max_total_bytes: usize) -> Option<Vec<EntryId>> {
        let mut entries = self.listed.len() + 1;
        let mut total = bytes + self.listed.iter().map(|listed| listed.bytes).sum::<usize>();
        let mut unpinned = self.listed.iter().filter(|listed| !listed.summary.pinned);
        let mut evicted = Vec::new();
        while entries > limits::MAX_ENTRIES || total > max_total_bytes {
            let oldest = unpinned.next()?;
            entries -= 1;
            total -= oldest.bytes;
            evicted.push(oldest.summary.id);
        }
        Some(evicted)
    }
}

/// What the store keeps in memory about one entry.
struct Listed {
    summary: EntrySummary,
    /// The folded text a Query is matched against.
    searched: String,
    /// How many bytes its encrypted parts take in the database.
    bytes: usize,
}

impl Listed {
    fn matches(&self, words: &[String]) -> bool {
        words
            .iter()
            .all(|word| self.searched.contains(word.as_str()))
    }
}

impl ClipboardStore {
    /// Opens the store in `directory`, creating it if there is none.
    ///
    /// The store keeps only keys derived from `key`, and overwrites this copy of
    /// `key` and those keys with zeros: `key` as soon as they are derived, the
    /// derived keys when the store is dropped. The caller wipes its own copy.
    pub fn open(directory: &Path, key: [u8; 32], settings: Settings) -> Result<Self, OpenError> {
        let mut key = key;
        let keys = Keys::derive(&key);
        key.zeroize();
        std::fs::create_dir_all(directory)
            .map_err(|error| OpenError::Failed(StoreError(Reason::Io(error))))?;
        let new_key_check = keys
            .seal(Part::KeyCheck, &[], KEY_CHECK)
            .map_err(|error| OpenError::Failed(error.into()))?;
        let connection = database::open(directory, &new_key_check)?;
        let key_check = database::key_check(&connection)
            .map_err(database::OpenFailure::from)?
            .ok_or_else(damaged)?;
        if keys.open(Part::KeyCheck, &[], &key_check).as_deref() != Some(KEY_CHECK) {
            return Err(OpenError::WrongKey);
        }
        // Only once the key is known to be right. If it fails, as on a full disk,
        // the history works as before and the next opening tries again.
        let _ = database::make_shrinkable(&connection)
            .and_then(|()| database::give_back_space(&connection));
        let paused = database::paused(&connection).map_err(database::OpenFailure::from)?;
        let rows = database::rows(&connection).map_err(database::OpenFailure::from)?;
        let mut listed = Vec::with_capacity(rows.len());
        let mut next_recency = 1;
        let mut files = Vec::new();
        for row in rows {
            let kind = encoding::kind_from_code(row.kind).ok_or_else(damaged)?;
            let bytes = row.about.len() + row.payload_bytes;
            let about = keys
                .open(Part::About, &row.fingerprint, &row.about)
                .ok_or_else(damaged)?;
            let about = encoding::decode_about(kind, &about).ok_or_else(damaged)?;
            let copied_at = time_from_millis(row.copied_at).ok_or_else(damaged)?;
            listed.push(Listed::new(
                EntryId(row.id),
                kind,
                copied_at,
                row.pinned,
                &about,
                &HashSet::new(),
                bytes,
            ));
            next_recency = row.recency + 1;
            if let Described::Files(paths) = about.described {
                files.push((listed.len() - 1, paths));
            }
        }
        // Asked of the disk once, for every entry together.
        let folders = entry_type::folders(files.iter().flat_map(|(_, paths)| paths));
        for (index, paths) in &files {
            listed[*index].summary.entry_type = entry_type::of_files(paths, &folders);
        }
        Ok(ClipboardStore {
            inner: Mutex::new(Inner {
                connection,
                listed,
                deleted: Vec::new(),
                next_recency,
                keys: Arc::new(keys),
                paused,
                retention_days: settings.retention_days,
            }),
        })
    }

    /// Deletes the store in `directory`, every entry and setting in it, so the
    /// next [`ClipboardStore::open`] makes a new one. Other files in the
    /// directory are left alone. For when the store is damaged or its key is
    /// lost; call it only while no store is open on the directory.
    pub fn erase(directory: &Path) -> Result<(), StoreError> {
        database::erase(directory).map_err(|error| StoreError(Reason::Io(error)))
    }

    /// Records what was copied at `now`.
    pub fn record(&self, copied: Copied, now: SystemTime) -> Result<Recorded, StoreError> {
        self.record_within(copied, now, limits::MAX_TOTAL_BYTES)
    }

    /// Records what was copied at `now`, keeping the entries within
    /// `max_total_bytes` together.
    fn record_within(
        &self,
        copied: Copied,
        now: SystemTime,
        max_total_bytes: usize,
    ) -> Result<Recorded, StoreError> {
        let mut inner = self.lock();
        let inner = &mut *inner;
        if let Some(refusal) = refusal(&copied, inner.paused) {
            return Ok(Recorded::Refused(refusal));
        }
        let now = to_the_millisecond(now);
        let kind = copied.content.kind();
        let encoded = encoding::encode(&copied.content, &copied.source_app);
        let fingerprint = inner.keys.fingerprint(&encoded.content);
        let recency = inner.next_recency;

        let mut evicted = Vec::new();
        let mut bytes = 0;
        let recorded = match database::find(&inner.connection, &fingerprint)? {
            Some(id) => {
                database::move_to_top(&inner.connection, id, recency, millis(now))?;
                Recorded::MovedToTop(EntryId(id))
            }
            None => {
                let keys = &inner.keys;
                let about = keys.seal(Part::About, &fingerprint, &encoded.about)?;
                let payload = keys.seal(Part::Payload, &fingerprint, &encoded.payload)?;
                bytes = about.len() + payload.len();
                evicted = match inner.to_make_room(bytes, max_total_bytes) {
                    Some(evicted) => evicted,
                    None => return Ok(Recorded::Refused(Refusal::Full)),
                };
                let transaction = inner.connection.transaction()?;
                for id in &evicted {
                    database::delete(&transaction, id.0)?;
                }
                let id = database::insert(
                    &transaction,
                    &database::NewRow {
                        recency,
                        kind: i64::from(encoding::kind_code(kind)),
                        copied_at: millis(now),
                        fingerprint: &fingerprint,
                        about: &about,
                        payload: &payload,
                    },
                )?;
                transaction.commit()?;
                Recorded::Added(EntryId(id))
            }
        };

        inner.next_recency += 1;
        inner
            .listed
            .retain(|listed| !evicted.contains(&listed.summary.id));
        match recorded {
            Recorded::MovedToTop(id) => {
                let position = inner
                    .listed
                    .iter()
                    .position(|listed| listed.summary.id == id);
                let mut moved = inner
                    .listed
                    .remove(position.expect("a kept entry is listed"));
                moved.summary.copied_at = now;
                inner.listed.push(moved);
            }
            Recorded::Added(id) => {
                let about = About {
                    source_app: copied.source_app,
                    described: encoding::described(copied.content),
                };
                let folders = match &about.described {
                    Described::Files(paths) => entry_type::folders(paths),
                    _ => HashSet::new(),
                };
                inner
                    .listed
                    .push(Listed::new(id, kind, now, false, &about, &folders, bytes));
            }
            Recorded::Refused(_) => {}
        }
        if !evicted.is_empty() {
            inner.give_back_space();
        }
        inner.prune(now)?;
        Ok(recorded)
    }

    /// The entries that match `query`, at most `limit` of them: pinned entries
    /// first, then the others, each newest first.
    ///
    /// An entry matches when its text contains every word of the Query, ignoring
    /// case and accents. Its text is the plain text, the plain form of rich text,
    /// or the paths of copied files, and the name of the app it was copied from.
    /// Only the first [`limits::MAX_SEARCHED_BYTES`] (16 KiB) of an entry's
    /// folded text are matched: words past that point are not found, though
    /// [`ClipboardStore::get`] still returns the whole text. The app's name is
    /// always matched. An empty Query lists every entry.
    pub fn search(&self, query: &str, limit: usize) -> Vec<EntrySummary> {
        let words = fold::query_words(query);
        let inner = self.lock();
        let newest_first = || inner.listed.iter().rev();
        newest_first()
            .filter(|listed| listed.summary.pinned)
            .chain(newest_first().filter(|listed| !listed.summary.pinned))
            .filter(|listed| listed.matches(&words))
            .take(limit)
            .map(|listed| listed.summary.clone())
            .collect()
    }

    /// Pins or unpins entry `id`. Returns whether there is such an entry.
    pub fn pin(&self, id: EntryId, pinned: bool) -> Result<bool, StoreError> {
        let mut inner = self.lock();
        if !database::pin(&inner.connection, id.0, pinned)? {
            return Ok(false);
        }
        if let Some(listed) = inner.listed_mut(id) {
            listed.summary.pinned = pinned;
        }
        Ok(true)
    }

    /// Deletes entry `id`, pinned or not. Returns whether there was such an entry.
    /// It is gone from the disk at once, and can be put back until
    /// [`ClipboardStore::forget_deleted`]; see [`ClipboardStore::undo_delete`].
    pub fn delete(&self, id: EntryId) -> Result<bool, StoreError> {
        let mut inner = self.lock();
        let Some(row) = database::whole(&inner.connection, id.0)? else {
            return Ok(false);
        };
        database::delete(&inner.connection, id.0)?;
        let position = inner
            .listed
            .iter()
            .position(|listed| listed.summary.id == id);
        let listed = inner
            .listed
            .remove(position.expect("a kept entry is listed"));
        inner.deleted.push((row, listed));
        inner.give_back_space();
        Ok(true)
    }

    /// Puts back the entry [`ClipboardStore::delete`] deleted last, as it was and
    /// where it was, and returns its id; each further call puts back the one
    /// deleted before it. If the same was copied again since, that entry is
    /// returned instead. `None` when there is none to put back.
    pub fn undo_delete(&self) -> Result<Option<EntryId>, StoreError> {
        let mut inner = self.lock();
        let inner = &mut *inner;
        let Some((row, listed)) = inner.deleted.last() else {
            return Ok(None);
        };
        if let Some(id) = database::find(&inner.connection, &row.fingerprint)? {
            inner.deleted.pop();
            return Ok(Some(EntryId(id)));
        }
        let id = listed.summary.id;
        let transaction = inner.connection.transaction()?;
        let position = database::put_back(&transaction, id.0, row)?;
        transaction.commit()?;
        let (_, listed) = inner.deleted.pop().expect("there was one to put back");
        inner.listed.insert(position, listed);
        Ok(Some(id))
    }

    /// Forgets the entries deleted, so they can no longer be put back.
    pub fn forget_deleted(&self) {
        self.lock().deleted.clear();
    }

    /// Deletes every entry that is not pinned. Pinned entries stay; see
    /// [`ClipboardStore::clear_everything`] to delete them too.
    pub fn clear(&self) -> Result<(), StoreError> {
        let mut inner = self.lock();
        database::delete_unpinned(&inner.connection)?;
        inner.listed.retain(|listed| listed.summary.pinned);
        inner.deleted.clear();
        inner.give_back_space();
        Ok(())
    }

    /// Deletes the unpinned entries last copied more than the retention period
    /// before `now`, and returns how many there were. Recording prunes too.
    pub fn prune(&self, now: SystemTime) -> Result<usize, StoreError> {
        self.lock().prune(now)
    }

    /// Keeps unpinned entries for `days` after they were last copied, from the
    /// next prune on. The store does not remember it: the app passes it in its
    /// [`Settings`] each time it opens the store.
    pub fn set_retention(&self, days: u32) {
        self.lock().retention_days = days;
    }

    /// Pauses or resumes recording. While it is paused, nothing copied is recorded.
    pub fn set_paused(&self, paused: bool) -> Result<(), StoreError> {
        let mut inner = self.lock();
        database::set_paused(&inner.connection, paused)?;
        inner.paused = paused;
        Ok(())
    }

    /// Whether recording is paused.
    pub fn is_paused(&self) -> bool {
        self.lock().paused
    }

    /// Deletes every entry, pinned or not.
    pub fn clear_everything(&self) -> Result<(), StoreError> {
        let mut inner = self.lock();
        database::delete_all(&inner.connection)?;
        inner.listed.clear();
        inner.deleted.clear();
        inner.give_back_space();
        Ok(())
    }

    /// The whole entry `id`, if it is still in the history. A large one is
    /// decrypted while other calls go on, so reading it never holds up a search.
    pub fn get(&self, id: EntryId) -> Result<Option<Entry>, StoreError> {
        let (row, keys) = {
            let inner = self.lock();
            let Some(row) = database::whole(&inner.connection, id.0)? else {
                return Ok(None);
            };
            (row, Arc::clone(&inner.keys))
        };
        let unreadable = || StoreError(Reason::Unreadable);
        let kind = encoding::kind_from_code(row.kind).ok_or_else(unreadable)?;
        let about = keys
            .open(Part::About, &row.fingerprint, &row.about)
            .ok_or_else(unreadable)?;
        let payload = keys
            .open(Part::Payload, &row.fingerprint, &row.payload)
            .ok_or_else(unreadable)?;
        let about = encoding::decode_about(kind, &about).ok_or_else(unreadable)?;
        let content = encoding::decode_content(about.described, &payload).ok_or_else(unreadable)?;
        Ok(Some(Entry {
            id,
            content,
            source_app: about.source_app,
            copied_at: time_from_millis(row.copied_at).ok_or_else(unreadable)?,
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
    fn new(
        id: EntryId,
        kind: ContentKind,
        copied_at: SystemTime,
        pinned: bool,
        about: &About,
        folders: &HashSet<PathBuf>,
        bytes: usize,
    ) -> Self {
        let entry_type = match &about.described {
            Described::Text(text) | Described::RichText(text) => {
                entry_type::of_text(text, about.source_app.name.as_deref())
            }
            Described::Image { .. } => EntryType::Image,
            Described::Files(paths) => entry_type::of_files(paths, folders),
        };
        let has_picture = match &about.described {
            Described::Image { .. } => true,
            Described::Files(paths) => {
                paths.len() == 1 && matches!(entry_type, EntryType::Image | EntryType::App)
            }
            _ => false,
        };
        let (preview, dimensions) = match &about.described {
            Described::Text(text) | Described::RichText(text) => (preview(text), None),
            Described::Image { dimensions, .. } => (String::new(), *dimensions),
            Described::Files(paths) => {
                let names: Vec<_> = paths
                    .iter()
                    .map(|path| {
                        path.file_name()
                            .unwrap_or(path.as_os_str())
                            .to_string_lossy()
                    })
                    .collect();
                (preview(&names.join(", ")), None)
            }
        };
        Listed {
            summary: EntrySummary {
                id,
                kind,
                entry_type,
                has_picture,
                preview,
                dimensions,
                source_app_name: about.source_app.name.clone(),
                copied_at,
                pinned,
            },
            searched: {
                let limit = limits::MAX_SEARCHED_BYTES;
                let mut searched = String::new();
                match &about.described {
                    Described::Text(text) | Described::RichText(text) => {
                        fold::fold_into(text, &mut searched, limit);
                    }
                    Described::Image { .. } => {}
                    Described::Files(paths) => {
                        for path in paths {
                            fold::fold_into(&path.to_string_lossy(), &mut searched, limit);
                            if searched.len() < limit {
                                searched.push('\n');
                            }
                        }
                    }
                }
                // The app's name is searched however long the text is.
                if let Some(name) = &about.source_app.name {
                    searched.push('\n');
                    fold::fold_into(name, &mut searched, usize::MAX);
                }
                searched
            },
            bytes,
        }
    }
}

/// Why `copied` is not to be recorded, if it is not.
fn refusal(copied: &Copied, paused: bool) -> Option<Refusal> {
    let size = copied.content.size();
    let limit = match copied.content.kind() {
        ContentKind::Image => limits::MAX_IMAGE_BYTES,
        ContentKind::Text | ContentKind::RichText | ContentKind::Files => limits::MAX_TEXT_BYTES,
    };
    if copied.concealed {
        Some(Refusal::Concealed)
    } else if copied.transient {
        Some(Refusal::Transient)
    } else if paused {
        Some(Refusal::Paused)
    } else if size == 0 {
        Some(Refusal::Empty)
    } else if size > limit {
        Some(Refusal::TooLarge)
    } else {
        None
    }
}

/// The start of `text` on one line: its words with one space between them, cut
/// after [`limits::PREVIEW_CHARACTERS`] characters.
fn preview(text: &str) -> String {
    let mut preview = String::new();
    let mut characters = 0;
    for word in text.split_whitespace() {
        if characters > 0 {
            if characters == limits::PREVIEW_CHARACTERS {
                break;
            }
            preview.push(' ');
            characters += 1;
        }
        for character in word.chars() {
            if characters == limits::PREVIEW_CHARACTERS {
                return preview;
            }
            preview.push(character);
            characters += 1;
        }
    }
    preview
}

fn damaged() -> OpenError {
    OpenError::Damaged(StoreError(Reason::Unreadable))
}

/// What is sealed with the store's key when it is made, to tell later whether
/// a key is the same.
const KEY_CHECK: &[u8] = b"Ferrolight clipboard history";

/// A time as kept: whole milliseconds since the Unix epoch.
fn millis(time: SystemTime) -> i64 {
    match time.duration_since(UNIX_EPOCH) {
        Ok(after) => i64::try_from(after.as_millis()).unwrap_or(i64::MAX),
        Err(before) => i64::try_from(before.duration().as_millis()).map_or(i64::MIN, |ms| -ms),
    }
}

/// The time kept as `millis`, or `None` if this system's clock cannot hold it.
fn time_from_millis(millis: i64) -> Option<SystemTime> {
    let duration = Duration::from_millis(millis.unsigned_abs());
    if millis >= 0 {
        UNIX_EPOCH.checked_add(duration)
    } else {
        UNIX_EPOCH.checked_sub(duration)
    }
}

/// `time` as it is kept, to the millisecond.
fn to_the_millisecond(time: SystemTime) -> SystemTime {
    time_from_millis(millis(time)).unwrap_or(time)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A store in a folder of its own, removed when dropped.
    struct Folder(PathBuf);

    impl Folder {
        fn new(label: &str) -> Self {
            let name = format!("ferrolight-clipboard-{label}-{}", std::process::id());
            let folder = std::env::temp_dir().join(name);
            let _ = std::fs::remove_dir_all(&folder);
            Folder(folder)
        }

        fn open(&self) -> ClipboardStore {
            ClipboardStore::open(&self.0, [7; 32], Settings::default()).unwrap()
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// Room for three of [`text`]'s entries, with what encrypting adds, not four.
    const ROOM: usize = 3_900;

    /// A text of 1,000 bytes that starts with `name`.
    fn text(name: &str) -> Copied {
        Copied::text(format!("{name:<1000}"))
    }

    fn record(store: &ClipboardStore, name: &str) -> Recorded {
        store.record_within(text(name), UNIX_EPOCH, ROOM).unwrap()
    }

    fn names(store: &ClipboardStore) -> Vec<String> {
        let listed = store.search("", 10);
        listed.into_iter().map(|entry| entry.preview).collect()
    }

    #[test]
    fn entries_over_the_total_size_make_room_by_deleting_the_oldest_unpinned_ones() {
        let folder = Folder::new("total-size");
        let store = folder.open();
        let Recorded::Added(pinned) = record(&store, "pinned") else {
            panic!("it was not added");
        };
        store.pin(pinned, true).unwrap();
        record(&store, "one");
        record(&store, "two");
        assert_eq!(names(&store), ["pinned", "two", "one"]);

        record(&store, "three");

        assert_eq!(names(&store), ["pinned", "three", "two"]);
        drop(store);

        // The sizes are known again after opening.
        let store = folder.open();
        assert_eq!(names(&store), ["pinned", "three", "two"]);
        record(&store, "four");
        assert_eq!(names(&store), ["pinned", "four", "three"]);

        // Copying what is kept already takes no more room.
        record(&store, "three");
        assert_eq!(names(&store), ["pinned", "three", "four"]);
    }

    #[test]
    fn nothing_is_deleted_when_pinned_entries_leave_no_room() {
        let folder = Folder::new("total-size-pinned");
        let store = folder.open();
        record(&store, "unpinned");
        for name in ["one", "two"] {
            let Recorded::Added(id) = record(&store, name) else {
                panic!("it was not added");
            };
            store.pin(id, true).unwrap();
        }
        let large = Copied::text("large ".repeat(400));

        assert_eq!(
            store.record_within(large, UNIX_EPOCH, ROOM).unwrap(),
            Recorded::Refused(Refusal::Full)
        );
        assert_eq!(names(&store), ["two", "one", "unpinned"]);
    }
}
