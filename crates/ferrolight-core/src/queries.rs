//! Query History: the Queries a person chose a Result for, kept on the device
//! so they can be offered back as Suggestions while typing.
//!
//! Each Query is kept once, however it was written: Queries that fold to the
//! same text (ignoring case, accents and repeated spaces) are one entry, which
//! keeps the spelling last typed. Each has a fading score of how often and how
//! recently it was chosen (see [`crate::stored`]). At most [`MAX_QUERIES`] are
//! kept; past that the least used are forgotten, and one unused for about 100
//! days fades out by itself. While remembering is paused, nothing is recorded,
//! and what was recorded before is still offered.
//!
//! # The file
//!
//! `queries.txt` in the data directory: a first line `Ferrolight query history
//! 1`; then `paused` while remembering is paused; then a line per Query, of
//! `query`, its score and when it was last chosen in seconds since 1970, and its
//! text, separated by tabs; then a last line `end`. Text is escaped as in what
//! is learned. A file that does not read back whole is ignored, as if nothing
//! had been recorded.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::files::seconds;
use crate::fold;
use crate::stored::{
    escape, finite, half_lives, unescape, used, worth, write_beside, FORGOTTEN_BELOW,
};

const FILE_NAME: &str = "queries.txt";
const TEMPORARY_NAME: &str = "queries.txt.tmp";
const FIRST_LINE: &str = "Ferrolight query history 1";
const PAUSED_LINE: &str = "paused";
const LAST_LINE: &str = "end";

/// The most Queries kept.
const MAX_QUERIES: usize = 500;

/// A Query chosen before.
#[derive(Debug, Clone)]
struct Entry {
    /// As last typed, without spaces around it and with one space between words.
    text: String,
    /// Folded, as a search folds it.
    folded: String,
    /// How often and how recently it was chosen, as a fading score.
    level: f64,
    /// When it was last chosen, in seconds since 1970.
    at: i64,
}

#[derive(Debug, Default)]
pub(crate) struct QueryHistory {
    entries: Vec<Entry>,
    paused: bool,
    directory: Option<PathBuf>,
}

/// `query` without spaces around it and with one space between its words.
fn tidy(query: &str) -> String {
    query.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl QueryHistory {
    /// The history kept in `directory`, keeping it there from now on. A file
    /// that is missing or damaged counts as an empty history that is not paused.
    pub fn open(directory: &Path) -> QueryHistory {
        let (entries, paused) = load(&directory.join(FILE_NAME)).unwrap_or_default();
        let mut history = QueryHistory {
            entries,
            paused,
            directory: Some(directory.to_path_buf()),
        };
        history.prune(seconds(SystemTime::now()));
        history
    }

    /// Records that a Result was chosen for `query` at `at` (seconds since
    /// 1970), unless the Query is blank or remembering is paused, and saves.
    ///
    /// # Errors
    ///
    /// If the history could not be saved; it is still used until the core is
    /// dropped.
    pub fn record(&mut self, query: &str, at: i64) -> io::Result<()> {
        let folded = fold::fold_query(query);
        if folded.is_empty() || self.paused {
            return Ok(());
        }
        let now = half_lives(at);
        let text = tidy(query);
        match self.entries.iter_mut().find(|entry| entry.folded == folded) {
            Some(entry) => {
                entry.level = used(Some(entry.level), now);
                entry.at = entry.at.max(at);
                entry.text = text;
            }
            None => self.entries.push(Entry {
                text,
                folded,
                level: now,
                at,
            }),
        }
        self.prune(at);
        self.save()
    }

    /// Every past Query, folded.
    pub fn folded(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry| entry.folded.as_str())
    }

    /// The past Queries that start with `typed` and are longer than it, ignoring
    /// case, accents and repeated spaces: the most used first, then the most
    /// recent; at most `limit`.
    pub fn suggestions(&self, typed: &str, limit: usize) -> Vec<String> {
        let typed = fold::fold_query(typed);
        if typed.is_empty() {
            return Vec::new();
        }
        let mut fitting: Vec<&Entry> = self
            .entries
            .iter()
            .filter(|entry| entry.folded.len() > typed.len() && entry.folded.starts_with(&typed))
            .collect();
        fitting.sort_by(|a, b| {
            b.level
                .total_cmp(&a.level)
                .then(b.at.cmp(&a.at))
                .then_with(|| a.text.cmp(&b.text))
        });
        fitting
            .into_iter()
            .take(limit)
            .map(|entry| entry.text.clone())
            .collect()
    }

    /// Forgets `query`, however it is written, and saves; returns whether it
    /// was kept.
    ///
    /// # Errors
    ///
    /// If the history could not be saved; the Query stays forgotten until the
    /// core is dropped.
    pub fn forget(&mut self, query: &str) -> io::Result<bool> {
        let folded = fold::fold_query(query);
        let Some(at) = self.entries.iter().position(|entry| entry.folded == folded) else {
            return Ok(false);
        };
        self.entries.remove(at);
        self.save()?;
        Ok(true)
    }

    /// Forgets every Query, and saves. Whether remembering is paused stays.
    ///
    /// # Errors
    ///
    /// If the history could not be saved.
    pub fn clear(&mut self) -> io::Result<()> {
        self.entries.clear();
        self.save()
    }

    pub fn paused(&self) -> bool {
        self.paused
    }

    /// Pauses remembering, or takes it up again, and saves.
    ///
    /// # Errors
    ///
    /// If the history could not be saved; the change holds until the core is
    /// dropped.
    pub fn set_paused(&mut self, paused: bool) -> io::Result<()> {
        self.paused = paused;
        self.save()
    }

    /// Forgets the Queries that have faded away by `at` (seconds since 1970),
    /// then the least used past [`MAX_QUERIES`].
    fn prune(&mut self, at: i64) {
        let now = half_lives(at);
        self.entries
            .retain(|entry| worth(entry.level, now) >= FORGOTTEN_BELOW);
        if self.entries.len() > MAX_QUERIES {
            self.entries
                .sort_by(|a, b| b.level.total_cmp(&a.level).then(b.at.cmp(&a.at)));
            self.entries.truncate(MAX_QUERIES);
        }
    }

    fn save(&self) -> io::Result<()> {
        let Some(directory) = &self.directory else {
            return Ok(());
        };
        let mut text = String::from(FIRST_LINE);
        text.push('\n');
        if self.paused {
            text.push_str(PAUSED_LINE);
            text.push('\n');
        }
        for entry in &self.entries {
            let _ = write!(text, "query\t{}\t{}\t", entry.level, entry.at);
            escape(&entry.text, &mut text);
            text.push('\n');
        }
        text.push_str(LAST_LINE);
        text.push('\n');
        write_beside(directory, FILE_NAME, TEMPORARY_NAME, &text)
    }
}

/// The Queries and whether remembering is paused, saved at `path`, if the
/// file reads back whole.
fn load(path: &Path) -> Option<(Vec<Entry>, bool)> {
    let text = fs::read_to_string(path).ok()?;
    let mut lines = text.strip_suffix('\n')?.split('\n').peekable();
    if lines.next()? != FIRST_LINE {
        return None;
    }
    let paused = lines.next_if_eq(&PAUSED_LINE).is_some();
    let mut entries = Vec::new();
    let mut ended = false;
    for line in lines {
        if ended {
            return None;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        match fields.as_slice() {
            ["query", level, at, text] => {
                let text = unescape(text)?;
                let folded = fold::fold_query(&text);
                if folded.is_empty() {
                    return None;
                }
                entries.push(Entry {
                    text,
                    folded,
                    level: finite(level)?,
                    at: at.parse().ok()?,
                });
            }
            [LAST_LINE] => ended = true,
            _ => return None,
        }
    }
    ended.then_some((entries, paused))
}
