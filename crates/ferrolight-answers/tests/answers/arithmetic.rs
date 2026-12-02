use crate::support::shown;

#[test]
fn multiplies_two_numbers() {
    assert_eq!(shown("12 * 3").as_deref(), Some("36"));
}

#[test]
fn uses_a_constant_inside_an_expression() {
    // 2π = 6.28318530717958…
    assert_eq!(shown("2 * pi").as_deref(), Some("6.283185307"));
}
