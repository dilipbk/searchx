//! Times in other zones. Places are the cities of the time-zone database, a few
//! common names and abbreviations; "now" comes only from the context.

use ferrolight_answers::{answer, Context};

use crate::support::{ask, at, shown};

// The usual "now" is Wednesday 2 December 2026, 10:00 in Kathmandu (UTC+5:45),
// which is 04:15 UTC.

#[test]
fn tells_the_current_time_in_a_city() {
    // 04:15 UTC is 13:15 in Tokyo (UTC+9).
    assert_eq!(shown("time in Tokyo").as_deref(), Some("1:15 PM"));
    // London is on GMT in December.
    assert_eq!(shown("now in London").as_deref(), Some("4:15 AM"));
}

#[test]
fn says_which_day_when_it_is_another_day_there() {
    // 04:15 UTC is 23:15 the day before in New York (UTC-5 in December).
    assert_eq!(
        shown("time in new york").as_deref(),
        Some("11:15 PM, Tue 1 Dec")
    );
}

#[test]
fn converts_a_time_from_the_current_zone() {
    // 09:30 in Kathmandu is 03:45 UTC, which is 22:45 the day before in New York.
    assert_eq!(
        shown("9:30 am in New York").as_deref(),
        Some("10:45 PM, Tue 1 Dec")
    );
}

#[test]
fn converts_a_time_in_a_zone_named_by_its_abbreviation() {
    // It is 20:15 on 1 December in Los Angeles (UTC-8). 3pm there that day is
    // 23:00 UTC, which is 04:45 on 2 December in Kathmandu.
    assert_eq!(
        shown("3pm PST in Kathmandu").as_deref(),
        Some("4:45 AM, Wed 2 Dec")
    );
}

#[test]
fn reads_an_abbreviation_as_its_region_whatever_the_season() {
    // In July, Los Angeles is on daylight time (UTC-7), so "3pm PST" means 3pm
    // Pacific time: 22:00 UTC on 14 July, 03:45 on 15 July in Kathmandu.
    let july = Context {
        now: at("2026-07-15T10:00:00+05:45[Asia/Kathmandu]"),
        ..crate::support::context()
    };
    let answer = answer("3pm PST in Kathmandu", &july).unwrap();
    assert_eq!(answer.shown, "3:45 AM, Wed 15 Jul");
}

#[test]
fn reads_minutes_after_a_dot_when_am_or_pm_follows() {
    // 15:30 in Kathmandu is 09:45 UTC, which is 18:45 in Tokyo.
    assert_eq!(shown("3.30pm in Tokyo").as_deref(), Some("6:45 PM"));
}

#[test]
fn answers_a_24_hour_time_in_24_hours() {
    // 15:00 in Kathmandu is 09:15 UTC, which is 18:15 in Tokyo.
    assert_eq!(shown("15:00 in Tokyo").as_deref(), Some("18:15"));
}

#[test]
fn converts_between_two_named_places() {
    // Noon on 2 December in London (UTC+0) is 21:00 in Tokyo.
    assert_eq!(shown("noon London to Tokyo").as_deref(), Some("9:00 PM"));
    // 15:00 in Kathmandu is 09:15 UTC; India is UTC+5:30, so 14:45.
    assert_eq!(shown("3pm in IST").as_deref(), Some("2:45 PM"));
}

#[test]
fn knows_places_by_their_zone_name_or_a_common_name() {
    for (query, expected) in [
        // Underscores in America/Sao_Paulo read as spaces; it is UTC-3.
        ("time in sao paulo", "1:15 AM"),
        // Common names that are not zone names.
        ("time in San Francisco", "8:15 PM, Tue 1 Dec"),
        ("time in india", "9:45 AM"),
        ("time in NYC", "11:15 PM, Tue 1 Dec"),
        ("time in LA", "8:15 PM, Tue 1 Dec"),
        ("time in Kathmandu", "10:00 AM"),
        ("time in UTC", "4:15 AM"),
    ] {
        assert_eq!(shown(query).as_deref(), Some(expected), "for {query:?}");
    }
}

#[test]
fn gives_no_answer_for_an_unknown_place_or_a_time_that_is_not_one() {
    for query in [
        "time in nowhere",
        "time in a bottle",
        "3 in london",
        "13pm in london",
        "25:00 in tokyo",
        "3pm in",
        "time in gmt+5",
    ] {
        assert_eq!(shown(query), None, "for {query:?}");
    }
}

#[test]
fn notes_the_zone_and_its_offset() {
    let answer = ask("time in Tokyo").unwrap();
    assert_eq!(answer.note.as_deref(), Some("Asia/Tokyo, UTC+9"));
    let answer = ask("time in New York").unwrap();
    assert_eq!(answer.note.as_deref(), Some("America/New_York, UTC-5"));
}
