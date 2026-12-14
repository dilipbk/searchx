//! Correction: when the typed Query finds nothing solid, the core searches for
//! a spelling of it built from the names of apps, settings pages, Commands and
//! learned Items, and from past Queries, and returns that list in its place
//! (ADR 0009). Observed through `Core`.

mod support;

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use ferrolight_core::{Core, Item, Kind, Picked, Scope};

fn home() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\Users\me")
    } else {
        PathBuf::from("/home/me")
    }
}

fn at(relative: &str) -> PathBuf {
    relative
        .split('/')
        .fold(home(), |path, part| path.join(part))
}

const APPS: &[&str] = &[
    "Calculator",
    "Chrome",
    "Chime",
    "Visual Studio Code",
    "Notes",
    "Safari",
];

const FILES: &[&str] = &[
    "Documents/receipts.pdf",
    "Documents/quarterly report.pdf",
    "Documents/calculator notes.txt",
];

fn app_locator(name: &str) -> String {
    format!("/Applications/{name}.app")
}

fn sample_core() -> Core {
    let core = Core::new();
    for name in APPS {
        core.add(Item {
            kind: Kind::App,
            name: (*name).to_string(),
            locator: app_locator(name),
        });
    }
    for relative in FILES {
        core.add_path(Kind::File, &at(relative), SystemTime::now());
    }
    core
}

fn an_hour_ago() -> SystemTime {
    SystemTime::now() - Duration::from_secs(3_600)
}

/// The corrected Query and the names of the Results `query` finds.
fn search(core: &Core, query: &str, scope: Option<Scope>) -> (Option<String>, Vec<String>) {
    let corrected = core.search_correcting(query, scope, 50);
    let names = corrected
        .results
        .into_iter()
        .map(|result| result.name)
        .collect();
    (corrected.correction, names)
}

#[test]
fn a_mistyped_app_is_found_by_its_corrected_spelling() {
    let core = sample_core();
    let (correction, names) = search(&core, "calcualtor", None);
    assert_eq!(correction.as_deref(), Some("calculator"));
    assert_eq!(names.first().map(String::as_str), Some("Calculator"));
}

#[test]
fn the_corrected_list_is_the_full_search_files_included() {
    let core = sample_core();
    let (_, names) = search(&core, "calcualtor", None);
    assert!(
        names.contains(&"calculator notes.txt".to_string()),
        "{names:?}"
    );
}

#[test]
fn a_query_that_matches_solidly_is_not_corrected() {
    let core = sample_core();
    assert_eq!(search(&core, "calc", None).0, None);
    assert_eq!(search(&core, "receipts", None).0, None);
}

#[test]
fn a_word_of_three_characters_or_fewer_is_never_corrected() {
    let core = sample_core();
    core.add(Item {
        kind: Kind::App,
        name: "Code".to_string(),
        locator: app_locator("Code"),
    });
    assert_eq!(search(&core, "cdoe", None).0.as_deref(), Some("code"));
    assert_eq!(search(&core, "cde", None).0, None);
}

#[test]
fn four_to_seven_characters_allow_one_edit_and_eight_or_more_allow_two() {
    let core = sample_core();
    assert_eq!(search(&core, "safri", None).0.as_deref(), Some("safari"));
    assert_eq!(search(&core, "sfri", None).0, None);
    // A swap and a missing letter: two edits in nine characters.
    assert_eq!(
        search(&core, "calcualtr", None).0.as_deref(),
        Some("calculator")
    );
    // Two edits in seven characters.
    assert_eq!(search(&core, "sfarii", None).0, None);
}

#[test]
fn only_one_word_of_several_is_corrected() {
    let core = sample_core();
    let (correction, names) = search(&core, "visul studio", None);
    assert_eq!(correction.as_deref(), Some("visual studio"));
    assert_eq!(
        names.first().map(String::as_str),
        Some("Visual Studio Code")
    );
    assert_eq!(search(&core, "visul stdio", None).0, None);
}

#[test]
fn file_names_supply_no_spelling_until_the_file_is_learned() {
    let core = sample_core();
    assert_eq!(search(&core, "reciepts", None).0, None);
    let locator = at("Documents/receipts.pdf").to_string_lossy().into_owned();
    core.record_pick("", Kind::File, &locator, an_hour_ago())
        .unwrap();
    let (correction, names) = search(&core, "reciepts", None);
    assert_eq!(correction.as_deref(), Some("receipts"));
    assert_eq!(names.first().map(String::as_str), Some("receipts.pdf"));
}

#[test]
fn past_queries_supply_spellings() {
    let core = sample_core();
    let locator = at("Documents/quarterly report.pdf")
        .to_string_lossy()
        .into_owned();
    core.record_pick("quarterly report", Kind::File, &locator, an_hour_ago())
        .unwrap();
    let (correction, _) = search(&core, "quartely report", None);
    assert_eq!(correction.as_deref(), Some("quarterly report"));
}

#[test]
fn fewest_edits_then_frecency_then_alphabetical_order_choose_the_spelling() {
    let core = sample_core();
    // "chime" and "chrome" are each one edit from "chrme".
    assert_eq!(search(&core, "chrme", None).0.as_deref(), Some("chime"));
    core.record_pick("", Kind::App, &app_locator("Chrome"), an_hour_ago())
        .unwrap();
    assert_eq!(search(&core, "chrme", None).0.as_deref(), Some("chrome"));
}

#[test]
fn a_scope_corrects_from_its_own_items_and_a_scope_of_files_not_at_all() {
    let core = sample_core();
    assert_eq!(
        search(&core, "calcualtor", Some(Scope::Apps)).0.as_deref(),
        Some("calculator")
    );
    assert_eq!(
        search(&core, "calcualtor", Some(Scope::SettingsPages)).0,
        None
    );
    assert_eq!(search(&core, "calcualtor", Some(Scope::Files)).0, None);
    assert_eq!(search(&core, "calcualtor", Some(Scope::Folders)).0, None);
}

#[test]
fn choosing_a_corrected_result_teaches_the_typo_and_keeps_history_clean() {
    let core = sample_core();
    assert!(core
        .search_correcting("calcualtor", None, 50)
        .correction
        .is_some());
    core.record_pick(
        "calcualtor",
        Kind::App,
        &app_locator("Calculator"),
        an_hour_ago(),
    )
    .unwrap();

    // The typo is now a Pick for the Calculator, so nothing needs correcting.
    let corrected = core.search_correcting("calcualtor", None, 50);
    assert_eq!(corrected.correction, None);
    let first = corrected.results.first().expect("the Pick is offered");
    assert_eq!(first.name, "Calculator");
    assert_eq!(first.why.picked, Some(Picked::ThisQuery));

    // The Query History holds the corrected Query, never the typo.
    assert_eq!(core.suggestions("calc", 5), vec!["calculator".to_string()]);
}

#[test]
fn a_correction_is_used_only_when_it_finds_something_solid() {
    let core = sample_core();
    // "notes" is one edit from "noets", but the corrected Query must find an
    // app, settings page, Command or learned Item: the Notes app does.
    assert_eq!(search(&core, "noets", None).0.as_deref(), Some("notes"));
    // Nothing to correct to: no word is close enough.
    assert_eq!(search(&core, "zqxjvw", None).0, None);
}

#[test]
fn a_correction_that_finds_nothing_known_leaves_the_loose_matches_of_the_typed_query() {
    let core = sample_core();
    core.record_query("report", an_hour_ago()).unwrap();
    // "reprt" is one edit from the past Query "report", which finds only a
    // file never opened: the typed Query's own Loose match is kept.
    assert_eq!(
        search(&core, "reprt", None),
        (None, vec!["quarterly report.pdf".to_string()])
    );
}

#[test]
fn a_pick_for_the_typed_query_keeps_its_loose_matches_below_it() {
    let core = sample_core();
    core.record_pick("qrtrly", Kind::App, &app_locator("Notes"), an_hour_ago())
        .unwrap();
    assert_eq!(
        search(&core, "qrtrly", None),
        (
            None,
            vec!["Notes".to_string(), "quarterly report.pdf".to_string()]
        )
    );
}
