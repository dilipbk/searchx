//! Query History and what it offers back: past Queries suggested while typing,
//! forgetting, clearing, pausing, keeping on the device; and Completion, the
//! text that would finish what was typed as a name.

mod support;

use std::fs;
use std::time::{Duration, SystemTime};

use ferrolight_core::{completion, Core, Item, Kind};
use support::TempFolder;

/// A moment `minutes` after a day ago, so later calls are later.
fn minute(minutes: u64) -> SystemTime {
    SystemTime::now() - Duration::from_secs(86_400) + Duration::from_secs(60 * minutes)
}

fn record(core: &Core, query: &str, minutes: u64) {
    core.record_query(query, minute(minutes)).unwrap();
}

fn suggested(core: &Core, typed: &str) -> Vec<String> {
    core.suggestions(typed, 10)
}

#[test]
fn nothing_is_suggested_until_a_query_was_recorded() {
    let core = Core::new();

    assert!(suggested(&core, "rep").is_empty());
}

#[test]
fn a_past_query_that_starts_with_what_was_typed_is_suggested() {
    let core = Core::new();
    record(&core, "report q3", 0);

    assert_eq!(suggested(&core, "rep"), ["report q3"]);
    assert_eq!(suggested(&core, "report q"), ["report q3"]);
    // Not the Query itself, and only from its beginning.
    assert!(suggested(&core, "report q3").is_empty());
    assert!(suggested(&core, "q3").is_empty());
    assert!(suggested(&core, "").is_empty());
}

#[test]
fn the_most_used_comes_first_then_the_most_recent() {
    let core = Core::new();
    record(&core, "rent", 0);
    for minutes in 1..=3 {
        record(&core, "report", minutes);
    }
    record(&core, "repair", 4);

    assert_eq!(suggested(&core, "re"), ["report", "repair", "rent"]);
    assert_eq!(core.suggestions("re", 2), ["report", "repair"]);
}

#[test]
fn case_accents_and_spaces_are_ignored_and_the_last_spelling_is_kept() {
    let core = Core::new();
    record(&core, "Café menu", 0);
    record(&core, "  cafe   MENU ", 1);

    assert_eq!(suggested(&core, "CAF"), ["cafe MENU"]);
}

#[test]
fn a_blank_query_is_not_recorded() {
    let core = Core::new();
    record(&core, "   ", 0);

    assert!(suggested(&core, " ").is_empty());
    assert!(suggested(&core, "a").is_empty());
}

#[test]
fn choosing_a_result_records_its_query() {
    let core = Core::new();
    core.add(Item {
        kind: Kind::App,
        name: "Safari".to_string(),
        locator: "/Applications/Safari.app".to_string(),
    });

    core.record_pick("safari", Kind::App, "/Applications/Safari.app", minute(0))
        .unwrap();
    core.record_pick("", Kind::App, "/Applications/Safari.app", minute(1))
        .unwrap();

    assert_eq!(suggested(&core, "s"), ["safari"]);
}

#[test]
fn a_query_can_be_forgotten() {
    let core = Core::new();
    record(&core, "report", 0);
    record(&core, "repair", 1);

    assert!(core.forget_query("REPORT").unwrap());

    assert_eq!(suggested(&core, "re"), ["repair"]);
    assert!(!core.forget_query("report").unwrap());
}

#[test]
fn the_whole_history_can_be_cleared() {
    let core = Core::new();
    record(&core, "report", 0);
    record(&core, "repair", 1);

    core.clear_query_history().unwrap();

    assert!(suggested(&core, "re").is_empty());
}

#[test]
fn while_paused_nothing_is_recorded_but_what_was_is_still_suggested() {
    let core = Core::new();
    record(&core, "report", 0);

    core.set_query_history_paused(true).unwrap();
    assert!(core.query_history_paused());
    record(&core, "repair", 1);
    core.record_pick("rent", Kind::App, "/Applications/Rent.app", minute(2))
        .unwrap();

    assert_eq!(suggested(&core, "re"), ["report"]);

    core.set_query_history_paused(false).unwrap();
    record(&core, "repair", 3);
    assert_eq!(suggested(&core, "re"), ["repair", "report"]);
}

#[test]
fn at_most_five_hundred_queries_are_kept_and_the_least_used_go_first() {
    let core = Core::new();
    record(&core, "q keep", 0);
    record(&core, "q keep", 1);
    for n in 0..600 {
        record(&core, &format!("q{n:03}"), 2 + n);
    }

    let kept = core.suggestions("q", 1000);
    assert_eq!(kept.len(), 500);
    assert_eq!(kept[0], "q keep");
    assert!(!kept.contains(&"q000".to_string()));
    assert!(kept.contains(&"q599".to_string()));
}

#[test]
fn a_query_unused_for_long_fades_out() {
    let core = Core::new();
    let long_ago = SystemTime::now() - Duration::from_secs(200 * 86_400);
    core.record_query("report", long_ago).unwrap();

    record(&core, "repair", 0);

    assert_eq!(suggested(&core, "re"), ["repair"]);
}

// Kept on the device.

fn keeping_in(data: &TempFolder) -> Core {
    let core = Core::new();
    core.set_data_directory(data.path());
    core
}

#[test]
fn the_history_and_its_pause_survive_a_restart_in_a_plain_text_file() {
    let data = TempFolder::new("queries-restart");
    let before = keeping_in(&data);
    record(&before, "report q3", 0);
    record(&before, "repair", 1);
    before.set_query_history_paused(true).unwrap();
    drop(before);

    let text = fs::read_to_string(data.path().join("queries.txt")).unwrap();
    assert!(text.starts_with("Ferrolight query history 1\n"), "{text}");
    assert!(text.contains("report q3"), "{text}");

    let after = keeping_in(&data);
    assert_eq!(suggested(&after, "re"), ["repair", "report q3"]);
    assert!(after.query_history_paused());
}

#[test]
fn forgetting_and_clearing_are_kept_too() {
    let data = TempFolder::new("queries-forget");
    let before = keeping_in(&data);
    record(&before, "report", 0);
    record(&before, "repair", 1);
    before.forget_query("repair").unwrap();
    drop(before);
    assert_eq!(suggested(&keeping_in(&data), "re"), ["report"]);

    keeping_in(&data).clear_query_history().unwrap();
    assert!(suggested(&keeping_in(&data), "re").is_empty());
}

#[test]
fn a_damaged_history_is_ignored() {
    let data = TempFolder::new("queries-damaged");
    let before = keeping_in(&data);
    record(&before, "report", 0);
    record(&before, "repair", 1);
    drop(before);
    let path = data.path().join("queries.txt");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, &text[..text.len() - 6]).unwrap();

    let after = keeping_in(&data);
    assert!(suggested(&after, "re").is_empty());
    record(&after, "rent", 2);
    drop(after);
    assert_eq!(suggested(&keeping_in(&data), "re"), ["rent"]);
}

// Completion.

#[test]
fn completion_finishes_what_was_typed_as_the_name() {
    assert_eq!(completion("saf", "Safari").as_deref(), Some("ari"));
    assert_eq!(completion("SAF", "Safari").as_deref(), Some("ari"));
    assert_eq!(
        completion("visual st", "Visual Studio Code").as_deref(),
        Some("udio Code")
    );
    assert_eq!(
        completion("visual   st", "Visual Studio Code").as_deref(),
        Some("udio Code")
    );
    assert_eq!(completion("cafe", "Café Noir").as_deref(), Some(" Noir"));
    assert_eq!(completion("notes.", "notes.txt").as_deref(), Some("txt"));
    assert_eq!(completion("नम", "नमस्ते").as_deref(), Some("स्ते"));
}

#[test]
fn there_is_no_completion_unless_the_name_starts_with_what_was_typed() {
    assert_eq!(completion("fari", "Safari"), None);
    assert_eq!(completion("vsc", "Visual Studio Code"), None);
    assert_eq!(completion("studio", "Visual Studio Code"), None);
}

#[test]
fn there_is_no_completion_when_nothing_is_left_or_a_space_ends_what_was_typed() {
    assert_eq!(completion("safari", "Safari"), None);
    assert_eq!(completion("saf ", "Safari"), None);
    assert_eq!(completion("visual ", "Visual Studio Code"), None);
    assert_eq!(completion("", "Safari"), None);
    assert_eq!(completion("   ", "Safari"), None);
}
