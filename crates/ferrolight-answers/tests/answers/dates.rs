//! Date maths, counted from the context's "now": Wednesday 2 December 2026.

use ferrolight_answers::{answer, Context};

use crate::support::{ask, at, shown};

#[test]
fn counts_the_days_until_a_date() {
    // 2 December to 25 December 2026.
    let answer = ask("days until 25 dec").unwrap();
    assert_eq!(answer.shown, "23 days");
    assert_eq!(answer.copied, "23 days");
    assert_eq!(answer.note.as_deref(), Some("Fri 25 Dec 2026"));
}

#[test]
fn counts_until_the_next_time_round_once_the_date_has_passed_this_year() {
    let boxing_day = Context {
        now: at("2026-12-26T09:00:00+05:45[Asia/Kathmandu]"),
        ..crate::support::context()
    };
    let answer = answer("days until 25 dec", &boxing_day).unwrap();
    // 26 December 2026 to 25 December 2027: 2027 is not a leap year.
    assert_eq!(answer.shown, "364 days");
    assert_eq!(answer.note.as_deref(), Some("Sat 25 Dec 2027"));
}

#[test]
fn counts_the_days_since_a_date() {
    // 31 + 28 + 31 + 30 + 31 + 30 + 31 + 31 + 30 + 31 + 30 days to 1 December,
    // then one more.
    let answer = ask("days since 1 jan 2026").unwrap();
    assert_eq!(answer.shown, "335 days");
    assert_eq!(answer.note.as_deref(), Some("Thu 1 Jan 2026"));
    // Without a year, the last 25 December: 2025, 365 − 23 days ago.
    assert_eq!(shown("days since 25 dec").as_deref(), Some("342 days"));
}

#[test]
fn counts_in_weeks_months_or_years_with_the_days_left_over() {
    // 2 December 2026 to 1 January 2027 is 30 days.
    assert_eq!(
        shown("weeks until 1 jan").as_deref(),
        Some("4 weeks, 2 days")
    );
    assert_eq!(
        shown("months until 25 dec 2027").as_deref(),
        Some("12 months, 23 days")
    );
    assert_eq!(
        shown("years since 1 jan 2000").as_deref(),
        Some("26 years, 11 months, 1 day")
    );
}

#[test]
fn counts_until_the_next_29_february() {
    // 2028 is the next leap year. 30 days to 1 January 2027, 365 days of 2027,
    // then 31 + 28 days to 29 February 2028.
    let answer = ask("days until 29 feb").unwrap();
    assert_eq!(answer.shown, "454 days");
    assert_eq!(answer.note.as_deref(), Some("Tue 29 Feb 2028"));
}

#[test]
fn counts_until_a_date_already_past_as_a_negative_span() {
    // 25 December 2025 was 342 days before 2 December 2026.
    assert_eq!(
        shown("days until 25 dec 2025").as_deref(),
        Some("-342 days")
    );
}

#[test]
fn gives_no_answer_for_what_is_not_a_date_question() {
    for query in [
        "days until 31 feb",
        "days until someday",
        "today",
        "today + 30",
        "days",
        "days until",
        "30 days",
    ] {
        assert_eq!(shown(query), None, "for {query:?}");
    }
}

#[test]
fn adds_to_and_subtracts_from_a_date() {
    // 2 December + 29 days is 31 December; one more is 1 January 2027.
    let answer = ask("today + 30 days").unwrap();
    assert_eq!(answer.shown, "Fri 1 Jan 2027");
    assert_eq!(answer.copied, "Fri 1 Jan 2027");
    for (query, expected) in [
        ("today - 1 week", "Wed 25 Nov 2026"),
        ("tomorrow + 1 month", "Sun 3 Jan 2027"),
        // 25 December this year, then fourteen days on.
        ("25 dec + 2 weeks", "Fri 8 Jan 2027"),
        // 2028 is a leap year.
        ("1 mar 2028 - 1 day", "Tue 29 Feb 2028"),
    ] {
        assert_eq!(shown(query).as_deref(), Some(expected), "for {query:?}");
    }
}

#[test]
fn counts_the_days_until_christmas_and_new_year() {
    let answer = ask("days until christmas").unwrap();
    assert_eq!(answer.shown, "23 days");
    assert_eq!(answer.note.as_deref(), Some("Fri 25 Dec 2026"));
    // New Year is 1 January of the next year: 30 days from 2 December.
    let answer = ask("days until new year").unwrap();
    assert_eq!(answer.shown, "30 days");
    assert_eq!(answer.note.as_deref(), Some("Fri 1 Jan 2027"));
    // Looking back, the last New Year: 1 January 2026, 335 days before.
    assert_eq!(shown("days since new year").as_deref(), Some("335 days"));
}

#[test]
fn gives_the_date_a_span_from_now() {
    // 2 December + 30 days is 1 January 2027, as for "today + 30 days".
    for query in ["30 days from today", "30 days from now", "in 30 days"] {
        assert_eq!(
            shown(query).as_deref(),
            Some("Fri 1 Jan 2027"),
            "for {query:?}"
        );
    }
    assert_eq!(
        shown("2 weeks from tomorrow").as_deref(),
        Some("Thu 17 Dec 2026")
    );
    assert_eq!(shown("in 1 week").as_deref(), Some("Wed 9 Dec 2026"));
}

#[test]
fn reads_dates_written_several_ways() {
    for query in [
        "days until dec 25",
        "days until 25th december",
        "days until December 25, 2026",
        "days till 25 Dec",
        "days until 2026-12-25",
    ] {
        assert_eq!(shown(query).as_deref(), Some("23 days"), "for {query:?}");
    }
    assert_eq!(shown("days until 2 dec").as_deref(), Some("0 days"));
    assert_eq!(shown("days until tomorrow").as_deref(), Some("1 day"));
}
