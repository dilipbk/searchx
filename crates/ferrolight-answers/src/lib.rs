//! Instant Answers: a Result whose content is computed locally and deterministically
//! from the Query, such as a calculation, a unit conversion, a time in another zone
//! or a count of days.
//!
//! Terms such as Query, Result and Instant Answer are defined in `CONTEXT.md` at the
//! repository root.
//!
//! There is one entry point, [`answer`]. It keeps nothing between calls: what an
//! answer may depend on besides the Query, the current time and the exchange
//! rates, is passed in a [`Context`]. It reads no clock for the date, no file and
//! no network.
//!
//! The exchange rates come from an [`ExchangeRateCache`], which keeps the last
//! rates the app downloaded in the data directory and says when a new download
//! is due. The app does the download; this crate never touches the network.
//!
//! Inside, a Query is tried in turn as:
//!
//! - a time-zone question (`time_zones`), parsed here with `jiff` and its bundled
//!   copy of the time-zone database;
//! - a date question (`dates`), parsed here and counted with `jiff`;
//! - a calculation (`calculation`): currencies written in any of the ways people
//!   write them read as their codes (`currencies`), then a gate that lets through
//!   only a Query with an operator, a function or a conversion, then a rewrite
//!   step that fixes what the engine reads differently from a person, then the
//!   engine, `fend-core`, behind its own module (`engine`) with a budget of work
//!   (`budget`), then one rule for writing numbers (`display`).

mod budget;
mod cache;
mod calculation;
mod currencies;
mod currency_names;
mod dates;
mod display;
mod engine;
mod gate;
mod rates;
mod rewrite;
mod source;
mod time_zones;
mod tokens;

use jiff::ZonedDateTime;

pub use crate::cache::{ExchangeRateCache, RatesRefused, EXCHANGE_RATES_URL, REFRESH_AFTER};
pub use crate::rates::ExchangeRates;

/// What an Instant Answer may depend on besides the Query itself.
#[derive(Debug, Clone)]
pub struct Context {
    /// The current date and time, in the person's own time zone.
    pub now: ZonedDateTime,
    /// The latest exchange rates, if any have been downloaded. Without them no
    /// currency is converted.
    pub exchange_rates: Option<ExchangeRates>,
    /// The region the person's computer is set to, as an ISO 3166 code such as
    /// `NP`, in any case, if known. A currency name several currencies share,
    /// such as "rupees" or "$", means the one used there; without a region, or
    /// in a region that uses none of them, it means a fixed default.
    pub region: Option<String>,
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
    /// Whether it converts money at an exchange rate more than a week older
    /// than the newest in the table, which its note then names.
    pub uses_old_rate: bool,
}

/// Returns the Instant Answer for a Query, or nothing when the Query is not a
/// calculation, a conversion, a time-zone or a date question.
///
/// Cheap enough to call on every keystroke: a calculation that would take more
/// than about 50 ms of work is given up and gets no answer. Work is the CPU time
/// the calling thread uses, so a pause that stops the thread costs no answer. A
/// Query still being typed (`12 * 3 +`) is answered by its longest complete
/// beginning.
pub fn answer(query: &str, context: &Context) -> Option<InstantAnswer> {
    time_zones::answer(query, &context.now)
        .or_else(|| dates::answer(query, context.now.date()))
        .or_else(|| {
            calculation::answer(
                query,
                context.exchange_rates.as_ref(),
                context.region.as_deref(),
            )
        })
}
