//! Snippets: Items that hold a text to paste, known by their name (ADR 0021).
//! Observed through `Core`.

use std::path::PathBuf;
use std::time::SystemTime;

use ferrolight_core::{
    has_words, Core, Item, Keyword, Kind, Picked, Quicklink, Scope, SearchResult, Tier,
};

fn home() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\Users\me")
    } else {
        PathBuf::from("/home/me")
    }
}

fn item(kind: Kind, name: &str) -> Item {
    Item {
        kind,
        name: name.to_string(),
        locator: match kind {
            Kind::Snippet => name.to_string(),
            _ => format!("at:{name}"),
        },
    }
}

fn snippets(names: &[&str]) -> Vec<Item> {
    names.iter().map(|name| item(Kind::Snippet, name)).collect()
}

/// A Core with Snippets and something like each of them of every other Kind.
fn core() -> Core {
    let core = Core::new();
    core.replace(
        Kind::Snippet,
        snippets(&["Address", "Sign-off", ".NET steps"]),
    );
    core.replace(Kind::App, [item(Kind::App, "Address Book")]);
    core.replace(
        Kind::SettingsPage,
        [item(Kind::SettingsPage, "Address settings")],
    );
    core.replace_quicklinks(vec![Quicklink {
        name: "Address finder".to_string(),
        keyword: Some("af".to_string()),
        locator: "https://example.com".to_string(),
        takes_words: false,
    }]);
    for (kind, name) in [(Kind::File, "address.png"), (Kind::Folder, "Address")] {
        core.add_path(kind, &home().join(name), SystemTime::UNIX_EPOCH);
    }
    core
}

fn found(results: &[SearchResult]) -> Vec<(Kind, &str)> {
    let results = results.iter();
    results.map(|found| (found.kind, &*found.name)).collect()
}

#[test]
fn a_snippet_is_ranked_with_settings_pages_below_apps_and_above_files() {
    let core = core();
    assert_eq!(
        found(&core.search("addr", 9)),
        [
            (Kind::App, "Address Book"),
            (Kind::Snippet, "Address"),
            (Kind::Quicklink, "Address finder"),
            (Kind::SettingsPage, "Address settings"),
            (Kind::Folder, "Address"),
            (Kind::File, "address.png"),
        ]
    );
}

#[test]
fn the_scope_of_snippets_has_them_alone_and_others_never_have_one() {
    let core = core();
    let listed = core.search_in("", Some(Scope::Snippets), 9);
    assert_eq!(
        found(&listed),
        [
            (Kind::Snippet, ".NET steps"),
            (Kind::Snippet, "Address"),
            (Kind::Snippet, "Sign-off"),
        ]
    );
    let found_there = core.search_in("address", Some(Scope::Snippets), 9);
    assert_eq!(found(&found_there), [(Kind::Snippet, "Address")]);
    for scope in [
        Scope::Apps,
        Scope::SettingsPages,
        Scope::Quicklinks,
        Scope::Files,
        Scope::Folders,
        Scope::FileType(ferrolight_core::FileType::Image),
    ] {
        let results = core.search_in("address", Some(scope), 9);
        assert!(!results.is_empty(), "{scope:?}");
        assert!(
            results.iter().all(|found| found.kind != Kind::Snippet),
            "{scope:?}"
        );
    }
}

#[test]
fn a_whole_keyword_puts_its_snippet_first_and_learning_is_kept_by_its_name() {
    let core = core();
    core.set_keywords(vec![Keyword {
        kind: Kind::Snippet,
        locator: "Sign-off".to_string(),
        keyword: "addr".to_string(),
    }]);
    let first = core.search("addr", 9).remove(0);
    assert_eq!((first.kind, &*first.name), (Kind::Snippet, "Sign-off"));
    assert!(first.why.by_keyword);

    core.record_pick("add", Kind::Snippet, "Address", SystemTime::now())
        .expect("recorded");
    // Kept while the list is replaced, as when another Snippet is changed.
    core.replace(Kind::Snippet, snippets(&["Address", "New"]));
    let first = core.search("add", 9).remove(0);
    assert_eq!((first.kind, &*first.name), (Kind::Snippet, "Address"));
    assert_eq!(first.why.picked, Some(Picked::ThisQuery));
    assert_eq!(
        core.item_at(Kind::Snippet, "New").map(|found| found.tier),
        Some(None::<Tier>)
    );
    assert!(core.item_at(Kind::Snippet, "Sign-off").is_none());
}

#[test]
fn words_are_looked_for_in_a_text_in_any_order_case_and_accents() {
    let text = "12 Example Street\nKathmandu, Népal";
    for query in ["nepal", "street EXAMPLE", "ample st", "  kath  "] {
        assert!(has_words(text, query), "{query}");
    }
    for query in ["", " ", "street london"] {
        assert!(!has_words(text, query), "{query}");
    }
}
