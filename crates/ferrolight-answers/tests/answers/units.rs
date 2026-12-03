//! Unit conversion with `to` or `in`. The answer keeps the unit as the engine
//! names it, in the shown and the copied text alike.

use crate::support::{ask, shown};

#[test]
fn converts_a_length() {
    // A mile is 1,609.344 m, so 5 km is 5000 / 1609.344 = 3.1068559611… miles.
    let answer = ask("5 km to miles").unwrap();
    assert_eq!(answer.shown, "3.106855961 miles");
    assert_eq!(answer.copied, "3.106855961 miles");
}

fn assert_shown(cases: &[(&str, &str)]) {
    for (query, expected) in cases {
        assert_eq!(shown(query).as_deref(), Some(*expected), "for {query:?}");
    }
}

#[test]
fn converts_units_written_as_a_single_letter() {
    assert_shown(&[
        // 5 / 0.3048 = 16.4041994750…
        ("5 m to ft", "16.40419948 ft"),
        // The engine names minutes "mins" in the plural.
        ("3 h in min", "180 mins"),
        ("2 l to ml", "2,000 ml"),
        ("1500 g in kg", "1.5 kg"),
        ("90 s to min", "1.5 mins"),
    ]);
}

#[test]
fn converts_temperatures_written_with_single_letters() {
    // (100 − 32) × 5/9 = 37.777…
    assert_eq!(shown("100 f to c").as_deref(), Some("37.77777778 °C"));
    // 37 × 9/5 + 32 = 98.6
    assert_eq!(shown("37 c in f").as_deref(), Some("98.6 °F"));
}

#[test]
fn converts_temperatures_written_other_ways() {
    assert_shown(&[
        ("100 degrees f in c", "37.77777778 °C"),
        ("100 °C to °F", "212 °F"),
        ("100 celsius to fahrenheit", "212 °F"),
        ("0 k to c", "-273.15 °C"),
    ]);
}

#[test]
fn converts_lengths() {
    assert_shown(&[
        // An inch is 2.54 cm and a foot is 12 inches.
        ("1 inch to cm", "2.54 cm"),
        ("6 ft to m", "1.8288 m"),
        ("1 mile in km", "1.609344 km"),
    ]);
}

#[test]
fn converts_mass() {
    assert_shown(&[
        // A pound is 0.45359237 kg exactly.
        ("5 lb to kg", "2.26796185 kg"),
        // 5 / 0.45359237 = 11.023113109…
        ("5 kg to lb", "11.02311311 lbs"),
        ("2.5 kg in g", "2,500 g"),
    ]);
}

#[test]
fn converts_volume() {
    assert_shown(&[
        // A US gallon is 3.785411784 litres and a US cup 236.5882365 ml.
        ("1 gallon to liters", "3.785411784 liters"),
        ("1 cup to ml", "236.5882365 ml"),
        ("2 l in ml", "2,000 ml"),
    ]);
}

#[test]
fn converts_speed() {
    assert_shown(&[
        // 100,000 m / 1,609.344 m = 62.137119223…
        ("100 km/h to mph", "62.13711922 mph"),
        ("60 mph in km/h", "96.56064 km / h"),
    ]);
}

#[test]
fn converts_data_sizes() {
    assert_shown(&[
        ("1.5 GB in MB", "1,500 MB"),
        ("1 GiB to MiB", "1,024 MiB"),
        ("8 bits to bytes", "1 byte"),
    ]);
}

/// Typed in lower case, `mb` means megabytes, not the engine's millibits.
#[test]
fn reads_data_sizes_typed_in_lower_case_as_bytes() {
    assert_shown(&[
        ("1.5 gb in mb", "1,500 MB"),
        ("1 mb to kb", "1,000 kB"),
        ("2 tb to gb", "2,000 GB"),
        ("1 gib to mib", "1,024 MiB"),
        // 100 megabits a second is 12.5 megabytes a second.
        ("100 mbps in MB/s", "12.5 MB / s"),
    ]);
}
