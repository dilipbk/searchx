//! Date maths counted from today: "days until 25 dec", "days since 1 jan 2026",
//! "today + 30 days", "weeks until 1 jan".

use jiff::civil::Date;
use jiff::{Span, Unit};

use crate::InstantAnswer;

/// Which way a date without a year is looked for from today.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    /// The next time it comes round, today included.
    Ahead,
    /// The last time it came round, today included.
    Behind,
    /// This year's.
    ThisYear,
}

/// The answer to a date question, or nothing when the Query is not one.
pub(crate) fn answer(query: &str, today: Date) -> Option<InstantAnswer> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    count_between(&words, today)
        .or_else(|| shift(&words, today))
        .or_else(|| ahead(&words, today))
}

/// `<date> + <n> <unit>` or `<date> - <n> <unit>`: the date that far from it.
fn shift(words: &[&str], today: Date) -> Option<InstantAnswer> {
    let [date @ .., sign, count, unit] = words else {
        return None;
    };
    let count: i64 = count.parse().ok()?;
    let count = match *sign {
        "+" => count,
        "-" | "−" => -count,
        _ => return None,
    };
    // A date without a year is this year's.
    let date = parse_date(date, today, Direction::ThisYear)?;
    moved(date, count, unit)
}

/// `<n> <unit> from <date>` and `in <n> <unit>`: the date that far ahead.
fn ahead(words: &[&str], today: Date) -> Option<InstantAnswer> {
    match words {
        ["in", count, unit] => moved(today, count.parse().ok()?, unit),
        [count, unit, "from", date @ ..] => {
            let date = match date {
                ["now"] => today,
                date => parse_date(date, today, Direction::ThisYear)?,
            };
            moved(date, count.parse().ok()?, unit)
        }
        _ => None,
    }
}

/// The date `count` of a calendar unit after `date`, written as an answer.
fn moved(date: Date, count: i64, unit: &str) -> Option<InstantAnswer> {
    let span = match unit_named(unit)? {
        Unit::Day => Span::new().try_days(count),
        Unit::Week => Span::new().try_weeks(count),
        Unit::Month => Span::new().try_months(count),
        _ => Span::new().try_years(count),
    }
    .ok()?;
    let shown = date.checked_add(span).ok()?.strftime(DATE).to_string();
    Some(InstantAnswer {
        copied: shown.clone(),
        shown,
        note: None,
        uses_old_rate: false,
    })
}

/// How a date is written: `Fri 25 Dec 2026`.
const DATE: &str = "%a %-d %b %Y";

/// `<unit> until <date>` or `<unit> since <date>`: how long from today.
fn count_between(words: &[&str], today: Date) -> Option<InstantAnswer> {
    let (unit, rest) = words.split_first()?;
    let unit = unit_named(unit)?;
    let (keyword, date) = rest.split_first()?;
    let direction = match *keyword {
        "until" | "till" | "to" => Direction::Ahead,
        "since" | "from" => Direction::Behind,
        _ => return None,
    };
    let date = parse_date(date, today, direction)?;
    let span = if direction == Direction::Behind {
        date.until((unit, today)).ok()?
    } else {
        today.until((unit, date)).ok()?
    };
    let shown = describe(span);
    Some(InstantAnswer {
        copied: shown.clone(),
        shown,
        note: Some(date.strftime(DATE).to_string()),
        uses_old_rate: false,
    })
}

/// The calendar unit a word names, in the singular or plural.
fn unit_named(word: &str) -> Option<Unit> {
    Some(match word {
        "day" | "days" => Unit::Day,
        "week" | "weeks" => Unit::Week,
        "month" | "months" => Unit::Month,
        "year" | "years" => Unit::Year,
        _ => return None,
    })
}

/// The month a word names, in full or shortened.
fn month_named(word: &str) -> Option<i8> {
    let months = [
        "january",
        "february",
        "march",
        "april",
        "may",
        "june",
        "july",
        "august",
        "september",
        "october",
        "november",
        "december",
    ];
    if word.len() < 3 {
        return None;
    }
    let word = word.strip_suffix('.').unwrap_or(word);
    let position = months.iter().position(|month| {
        month.starts_with(word) && (word.len() == 3 || word.len() == month.len() || word == "sept")
    })?;
    Some(position as i8 + 1)
}

/// A date: `today`, `tomorrow`, `yesterday`, `2026-12-25`, or a day and month
/// in either order with an optional year: `25 dec`, `dec 25`,
/// `December 25, 2027`. Without a year it is looked for in `direction`.
fn parse_date(words: &[&str], today: Date, direction: Direction) -> Option<Date> {
    let words: Vec<&str> = words.iter().map(|w| w.trim_end_matches(',')).collect();
    let day_and_month = |a: &str, b: &str| {
        let day_month = |day: &str, month: &str| Some((day_number(day)?, month_named(month)?));
        day_month(a, b).or_else(|| day_month(b, a))
    };
    match words.as_slice() {
        ["today"] => Some(today),
        ["tomorrow"] => today.tomorrow().ok(),
        ["yesterday"] => today.yesterday().ok(),
        ["christmas" | "xmas"] => recurring(12, 25, today, direction),
        // Ahead, 1 January of the next year, even on New Year's Day itself;
        // looking back, the last one.
        ["new", "year" | "years" | "year's"] => match direction {
            Direction::Behind => recurring(1, 1, today, direction),
            _ => Date::new(today.year() + 1, 1, 1).ok(),
        },
        [iso] => iso.parse().ok(),
        [a, b] => {
            let (day, month) = day_and_month(a, b)?;
            recurring(month, day, today, direction)
        }
        [a, b, year] => {
            let (day, month) = day_and_month(a, b)?;
            Date::new(year.parse().ok()?, month, day).ok()
        }
        _ => None,
    }
}

/// A day of the month: `25`, `25th`, `1st`.
fn day_number(word: &str) -> Option<i8> {
    let digits = word
        .strip_suffix("st")
        .or_else(|| word.strip_suffix("nd"))
        .or_else(|| word.strip_suffix("rd"))
        .or_else(|| word.strip_suffix("th"))
        .unwrap_or(word);
    let day: i8 = digits.parse().ok()?;
    (1..=31).contains(&day).then_some(day)
}

/// The day and month in the nearest year that puts it on the side of today
/// asked for. 29 February may be up to eight years away.
fn recurring(month: i8, day: i8, today: Date, direction: Direction) -> Option<Date> {
    let year = today.year();
    let years: Vec<i16> = match direction {
        Direction::Ahead => (year..=year + 8).collect(),
        Direction::Behind => (year - 8..=year).rev().collect(),
        Direction::ThisYear => vec![year],
    };
    years
        .into_iter()
        .filter_map(|year| Date::new(year, month, day).ok())
        .find(|&date| match direction {
            Direction::Ahead => date >= today,
            Direction::Behind => date <= today,
            Direction::ThisYear => true,
        })
}

/// A span in words: `23 days`, `1 day`, `4 weeks, 2 days`, and `-342 days` for
/// a span that runs backwards.
fn describe(span: Span) -> String {
    let sign = if span.is_negative() { "-" } else { "" };
    let span = span.abs();
    let parts: Vec<String> = [
        (i64::from(span.get_years()), "year"),
        (i64::from(span.get_months()), "month"),
        (i64::from(span.get_weeks()), "week"),
        (i64::from(span.get_days()), "day"),
    ]
    .into_iter()
    .filter(|&(count, _)| count != 0)
    .map(|(count, unit)| format!("{count} {unit}{}", if count == 1 { "" } else { "s" }))
    .collect();
    if parts.is_empty() {
        "0 days".to_string()
    } else {
        format!("{sign}{}", parts.join(", "))
    }
}
