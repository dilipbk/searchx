//! Instant Answers joined to search: the answer a Query has, put before the
//! Items the core finds for it.

use std::time::SystemTime;

use ferrolight_answers::{answer, Context};
use jiff::ZonedDateTime;

/// An answer Result: what is shown, what is copied, the note beside it, and the
/// Query it answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AnswerRow {
    pub shown: String,
    pub copied: String,
    pub note: String,
    pub query: String,
}

/// What Instant Answers are computed from besides the Query.
#[derive(Debug, Default)]
pub(crate) struct Answers {}

impl Answers {
    /// The answer Results that come first for `query`: its Instant Answer, if it
    /// has one.
    pub fn rows(&self, query: &str) -> Vec<AnswerRow> {
        let query = query.trim();
        // A clock outside what can be written as a date gives no "now", and so
        // no answer; the Items are still found.
        let Ok(now) = ZonedDateTime::try_from(SystemTime::now()) else {
            return Vec::new();
        };
        let context = Context {
            now,
            exchange_rates: None,
        };
        answer(query, &context)
            .map(|answer| AnswerRow {
                shown: answer.shown,
                copied: answer.copied,
                note: answer.note.unwrap_or_default(),
                query: query.to_string(),
            })
            .into_iter()
            .collect()
    }
}
