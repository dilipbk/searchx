//! A guard: no character, in a name or in a Query, makes the core panic.
//!
//! The core is fed arbitrary file names. Ignored by plain `cargo test` because it
//! takes seconds in a debug build; CI runs it in release mode with
//! `cargo test --release -p ferrolight-core --test every_character -- --ignored`.

use ferrolight_core::{Core, Item, Kind};

fn every_character() -> impl Iterator<Item = char> {
    (0..=u32::from(char::MAX)).filter_map(char::from_u32)
}

fn app(name: String) -> Item {
    Item {
        kind: Kind::App,
        name,
        locator: String::new(),
    }
}

#[test]
#[ignore = "slow in a debug build; run in release mode by CI"]
fn no_character_in_a_name_or_a_query_makes_search_panic() {
    let mut names = Core::new();
    for c in every_character() {
        names.add(app(c.to_string()));
        names.add(app(format!("a{c}b {c}c")));
    }
    for query in ["a", "ab", "b c", "abc", "c", "é", "क", "文", "ﬁ", "zz"] {
        names.search(query, 50);
    }

    let mut small = Core::new();
    for name in [
        "Safari",
        "Visual Studio Code",
        "Café",
        "क्षमा",
        "文件",
        "a b",
        "",
    ] {
        small.add(app(name.to_string()));
    }
    for c in every_character() {
        small.search(&c.to_string(), 50);
        small.search(&format!("a{c}"), 50);
        small.search(&format!("{c} {c}"), 50);
    }
}
