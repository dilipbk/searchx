//! Instant Answers: a Result whose content is computed locally and deterministically
//! from the Query, such as a calculation, a unit conversion, a time in another zone
//! or a count of days.
//!
//! Terms such as Query, Result and Instant Answer are defined in `CONTEXT.md` at the
//! repository root.

mod display;
mod engine;
mod gate;
mod rewrite;
mod tokens;

use jiff::ZonedDateTime;

/// What an Instant Answer may depend on besides the Query itself.
#[derive(Debug, Clone)]
pub struct Context {
    /// The current date and time, in the person's own time zone.
    pub now: ZonedDateTime,
}

/// A Result computed from the Query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstantAnswer {
    /// The text to show.
    pub shown: String,
    /// The text to copy when the answer is chosen.
    pub copied: String,
    /// A short note shown beside the answer, such as the date of the exchange rates.
    pub note: Option<String>,
}

/// Returns the Instant Answer for a Query, or nothing when the Query is not a
/// calculation, a conversion, a time-zone or a date question.
pub fn answer(query: &str, context: &Context) -> Option<InstantAnswer> {
    let _ = context;
    let tokens = tokens::tokens(query);
    if !gate::is_calculation(query, &tokens) {
        return None;
    }
    let expression = rewrite::rewrite(&tokens);
    let value = engine::evaluate(&expression.text)?;
    let written = display::value(&value, expression.base)?;
    if gate::merely_repeats(query, &tokens, &written.copied) {
        return None;
    }
    Some(InstantAnswer {
        shown: written.shown,
        copied: written.copied,
        note: None,
    })
}
