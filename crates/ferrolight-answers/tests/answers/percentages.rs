//! Percentages read the way a person means them: a percentage added to or
//! subtracted from a value applies to that value.

use crate::support::shown;

#[test]
fn takes_a_percentage_of_a_value() {
    // 15% of 80 = 0.15 × 80.
    assert_eq!(shown("15% of 80").as_deref(), Some("12"));
}

#[test]
fn reads_the_word_percent_as_a_percent_sign() {
    // 15% of 80 = 0.15 × 80.
    assert_eq!(shown("15 percent of 80").as_deref(), Some("12"));
    assert_eq!(shown("20 Percent of 50").as_deref(), Some("10"));
}

#[test]
fn adds_a_percentage_of_the_value_on_its_left() {
    // 120 + 15% of 120 = 120 + 18.
    assert_eq!(shown("120 + 15%").as_deref(), Some("138"));
}

#[test]
fn subtracts_a_percentage_of_the_value_on_its_left() {
    // 120 − 15% of 120 = 120 − 18.
    assert_eq!(shown("120 - 15%").as_deref(), Some("102"));
}

#[test]
fn applies_each_percentage_to_everything_before_it_in_its_brackets() {
    // 100 + 10% = 110, then 110 + 10% = 121.
    assert_eq!(shown("100 + 10% + 10%").as_deref(), Some("121"));
    // 50 + 10% = 55 inside the brackets, then 2 × 55.
    assert_eq!(shown("2 * (50 + 10%)").as_deref(), Some("110"));
    // 10 × 3 = 30, then 30 + 15% of 30 = 34.5.
    assert_eq!(shown("10 * 3 + 15%").as_deref(), Some("34.5"));
}

#[test]
fn multiplies_by_a_percentage_as_a_fraction() {
    // 200 × 0.15.
    assert_eq!(shown("200 * 15%").as_deref(), Some("30"));
}
