//! Queries that are not calculations get no Instant Answer, even where the engine
//! alone would evaluate them. An Instant Answer needs an operator, a function, a
//! unit or a conversion, and must not merely repeat the Query.

use crate::support::ask;

fn assert_not_answered(queries: &[&str]) {
    for query in queries {
        assert_eq!(ask(query), None, "{query:?} should not be answered");
    }
}

#[test]
fn a_bare_number_is_not_answered() {
    assert_not_answered(&["42", "1,000", "3.5", "-7", "1e5", "0xff"]);
}

#[test]
fn a_bare_constant_is_not_answered() {
    assert_not_answered(&["pi", "e", "tau", "π"]);
}

#[test]
fn version_numbers_are_not_answered() {
    assert_not_answered(&[
        "1.2.3",
        "v2.0",
        "macOS 14.5",
        "Python 3.12",
        "node v20.11.1",
    ]);
}

#[test]
fn ip_addresses_are_not_answered() {
    assert_not_answered(&["192.168.1.1", "10.0.0.1", "127.0.0.1:8080", "::1"]);
}

#[test]
fn phone_numbers_are_not_answered() {
    assert_not_answered(&[
        "+977 98 1234 5678",
        "+977-98-12345678",
        "+1 (555) 123-4567",
        "(555) 123-4567",
        "555-1234",
        "555-123-4567",
    ]);
}

#[test]
fn file_names_are_not_answered() {
    assert_not_answered(&[
        "report.pdf",
        "IMG_4821.jpeg",
        "2024-report.pdf",
        "notes-2.txt",
        "backup 2026-12-02.zip",
        "file(1).txt",
    ]);
}

#[test]
fn names_with_digits_are_not_answered() {
    assert_not_answered(&[
        "1password",
        "3d",
        "4k",
        "iPhone 15",
        "Office 365",
        "Windows 11",
        "7-Zip",
        "mp3",
        "C++",
        "covid-19",
    ]);
}

#[test]
fn ordinary_words_are_not_answered() {
    assert_not_answered(&[
        "hello world",
        "safari",
        "back to the future",
        "time to go",
        "day to day",
        "one to one",
        "speed of light",
        "light year in km",
        "a to b",
        "abs min",
        "log in",
        "round trip",
        "ασδφ",
        "क्षमा",
        "",
        "   ",
    ]);
}

/// A wrong answer is worse than none: the engine would read the `r` in `pi r^2`
/// as roentgen.
#[test]
fn a_lone_letter_typed_as_a_variable_is_not_answered() {
    assert_not_answered(&["pi r^2", "x^2 + 2x", "a + b", "2r", "3 * y", "2i + 1"]);
}

#[test]
fn an_answer_that_merely_repeats_the_query_is_not_given() {
    assert_not_answered(&[
        "5 km to km",
        "255 in decimal",
        "0xff to hex",
        "100 °C to °C",
        "(42)",
        "+42",
    ]);
}

#[test]
fn bare_dates_are_not_answered() {
    assert_not_answered(&[
        "2026-12-02",
        "12/02/2026",
        "02.12.2026",
        "2/12/26",
        "2026-12",
        "2026-1",
        "12-2025",
    ]);
}
