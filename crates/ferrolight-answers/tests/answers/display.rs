//! One rule for writing numbers: at most 10 significant digits, no trailing zeros,
//! no "approx." prefix; the shown text groups thousands with commas and the copied
//! text does not.

use crate::support::ask;

#[test]
fn shows_thousands_grouped_and_copies_them_plain() {
    let answer = ask("1234567 * 2").unwrap();
    assert_eq!(answer.shown, "2,469,134");
    assert_eq!(answer.copied, "2469134");
}
