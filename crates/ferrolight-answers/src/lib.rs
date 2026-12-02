//! Instant Answers: a Result whose content is computed locally and deterministically
//! from the Query, such as a calculation, a unit conversion, a time in another zone
//! or a count of days.
//!
//! Terms such as Query, Result and Instant Answer are defined in `CONTEXT.md` at the
//! repository root.

mod calculation;
mod dates;
mod display;
mod engine;
mod gate;
mod rates;
mod rewrite;
mod time_zones;
mod tokens;

use jiff::ZonedDateTime;

pub use crate::rates::ExchangeRates;

/// What an Instant Answer may depend on besides the Query itself.
#[derive(Debug, Clone)]
pub struct Context {
    /// The current date and time, in the person's own time zone.
    pub now: ZonedDateTime,
    /// The latest exchange rates, if any have been downloaded. Without them no
    /// currency is converted.
    pub exchange_rates: Option<ExchangeRates>,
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
    time_zones::answer(query, &context.now)
        .or_else(|| dates::answer(query, context.now.date()))
        .or_else(|| calculation::answer(query, context.exchange_rates.as_ref()))
}
