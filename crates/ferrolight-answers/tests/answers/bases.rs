//! Number bases: hexadecimal, binary and octal, with the prefix that names them.

use crate::support::shown;

#[test]
fn converts_a_number_to_hexadecimal() {
    // 255 = 15 × 16 + 15.
    assert_eq!(shown("255 to hex").as_deref(), Some("0xff"));
}

#[test]
fn converts_a_number_in_another_base_to_decimal() {
    assert_eq!(shown("0xff in decimal").as_deref(), Some("255"));
}

#[test]
fn calculates_with_numbers_in_other_bases_in_decimal_unless_asked() {
    // 0b1010 is ten.
    assert_eq!(shown("0b1010 + 1").as_deref(), Some("11"));
    assert_eq!(shown("0xff + 1").as_deref(), Some("256"));
    assert_eq!(shown("0xff + 1 to hex").as_deref(), Some("0x100"));
}

#[test]
fn converts_to_binary_and_octal() {
    assert_eq!(shown("255 in binary").as_deref(), Some("0b11111111"));
    // 64 = 1 × 8².
    assert_eq!(shown("64 to octal").as_deref(), Some("0o100"));
}

#[test]
fn converts_whole_numbers_to_other_bases_without_losing_their_last_digits() {
    // 65535 = 2¹⁶ − 1: sixteen ones in binary.
    assert_eq!(
        shown("65535 in binary").as_deref(),
        Some("0b1111111111111111")
    );
    // 0xffffffff = 2³² − 1: thirty-two ones in binary.
    assert_eq!(
        shown("0xffffffff to binary").as_deref(),
        Some("0b11111111111111111111111111111111")
    );
    // 2⁶⁴ − 1 is sixteen f's in hexadecimal.
    assert_eq!(
        shown("2^64 - 1 to hex").as_deref(),
        Some("0xffffffffffffffff")
    );
    // 2⁴⁸ − 1 is sixteen 7s in octal.
    assert_eq!(
        shown("2^48 - 1 to octal").as_deref(),
        Some("0o7777777777777777")
    );
}
