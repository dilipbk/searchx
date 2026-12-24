//! The one database file the history is kept in.
//!
//! Each entry is one row of the `entry` table. Its `about` and `payload` parts
//! are described in [`crate::encoding`]. `recency` orders the history: the entry
//! copied last has the highest.

use std::path::Path;

use rusqlite::{params, Connection, ErrorCode, OptionalExtension};

/// The name of the database file in the store's directory.
pub(crate) const FILE_NAME: &str = "clipboard-history.sqlite";

/// The version of the layout below, kept in the file's `user_version`.
const LAYOUT_VERSION: i64 = 1;

const LAYOUT: &str = "
    CREATE TABLE entry (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        recency INTEGER NOT NULL,
        kind INTEGER NOT NULL,
        copied_at INTEGER NOT NULL,
        pinned INTEGER NOT NULL,
        fingerprint BLOB NOT NULL UNIQUE,
        about BLOB NOT NULL,
        payload BLOB NOT NULL
    );
    CREATE TABLE state (
        name TEXT PRIMARY KEY,
        value NOT NULL
    ) WITHOUT ROWID;
";

/// The name in the `state` table of whether recording is paused.
const PAUSED: &str = "paused";

/// The name in the `state` table of the value sealed with the store's key when
/// it was made, which tells whether a key is the same.
const KEY_CHECK: &str = "key check";

/// Why the database could not be opened.
pub(crate) enum OpenFailure {
    /// The file is not a database, or not one with this store's layout.
    Damaged(rusqlite::Error),
    Failed(rusqlite::Error),
}

impl From<rusqlite::Error> for OpenFailure {
    fn from(error: rusqlite::Error) -> Self {
        match error.sqlite_error_code() {
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => {
                OpenFailure::Damaged(error)
            }
            _ => OpenFailure::Failed(error),
        }
    }
}

/// Opens the database in `directory`, creating it with its layout and
/// `new_key_check` if there is none.
pub(crate) fn open(directory: &Path, new_key_check: &[u8]) -> Result<Connection, OpenFailure> {
    let mut connection = Connection::open(directory.join(FILE_NAME))?;
    let _mode: String = connection.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))?;
    connection.pragma_update(None, "synchronous", "NORMAL")?;
    // Deleted, cleared and pruned entries' encrypted bytes are overwritten with
    // zeros rather than left in free pages, where a key that leaked later could
    // still open them.
    let _secure_delete: i64 =
        connection.query_row("PRAGMA secure_delete = ON", [], |row| row.get(0))?;

    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version == 0 {
        let transaction = connection.transaction()?;
        transaction.execute_batch(LAYOUT)?;
        transaction.execute(
            "INSERT INTO state (name, value) VALUES (?1, ?2)",
            params![KEY_CHECK, new_key_check],
        )?;
        transaction.pragma_update(None, "user_version", LAYOUT_VERSION)?;
        transaction.commit()?;
    }
    Ok(connection)
}

/// Deletes the database file in `directory` and the files SQLite keeps beside
/// it, if they are there. Nothing else in the directory is touched.
pub(crate) fn erase(directory: &Path) -> std::io::Result<()> {
    for suffix in ["", "-wal", "-shm", "-journal"] {
        match std::fs::remove_file(directory.join(format!("{FILE_NAME}{suffix}"))) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

/// The value sealed with the store's key when it was made.
pub(crate) fn key_check(connection: &Connection) -> rusqlite::Result<Option<Vec<u8>>> {
    connection
        .query_row(
            "SELECT value FROM state WHERE name = ?1",
            [KEY_CHECK],
            |row| row.get(0),
        )
        .optional()
}

/// One row as opening the store reads it.
pub(crate) struct Row {
    pub id: i64,
    pub recency: i64,
    pub kind: i64,
    pub copied_at: i64,
    pub pinned: bool,
    pub fingerprint: Vec<u8>,
    pub about: Vec<u8>,
}

/// Every row, least recent first.
pub(crate) fn rows(connection: &Connection) -> rusqlite::Result<Vec<Row>> {
    let mut statement = connection.prepare(
        "SELECT id, recency, kind, copied_at, pinned, fingerprint, about
         FROM entry ORDER BY recency",
    )?;
    let rows = statement.query_map([], |row| {
        Ok(Row {
            id: row.get(0)?,
            recency: row.get(1)?,
            kind: row.get(2)?,
            copied_at: row.get(3)?,
            pinned: row.get(4)?,
            fingerprint: row.get(5)?,
            about: row.get(6)?,
        })
    })?;
    rows.collect()
}

/// The entry whose content has `fingerprint`, if there is one.
pub(crate) fn find(connection: &Connection, fingerprint: &[u8]) -> rusqlite::Result<Option<i64>> {
    connection
        .query_row(
            "SELECT id FROM entry WHERE fingerprint = ?1",
            [fingerprint],
            |row| row.get(0),
        )
        .optional()
}

/// A new entry to add.
pub(crate) struct NewRow<'a> {
    pub recency: i64,
    pub kind: i64,
    pub copied_at: i64,
    pub fingerprint: &'a [u8],
    pub about: &'a [u8],
    pub payload: &'a [u8],
}

/// Adds an entry, and returns its id.
pub(crate) fn insert(connection: &Connection, row: &NewRow) -> rusqlite::Result<i64> {
    connection.execute(
        "INSERT INTO entry (recency, kind, copied_at, pinned, fingerprint, about, payload)
         VALUES (?1, ?2, ?3, 0, ?4, ?5, ?6)",
        params![
            row.recency,
            row.kind,
            row.copied_at,
            row.fingerprint,
            row.about,
            row.payload
        ],
    )?;
    Ok(connection.last_insert_rowid())
}

/// Makes entry `id` the most recent, copied at `copied_at`.
pub(crate) fn move_to_top(
    connection: &Connection,
    id: i64,
    recency: i64,
    copied_at: i64,
) -> rusqlite::Result<()> {
    connection.execute(
        "UPDATE entry SET recency = ?2, copied_at = ?3 WHERE id = ?1",
        params![id, recency, copied_at],
    )?;
    Ok(())
}

/// Pins or unpins entry `id`. Returns whether it is there.
pub(crate) fn pin(connection: &Connection, id: i64, pinned: bool) -> rusqlite::Result<bool> {
    let changed = connection.execute(
        "UPDATE entry SET pinned = ?2 WHERE id = ?1",
        params![id, pinned],
    )?;
    Ok(changed > 0)
}

/// Deletes entry `id`. Returns whether it was there.
pub(crate) fn delete(connection: &Connection, id: i64) -> rusqlite::Result<bool> {
    let changed = connection.execute("DELETE FROM entry WHERE id = ?1", [id])?;
    Ok(changed > 0)
}

/// Puts back entry `id`, deleted when it was `row`, and returns how many entries
/// were copied less recently.
pub(crate) fn put_back(
    connection: &Connection,
    id: i64,
    row: &WholeRow,
) -> rusqlite::Result<usize> {
    connection.execute(
        "INSERT INTO entry (id, recency, kind, copied_at, pinned, fingerprint, about, payload)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            row.recency,
            row.kind,
            row.copied_at,
            row.pinned,
            row.fingerprint,
            row.about,
            row.payload
        ],
    )?;
    connection
        .query_row(
            "SELECT COUNT(*) FROM entry WHERE recency < ?1",
            [row.recency],
            |counted| counted.get::<_, i64>(0),
        )
        .map(|less_recent| usize::try_from(less_recent).unwrap_or(0))
}

/// Deletes every entry that is not pinned.
pub(crate) fn delete_unpinned(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute("DELETE FROM entry WHERE pinned = 0", [])?;
    Ok(())
}

/// Deletes every entry.
pub(crate) fn delete_all(connection: &Connection) -> rusqlite::Result<()> {
    connection.execute("DELETE FROM entry", [])?;
    Ok(())
}

/// Whether recording is paused.
pub(crate) fn paused(connection: &Connection) -> rusqlite::Result<bool> {
    let paused = connection
        .query_row("SELECT value FROM state WHERE name = ?1", [PAUSED], |row| {
            row.get(0)
        })
        .optional()?;
    Ok(paused.unwrap_or(false))
}

pub(crate) fn set_paused(connection: &Connection, paused: bool) -> rusqlite::Result<()> {
    connection.execute(
        "INSERT INTO state (name, value) VALUES (?1, ?2)
         ON CONFLICT (name) DO UPDATE SET value = excluded.value",
        params![PAUSED, paused],
    )?;
    Ok(())
}

/// One whole row, as fetching an entry reads it.
pub(crate) struct WholeRow {
    pub recency: i64,
    pub kind: i64,
    pub copied_at: i64,
    pub pinned: bool,
    pub fingerprint: Vec<u8>,
    pub about: Vec<u8>,
    pub payload: Vec<u8>,
}

/// Entry `id`, if it is there.
pub(crate) fn whole(connection: &Connection, id: i64) -> rusqlite::Result<Option<WholeRow>> {
    connection
        .query_row(
            "SELECT kind, copied_at, pinned, fingerprint, about, payload, recency
             FROM entry WHERE id = ?1",
            [id],
            |row| {
                Ok(WholeRow {
                    recency: row.get(6)?,
                    kind: row.get(0)?,
                    copied_at: row.get(1)?,
                    pinned: row.get(2)?,
                    fingerprint: row.get(3)?,
                    about: row.get(4)?,
                    payload: row.get(5)?,
                })
            },
        )
        .optional()
}
