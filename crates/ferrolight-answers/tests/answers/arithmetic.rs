use crate::support::shown;

#[test]
fn multiplies_two_numbers() {
    assert_eq!(shown("12 * 3").as_deref(), Some("36"));
}
