use crate::support::shown;

fn assert_shown(cases: &[(&str, &str)]) {
    for (query, expected) in cases {
        assert_eq!(shown(query).as_deref(), Some(*expected), "for {query:?}");
    }
}

#[test]
fn multiplies_two_numbers() {
    assert_eq!(shown("12 * 3").as_deref(), Some("36"));
}

#[test]
fn applies_a_function() {
    assert_eq!(shown("sqrt(16)").as_deref(), Some("4"));
}

#[test]
fn uses_a_constant_inside_an_expression() {
    // 2π = 6.28318530717958…
    assert_eq!(shown("2 * pi").as_deref(), Some("6.28"));
}

#[test]
fn applies_each_operator() {
    assert_shown(&[
        ("1 + 2", "3"),
        ("10 - 4", "6"),
        ("7 / 2", "3.5"),
        ("3 × 4", "12"),
        ("12 ÷ 4", "3"),
        ("3 − 1", "2"),
        ("2^10", "1,024"),
        ("2 ** 3", "8"),
        ("5!", "120"),
        ("10 mod 3", "1"),
    ]);
}

#[test]
fn reads_x_between_numbers_as_times() {
    assert_shown(&[
        ("3 x 4", "12"),
        ("3x4", "12"),
        ("3 × 4", "12"),
        ("2.5 x 4", "10"),
        ("2 x 3 x 4", "24"),
    ]);
}

#[test]
fn follows_precedence_and_parentheses() {
    assert_shown(&[
        ("2 + 3 * 4", "14"),
        ("(2 + 3) * 4", "20"),
        ("(2 + 3) * (4 - 1) / 5", "3"),
        ("2 * (3 + (4 - 1))^2", "72"),
        ("-2^2", "-4"),
        ("1.5^2 * 4", "9"),
    ]);
}

#[test]
fn applies_functions_with_and_without_parentheses() {
    assert_shown(&[
        ("sqrt 16", "4"),
        ("cbrt(27)", "3"),
        ("abs(-5)", "5"),
        ("log(1000)", "3"),
        ("ln(e^2)", "2"),
        ("cos(0)", "1"),
        ("sin(pi/6)", "0.5"),
        ("floor(2.7) + ceil(2.1)", "5"),
    ]);
}

#[test]
fn raises_a_function_call_to_a_power_after_applying_it() {
    // sin(π/4) = √2/2, and (√2/2)² = 1/2. Read as sin((π/4)²) it would be 0.578…
    assert_eq!(shown("sin(pi/4)^2").as_deref(), Some("0.5"));
}

#[test]
fn applies_a_function_to_an_angle_written_without_brackets() {
    // sin 30° = 1/2; read as (sin 30)° it would be −0.988…°.
    assert_eq!(shown("sin 30°").as_deref(), Some("0.5"));
    assert_eq!(shown("cos 60 degrees").as_deref(), Some("0.5"));
    assert_eq!(shown("sin(30°) + 1").as_deref(), Some("1.5"));
}

#[test]
fn writes_repeating_decimals_to_two_decimal_places() {
    assert_shown(&[
        // 1/7 = 0.142857…
        ("1/7", "0.14"),
        // 2/3 = 0.666…, rounded up.
        ("2/3", "0.67"),
        ("0.1 + 0.2", "0.3"),
    ]);
}
