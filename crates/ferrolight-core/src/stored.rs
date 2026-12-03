//! What the core keeps on the device about what a person does (what was
//! learned from what they chose, and their Query History) shares a way of
//! fading scores, of writing text in a line-based file and of saving that file.
//!
//! # Scores that fade
//!
//! A score grows by one with each use and halves every [`HALF_LIFE`] without
//! one. It is stored as the moment, counted in half-lives since 1970, at which
//! it will have faded to 1: a score `s` at moment `t` is stored as
//! `t / HALF_LIFE + log2(s)`. Two scores stored this way compare the same at any
//! moment, so nothing is rewritten as time passes (Firefox keeps its Frecency
//! the same way).

use std::fs;
use std::io;
use std::path::Path;

/// Scores halve every 30 days without use.
const HALF_LIFE: f64 = 30.0 * 86_400.0;

/// What has faded below this is forgotten: about 100 days after a single use.
pub(crate) const FORGOTTEN_BELOW: f64 = 0.1;

/// `seconds` since 1970, in half-lives.
pub(crate) fn half_lives(seconds: i64) -> f64 {
    seconds as f64 / HALF_LIFE
}

/// A fading score stored as `level` (or none yet), after one more use at `now`,
/// in half-lives since 1970.
pub(crate) fn used(level: Option<f64>, now: f64) -> f64 {
    match level {
        None => now,
        Some(level) => now + ((level - now).exp2() + 1.0).log2(),
    }
}

/// What a fading score stored as `level` is worth at `now`.
pub(crate) fn worth(level: f64, now: f64) -> f64 {
    (level - now).exp2()
}

/// Writes `text` to `temporary` in `directory`, created if missing, and renames
/// it over `name`, so the file there is always one whole version or the other.
/// It is not flushed to the disk first, so it never waits on the disk; a file
/// that does not read back whole after a crash is ignored by whoever reads it.
pub(crate) fn write_beside(
    directory: &Path,
    name: &str,
    temporary: &str,
    text: &str,
) -> io::Result<()> {
    fs::create_dir_all(directory)?;
    let temporary = directory.join(temporary);
    fs::write(&temporary, text)?;
    fs::rename(&temporary, directory.join(name))
}

/// A number written in a file, if it is one and is finite.
pub(crate) fn finite(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|value| value.is_finite())
}

/// Appends `text` to `out`, writing a backslash, tab, line feed or carriage
/// return as an escape.
pub(crate) fn escape(text: &str, out: &mut String) {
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
pub(crate) fn unescape(escaped: &str) -> Option<String> {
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
