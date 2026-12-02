//! One rule for writing numbers: at most 10 significant digits, no trailing zeros,
//! no "approx." prefix; the shown text groups thousands with commas and the copied
//! text does not.

use crate::support::{ask, shown};

#[test]
fn shows_thousands_grouped_and_copies_them_plain() {
    let answer = ask("1234567 * 2").unwrap();
    assert_eq!(answer.shown, "2,469,134");
    assert_eq!(answer.copied, "2469134");
}

#[test]
fn writes_negative_numbers_with_a_minus_sign() {
    let answer = ask("-1234567 * 2").unwrap();
    assert_eq!(answer.shown, "-2,469,134");
    assert_eq!(answer.copied, "-2469134");
}

#[test]
fn drops_trailing_zeros() {
    assert_eq!(shown("1.50 + 1").as_deref(), Some("2.5"));
    assert_eq!(shown("2.000 * 3").as_deref(), Some("6"));
}

#[test]
fn rounds_to_ten_significant_digits_carrying_into_the_next_digit() {
    // 0.99999999999 has eleven nines; to ten significant digits it is 1.
    assert_eq!(shown("0.99999999999 * 1").as_deref(), Some("1"));
    // 123456.78915 rounds half up at the tenth digit.
    assert_eq!(shown("123456.78915 * 1").as_deref(), Some("123,456.7892"));
}

#[test]
fn writes_exact_numbers_up_to_a_quadrillion_in_full() {
    let answer = ask("1 TB in bytes").unwrap();
    assert_eq!(answer.shown, "1,000,000,000,000 bytes");
    assert_eq!(answer.copied, "1000000000000 bytes");
    assert_eq!(shown("1/8000").as_deref(), Some("0.000125"));
}

#[test]
fn writes_numbers_it_cannot_show_in_full_in_scientific_notation() {
    for (query, expected) in [
        // 2^40 = 1,099,511,627,776: thirteen digits, more than ten are significant.
        ("2^40", "1.099511628e12"),
        // 2^100 = 1,267,650,600,228,229,401,496,703,205,376.
        ("2^100", "1.2676506e30"),
        // A quadrillion and up.
        ("10^20", "1e20"),
        // Below a millionth: 0.001 / 1609.344 = 6.2137119223…e-7.
        ("1 mm to miles", "6.213711922e-7 miles"),
        ("1/3000000", "3.333333333e-7"),
    ] {
        let answer = ask(query).unwrap();
        assert_eq!(answer.shown, expected, "for {query:?}");
        assert_eq!(answer.copied, expected, "for {query:?}");
    }
}

#[test]
fn gives_no_answer_where_there_is_no_finite_real_number() {
    for query in [
        "1/0",
        "0/0",
        "5 mod 0",
        "ln(0)",
        "tan(pi/2)",
        "0^0",
        "sqrt(-1)",
    ] {
        assert_eq!(shown(query), None, "for {query:?}");
    }
}
