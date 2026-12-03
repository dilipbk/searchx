//! While a Query is being typed it is often incomplete. Rather than nothing, the
//! answer is that of its longest complete beginning, so the app never has to
//! remember the last answer.

use crate::support::shown;

#[test]
fn answers_the_complete_part_before_a_trailing_operator() {
    assert_eq!(shown("12 * 3 +").as_deref(), Some("36"));
}

#[test]
fn closes_brackets_left_open() {
    assert_eq!(shown("(4 + 5").as_deref(), Some("9"));
    assert_eq!(shown("sqrt(16").as_deref(), Some("4"));
    // 2 × (3), the + still waiting for its operand.
    assert_eq!(shown("2 * (3 + ").as_deref(), Some("6"));
}

#[test]
fn answers_the_complete_part_before_a_half_typed_conversion_or_function() {
    // 100 + 10% = 110, the final + still waiting.
    assert_eq!(shown("100 + 10% +").as_deref(), Some("110"));
    assert_eq!(shown("2 * 3 to").as_deref(), Some("6"));
    assert_eq!(shown("2 * 3 + sqrt").as_deref(), Some("6"));
    // An x typed after a number, before the number it multiplies by.
    assert_eq!(shown("12 * 3 x").as_deref(), Some("36"));
}

#[test]
fn gives_no_answer_when_the_complete_part_would_only_repeat_the_query() {
    for query in ["12 *", "12 * (", "5 +", "5 km to", "2 + sqrt", "(", "*"] {
        assert_eq!(shown(query), None, "for {query:?}");
    }
}
