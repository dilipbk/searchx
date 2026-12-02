//! What every specification needs: a fixed "now" and short ways to ask.

use ferrolight_answers::{answer, Context, InstantAnswer};
use jiff::ZonedDateTime;

/// A zoned date-time written the way jiff prints one, such as
/// `2026-12-02T10:00:00+05:45[Asia/Kathmandu]`.
pub fn at(moment: &str) -> ZonedDateTime {
    moment.parse().expect("a valid zoned date-time")
}

/// Wednesday 2 December 2026, 10:00 in Kathmandu.
pub fn context() -> Context {
    Context {
        now: at("2026-12-02T10:00:00+05:45[Asia/Kathmandu]"),
    }
}

/// The whole Instant Answer for a Query on the usual day.
pub fn ask(query: &str) -> Option<InstantAnswer> {
    answer(query, &context())
}

/// The text shown for a Query on the usual day.
pub fn shown(query: &str) -> Option<String> {
    ask(query).map(|answer| answer.shown)
}
