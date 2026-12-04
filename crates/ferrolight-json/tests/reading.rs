//! Reading JSON as the core's downloads arrive: whole documents only, with
//! anything that is not JSON refused rather than guessed at.

use ferrolight_json::{read, Value};

fn text(value: &str) -> Value {
    Value::String(value.to_string())
}

#[test]
fn an_object_keeps_its_fields_in_order_with_every_kind_of_value() {
    let value = read(
        br#" {"tag_name":"v1.2.0","draft":false,"prerelease":true,"id":42,"x":null,"assets":[]} "#,
        8,
    )
    .unwrap();

    assert_eq!(
        value,
        Value::Object(vec![
            ("tag_name".to_string(), text("v1.2.0")),
            ("draft".to_string(), Value::Bool(false)),
            ("prerelease".to_string(), Value::Bool(true)),
            ("id".to_string(), Value::Number(42.0)),
            ("x".to_string(), Value::Null),
            ("assets".to_string(), Value::Array(vec![])),
        ])
    );
    assert_eq!(value.field("tag_name"), Some(&text("v1.2.0")));
    assert_eq!(value.field("missing"), None);
    assert_eq!(text("not an object").field("tag_name"), None);
}

#[test]
fn a_field_written_twice_reads_as_its_first() {
    let value = read(br#"{"a":1,"a":2}"#, 8).unwrap();

    assert_eq!(value.field("a"), Some(&Value::Number(1.0)));
}

#[test]
fn escapes_are_read_including_a_surrogate_pair() {
    let value = read(br#""line\nbreak \"quoted\" \u00e9 \ud83d\ude80 a\/b""#, 8).unwrap();

    assert_eq!(value, text("line\nbreak \"quoted\" é 🚀 a/b"));
}

#[test]
fn anything_that_is_not_one_whole_json_document_is_refused() {
    for refused in [
        &b""[..],
        b"   ",
        b"<html>502 Bad Gateway</html>",
        br#"{"tag_name":"v1.0.0""#,
        br#"{"tag_name":"v1.0.0"} trailing"#,
        br#"{"a":1,}"#,
        br#"[1 2]"#,
        br#"{'a':1}"#,
        br#""unterminated"#,
        b"\"raw\ncontrol\"",
        br#""\x""#,
        br#""\ud83d alone""#,
        b"01",
        b"1.",
        b"-",
        b"tru",
        b"\xff\xfe",
    ] {
        assert_eq!(
            read(refused, 8),
            None,
            "{:?} should be refused",
            String::from_utf8_lossy(refused)
        );
    }
}

#[test]
fn nesting_deeper_than_allowed_is_refused() {
    assert!(read(b"[[[]]]", 2).is_some());
    assert_eq!(read(b"[[[[]]]]", 2), None);
    assert_eq!(read(br#"{"a":{"b":{"c":{}}}}"#, 2), None);
}
