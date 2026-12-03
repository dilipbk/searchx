//! The calculation history: each calculation whose answer a person copied,
//! newest first, kept in the data directory so the Query `=` can recall it.
//!
//! It holds only what the person chose to copy: the Query and the answer.
//!
//! # The file
//!
//! `calculations.txt` in the data directory: a first line
//! `Ferrolight calculation history 1`, then one line per calculation, newest
//! first: the Query, a tab, the answer. A backslash, tab, line feed or carriage
//! return inside either is written `\\`, `\t`, `\n` or `\r`. The file is written
//! beside its final name and renamed over it, so it is always one whole version
//! or the other; it is not flushed to the disk first, so recording never waits
//! on the disk, and a file that does not read back whole after a crash is
//! ignored, as if the history were empty.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The history's file name in the data directory.
const FILE_NAME: &str = "calculations.txt";
const TEMPORARY_NAME: &str = "calculations.txt.tmp";
/// The file's first line: what it is, and the version of its format.
const FIRST_LINE: &str = "Ferrolight calculation history 1";

/// The most calculations kept; recording one more forgets the oldest.
pub(crate) const MAX_CALCULATIONS: usize = 100;

/// A calculation whose answer was copied: the Query, and the answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Calculation {
    pub query: String,
    pub answer: String,
}

/// The calculations kept in one data directory, newest first.
#[derive(Debug)]
pub(crate) struct History {
    directory: PathBuf,
    calculations: Vec<Calculation>,
}

impl History {
    /// The history kept in `directory`, holding what was saved there, if it
    /// reads back whole.
    pub fn open(directory: &Path) -> History {
        History {
            calculations: load(&directory.join(FILE_NAME)).unwrap_or_default(),
            directory: directory.to_path_buf(),
        }
    }

    /// Every calculation, newest first.
    pub fn calculations(&self) -> &[Calculation] {
        &self.calculations
    }

    /// Puts `calculation` first, moving it there if it was already kept, and
    /// forgets the oldest past [`MAX_CALCULATIONS`]; then saves the history.
    ///
    /// # Errors
    ///
    /// If the file could not be written; the history is then as it was.
    pub fn record(&mut self, calculation: Calculation) -> io::Result<()> {
        let older = self
            .calculations
            .iter()
            .filter(|kept| **kept != calculation)
            .take(MAX_CALCULATIONS - 1)
            .cloned();
        let calculations = std::iter::once(calculation.clone()).chain(older).collect();
        self.save(calculations)
    }

    /// Forgets every calculation, and saves the empty history.
    ///
    /// # Errors
    ///
    /// If the file could not be written; the history is then as it was.
    pub fn clear(&mut self) -> io::Result<()> {
        self.save(Vec::new())
    }

    /// Writes `calculations` as the history, then holds them.
    fn save(&mut self, calculations: Vec<Calculation>) -> io::Result<()> {
        let mut text = String::from(FIRST_LINE);
        text.push('\n');
        for calculation in &calculations {
            escape(&calculation.query, &mut text);
            text.push('\t');
            escape(&calculation.answer, &mut text);
            text.push('\n');
        }
        fs::create_dir_all(&self.directory)?;
        let temporary = self.directory.join(TEMPORARY_NAME);
        fs::write(&temporary, text)?;
        fs::rename(&temporary, self.directory.join(FILE_NAME))?;
        self.calculations = calculations;
        Ok(())
    }
}

/// The calculations saved at `path`, if the file reads back whole.
fn load(path: &Path) -> Option<Vec<Calculation>> {
    let text = fs::read_to_string(path).ok()?;
    let mut lines = text.strip_suffix('\n')?.split('\n');
    if lines.next()? != FIRST_LINE {
        return None;
    }
    lines
        .take(MAX_CALCULATIONS)
        .map(|line| {
            let (query, answer) = line.split_once('\t')?;
            Some(Calculation {
                query: unescape(query)?,
                answer: unescape(answer)?,
            })
        })
        .collect()
}

/// Appends `text` to `out`, writing a backslash, tab, line feed or carriage
/// return as an escape.
fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
}

/// The text `escape` wrote as `escaped`; `None` for an escape it never writes.
fn unescape(escaped: &str) -> Option<String> {
    let mut text = String::with_capacity(escaped.len());
    let mut chars = escaped.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            text.push(c);
            continue;
        }
        text.push(match chars.next()? {
            '\\' => '\\',
            't' => '\t',
            'n' => '\n',
            'r' => '\r',
            _ => return None,
        });
    }
    Some(text)
}
