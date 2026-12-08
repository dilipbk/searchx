//! Times in other zones: "time in Tokyo", "3pm PST in Kathmandu",
//! "9:30 am in New York".
//!
//! Places are the cities of the time-zone database (the last part of
//! `Asia/Kathmandu`, underscores read as spaces), plus a short list of common
//! names and abbreviations. The database is the copy bundled into the binary,
//! so answers never read the system's files and are the same everywhere.

use std::collections::HashMap;
use std::sync::OnceLock;

use jiff::civil::Time;
use jiff::tz::{TimeZone, TimeZoneDatabase};
use jiff::ZonedDateTime;

use crate::InstantAnswer;

/// The bundled time-zone database.
fn database() -> &'static TimeZoneDatabase {
    static DATABASE: OnceLock<TimeZoneDatabase> = OnceLock::new();
    DATABASE.get_or_init(TimeZoneDatabase::bundled)
}

/// Abbreviations, each standing for its region's zone all year round: "PST"
/// means Pacific time, so 3pm PST in July is 3pm Pacific daylight time. Where an
/// abbreviation is used for more than one region, the choice is written beside
/// it. These come before the database's own names, whose `EST` or `MST` are
/// fixed offsets.
const ABBREVIATIONS: &[(&str, &str)] = &[
    ("pst", "America/Los_Angeles"),
    ("pdt", "America/Los_Angeles"),
    ("pt", "America/Los_Angeles"),
    ("mst", "America/Denver"),
    ("mdt", "America/Denver"),
    ("mt", "America/Denver"),
    // Also China Standard Time; read as US Central.
    ("cst", "America/Chicago"),
    ("cdt", "America/Chicago"),
    ("ct", "America/Chicago"),
    ("est", "America/New_York"),
    ("edt", "America/New_York"),
    ("et", "America/New_York"),
    ("akst", "America/Anchorage"),
    ("akdt", "America/Anchorage"),
    ("hst", "Pacific/Honolulu"),
    // Greenwich Mean Time is UTC, not UK time: London in summer is BST.
    ("gmt", "UTC"),
    ("utc", "UTC"),
    ("bst", "Europe/London"),
    ("wet", "Europe/Lisbon"),
    ("west", "Europe/Lisbon"),
    ("cet", "Europe/Berlin"),
    ("cest", "Europe/Berlin"),
    ("eet", "Europe/Athens"),
    ("eest", "Europe/Athens"),
    ("msk", "Europe/Moscow"),
    // Also Irish and Israel Standard Time; read as India.
    ("ist", "Asia/Kolkata"),
    ("npt", "Asia/Kathmandu"),
    ("pkt", "Asia/Karachi"),
    ("sgt", "Asia/Singapore"),
    ("hkt", "Asia/Hong_Kong"),
    ("jst", "Asia/Tokyo"),
    ("kst", "Asia/Seoul"),
    ("awst", "Australia/Perth"),
    ("acst", "Australia/Adelaide"),
    ("acdt", "Australia/Adelaide"),
    ("aest", "Australia/Sydney"),
    ("aedt", "Australia/Sydney"),
    ("nzst", "Pacific/Auckland"),
    ("nzdt", "Pacific/Auckland"),
];

/// Common names for places that are not the name of a zone in the database.
const COMMON_NAMES: &[(&str, &str)] = &[
    ("san francisco", "America/Los_Angeles"),
    ("sf", "America/Los_Angeles"),
    ("la", "America/Los_Angeles"),
    ("seattle", "America/Los_Angeles"),
    ("las vegas", "America/Los_Angeles"),
    ("dallas", "America/Chicago"),
    ("houston", "America/Chicago"),
    ("nyc", "America/New_York"),
    ("washington", "America/New_York"),
    ("dc", "America/New_York"),
    ("boston", "America/New_York"),
    ("miami", "America/New_York"),
    ("atlanta", "America/New_York"),
    ("delhi", "Asia/Kolkata"),
    ("new delhi", "Asia/Kolkata"),
    ("mumbai", "Asia/Kolkata"),
    ("bombay", "Asia/Kolkata"),
    ("bangalore", "Asia/Kolkata"),
    ("bengaluru", "Asia/Kolkata"),
    ("chennai", "Asia/Kolkata"),
    ("pokhara", "Asia/Kathmandu"),
    ("beijing", "Asia/Shanghai"),
    ("osaka", "Asia/Tokyo"),
    ("abu dhabi", "Asia/Dubai"),
    ("munich", "Europe/Berlin"),
    ("barcelona", "Europe/Madrid"),
    ("milan", "Europe/Rome"),
    ("geneva", "Europe/Zurich"),
    ("nepal", "Asia/Kathmandu"),
    ("india", "Asia/Kolkata"),
    ("china", "Asia/Shanghai"),
    ("japan", "Asia/Tokyo"),
    ("korea", "Asia/Seoul"),
    ("south korea", "Asia/Seoul"),
    ("uk", "Europe/London"),
    ("england", "Europe/London"),
    ("britain", "Europe/London"),
    ("germany", "Europe/Berlin"),
    ("france", "Europe/Paris"),
    ("spain", "Europe/Madrid"),
    ("italy", "Europe/Rome"),
    ("uae", "Asia/Dubai"),
    ("new zealand", "Pacific/Auckland"),
];

/// Every place name a person may type, lower case, with the zone it is in.
fn places() -> &'static HashMap<String, String> {
    static PLACES: OnceLock<HashMap<String, String>> = OnceLock::new();
    PLACES.get_or_init(|| {
        let mut places: HashMap<String, String> = ABBREVIATIONS
            .iter()
            .chain(COMMON_NAMES)
            .map(|&(place, zone)| (place.to_string(), zone.to_string()))
            .collect();
        for name in database().available() {
            let name = name.as_str();
            let city = name.rsplit('/').next().unwrap_or(name);
            // `Etc/GMT+5` is five hours behind UTC, the reverse of how it reads,
            // and names such as `EST5EDT` or `Factory` are not places.
            if name.starts_with("Etc/")
                || name == "Factory"
                || city.contains(|c: char| c.is_ascii_digit() || c == '+')
            {
                continue;
            }
            places
                .entry(city.replace('_', " ").to_lowercase())
                .or_insert_with(|| name.to_string());
        }
        places
    })
}

/// The zone a place is in, for a place written in any case.
fn zone(place: &str) -> Option<TimeZone> {
    let name = places().get(&place.to_lowercase())?;
    database().get(name).ok()
}

/// Ways of asking for the current time somewhere, each followed by the place.
const CURRENT_TIME: &[&str] = &["time in", "now in", "current time in", "what time is it in"];

/// How a person wrote a time, and so how the answer writes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Clock {
    /// `3pm`, `9:30 am`, `noon`.
    TwelveHour,
    /// `15:00`.
    TwentyFourHour,
}

/// The answer to a time-zone question, or nothing when the Query is not one.
pub(crate) fn answer(query: &str, now: &ZonedDateTime) -> Option<InstantAnswer> {
    let query = query
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    if let Some(place) = CURRENT_TIME.iter().find_map(|asking| {
        query
            .strip_prefix(asking)
            .and_then(|rest| rest.strip_prefix(' '))
    }) {
        let there = now.with_time_zone(zone(place)?);
        return Some(time_there(&there, now, Clock::TwelveHour));
    }
    convert_time(&query, now)
}

/// `<time> [<place>] in <place>`: a time today in one place, or here, as a time
/// in another.
fn convert_time(query: &str, now: &ZonedDateTime) -> Option<InstantAnswer> {
    let (time, clock, rest) = parse_time(query)?;
    let words: Vec<&str> = rest.split(' ').filter(|w| !w.is_empty()).collect();
    let conversion = words.iter().position(|w| matches!(*w, "in" | "to"))?;
    let (source, target) = (&words[..conversion], &words[conversion + 1..]);
    let source = match source {
        [] => now.time_zone().clone(),
        words => zone(&words.join(" "))?,
    };
    let target = zone(&target.join(" "))?;
    let today_there = now.with_time_zone(source.clone()).date();
    let at = today_there
        .to_datetime(time)
        .to_zoned_datetime(source)
        .ok()?;
    Some(time_there(&at.with_time_zone(target), &at, clock))
}

/// A time at the start of `text`, with what follows it. Only a time written as
/// one is read: with minutes (`9:30`, `15:00`) or with am or pm (`3pm`, `3 pm`,
/// `3.30pm`), or `noon` or `midnight`; a bare `3` or `3.30` is not a time.
fn parse_time(text: &str) -> Option<(Time, Clock, &str)> {
    if let Some(rest) = text.strip_prefix("noon") {
        return Some((Time::constant(12, 0, 0, 0), Clock::TwelveHour, rest));
    }
    if let Some(rest) = text.strip_prefix("midnight") {
        return Some((Time::constant(0, 0, 0, 0), Clock::TwelveHour, rest));
    }
    let digits = text.bytes().take_while(u8::is_ascii_digit).count();
    if !(1..=2).contains(&digits) {
        return None;
    }
    let hour: i8 = text[..digits].parse().ok()?;
    let mut rest = &text[digits..];
    let mut minute: i8 = 0;
    let colon = rest.starts_with(':');
    let has_minutes = colon || rest.starts_with('.');
    if has_minutes {
        let minutes = rest.get(1..3)?;
        if !minutes.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        minute = minutes.parse().ok()?;
        rest = &rest[3..];
    }
    let after_space = rest.trim_start();
    let meridiem = ["am", "a.m.", "pm", "p.m."].iter().find(|m| {
        after_space.starts_with(*m)
            && after_space[m.len()..]
                .chars()
                .next()
                .is_none_or(|c| c == ' ')
    });
    let (hour, clock) = match meridiem {
        Some(m) => {
            if !(1..=12).contains(&hour) {
                return None;
            }
            rest = &after_space[m.len()..];
            let afternoon = m.starts_with('p');
            (
                hour % 12 + if afternoon { 12 } else { 0 },
                Clock::TwelveHour,
            )
        }
        // `15.30` alone is a number, not a time.
        None if colon => (hour, Clock::TwentyFourHour),
        None => return None,
    };
    if !rest.is_empty() && !rest.starts_with(' ') {
        return None;
    }
    let time = Time::new(hour, minute, 0, 0).ok()?;
    Some((time, clock, rest))
}

/// The time at a moment in another zone, saying which day it is there when
/// that is not the day at `here`.
fn time_there(there: &ZonedDateTime, here: &ZonedDateTime, clock: Clock) -> InstantAnswer {
    let format = match clock {
        Clock::TwelveHour => "%-I:%M %p",
        Clock::TwentyFourHour => "%H:%M",
    };
    let mut shown = there.strftime(format).to_string();
    if there.date() != here.date() {
        shown.push_str(&there.strftime(", %a %-d %b").to_string());
    }
    InstantAnswer {
        copied: shown.clone(),
        shown,
        note: Some(zone_note(there)),
        uses_old_rate: false,
    }
}

/// The zone of a moment and its offset from UTC then, as `Asia/Kathmandu, UTC+5:45`.
fn zone_note(moment: &ZonedDateTime) -> String {
    let seconds = moment.offset().seconds();
    let sign = if seconds < 0 { '-' } else { '+' };
    let minutes = seconds.unsigned_abs() / 60;
    let offset = match minutes % 60 {
        0 => format!("UTC{sign}{}", minutes / 60),
        rest => format!("UTC{sign}{}:{rest:02}", minutes / 60),
    };
    match moment.time_zone().iana_name() {
        Some(name) => format!("{name}, {offset}"),
        None => offset,
    }
}
