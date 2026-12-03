//! Searching the history: a Query keeps the entries whose text contains every
//! one of its words, newest first.

mod support;

use std::path::PathBuf;

use ferrolight_clipboard::{Content, Copied};
use support::{added, app, at, open, previews, TempFolder};

#[test]
fn a_query_keeps_the_entries_that_contain_every_one_of_its_words() {
    let folder = TempFolder::new("every-word");
    let store = open(&folder);
    store
        .record(Copied::text("hotel booking reference QX7781"), at(10))
        .unwrap();
    store
        .record(Copied::text("booking a table for four"), at(20))
        .unwrap();
    store
        .record(Copied::text("reference letter from the school"), at(30))
        .unwrap();

    assert_eq!(
        previews(&store.search("booking reference", 10)),
        ["hotel booking reference QX7781"]
    );
    assert_eq!(
        previews(&store.search("reference booking", 10)),
        ["hotel booking reference QX7781"]
    );
    assert_eq!(
        previews(&store.search("reference", 10)),
        [
            "reference letter from the school",
            "hotel booking reference QX7781"
        ]
    );
    assert!(store.search("receipt", 10).is_empty());
}

#[test]
fn matching_ignores_case_and_accents() {
    let folder = TempFolder::new("folded");
    let store = open(&folder);
    store
        .record(Copied::text("Café Müller, Gartenstraße 5"), at(10))
        .unwrap();
    store
        .record(Copied::text("RÉSUMÉ for the application"), at(20))
        .unwrap();

    assert_eq!(
        previews(&store.search("cafe muller", 10)),
        ["Café Müller, Gartenstraße 5"]
    );
    assert_eq!(
        previews(&store.search("CAFÉ", 10)),
        ["Café Müller, Gartenstraße 5"]
    );
    assert_eq!(
        previews(&store.search("resume", 10)),
        ["RÉSUMÉ for the application"]
    );
}

#[test]
fn copied_files_are_found_by_their_names_and_the_folders_they_are_in() {
    let folder = TempFolder::new("found-files");
    let store = open(&folder);
    store
        .record(
            Copied::new(Content::Files(vec![
                PathBuf::from("/Users/ana/Projects/Garden/plan.pdf"),
                PathBuf::from("/Users/ana/Projects/Garden/budget.xlsx"),
            ])),
            at(10),
        )
        .unwrap();
    store
        .record(Copied::text("plant the tomatoes"), at(20))
        .unwrap();

    assert_eq!(
        previews(&store.search("budget.xlsx", 10)),
        ["plan.pdf, budget.xlsx"]
    );
    assert_eq!(
        previews(&store.search("garden", 10)),
        ["plan.pdf, budget.xlsx"]
    );
    assert_eq!(
        previews(&store.search("pla", 10)),
        ["plant the tomatoes", "plan.pdf, budget.xlsx"]
    );
}

#[test]
fn entries_are_found_by_the_name_of_the_app_they_were_copied_from() {
    let folder = TempFolder::new("found-app");
    let store = open(&folder);
    store
        .record(
            Copied::text("fn main() {}")
                .with_source_app(app("com.microsoft.VSCode", "Visual Studio Code")),
            at(10),
        )
        .unwrap();
    store
        .record(
            Copied::text("studio apartment, 2 rooms")
                .with_source_app(app("com.apple.Safari", "Safari")),
            at(20),
        )
        .unwrap();

    assert_eq!(
        previews(&store.search("studio", 10)),
        ["studio apartment, 2 rooms", "fn main() {}"]
    );
    assert_eq!(previews(&store.search("visual main", 10)), ["fn main() {}"]);
    assert!(store.search("com.apple", 10).is_empty());
}

#[test]
fn rich_text_is_found_by_its_plain_form_and_not_by_its_formatting() {
    let folder = TempFolder::new("found-rich");
    let store = open(&folder);
    store
        .record(
            Copied::new(Content::RichText {
                plain: "Quarterly results".to_string(),
                html: Some(b"<p style=\"color: teal\">Quarterly results</p>".to_vec()),
                rtf: None,
            }),
            at(10),
        )
        .unwrap();

    assert_eq!(
        previews(&store.search("quarterly", 10)),
        ["Quarterly results"]
    );
    assert!(store.search("teal", 10).is_empty());
}

#[test]
fn only_the_first_16_kib_of_a_text_is_searched_and_all_of_it_is_kept() {
    let folder = TempFolder::new("first-16-kib");
    let store = open(&folder);
    // 9 bytes, then 16,368, then " inside" ends at byte 16,384.
    let long = format!("aardvark {} inside beyond", "x".repeat(16_368));
    let id = added(store.record(Copied::text(long.clone()), at(10)).unwrap());

    assert_eq!(store.search("aardvark", 10).len(), 1);
    assert_eq!(store.search("inside", 10).len(), 1);
    assert!(store.search("beyond", 10).is_empty());
    assert_eq!(
        store.get(id).unwrap().unwrap().content,
        Content::Text(format!("aardvark {} inside beyond", "x".repeat(16_368)))
    );
}

#[test]
fn the_16_kib_searched_are_counted_once_the_text_is_folded() {
    let folder = TempFolder::new("folded-16-kib");
    let store = open(&folder);
    // 20,000 bytes as copied, but "é" folds to the one byte "e".
    store
        .record(
            Copied::text(format!("{} within", "é".repeat(10_000))),
            at(10),
        )
        .unwrap();
    // 30,000 bytes as copied, 20,000 once folded.
    store
        .record(
            Copied::text(format!("{} beyond", "É".repeat(20_000))),
            at(20),
        )
        .unwrap();

    assert_eq!(store.search("within", 10).len(), 1);
    assert!(store.search("beyond", 10).is_empty());
}

#[test]
fn the_app_a_long_text_was_copied_from_is_still_found_by_its_name() {
    let folder = TempFolder::new("long-text-app");
    let store = open(&folder);
    store
        .record(
            Copied::text("log line ".repeat(10_000))
                .with_source_app(app("com.apple.Console", "Console")),
            at(10),
        )
        .unwrap();

    assert_eq!(store.search("console", 10).len(), 1);
}
