//! Ranking files and folders beside apps, observed only through `Core::search`.
//!
//! Files and folders are added in memory here, as if they had been found on disk;
//! `indexing.rs` covers finding them on disk.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use ferrolight_core::{Core, Item, Kind, SearchResult, Tier, Why};

/// A folder that holds the files of these tests. Nothing is read from it.
fn home() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\Users\me")
    } else {
        PathBuf::from("/home/me")
    }
}

/// `parts` joined under the home folder.
fn at(parts: &[&str]) -> PathBuf {
    parts.iter().fold(home(), |path, part| path.join(part))
}

/// A fixed moment `days` days before a reference day.
fn days_ago(days: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_750_000_000 - days * 86_400)
}

fn add_file(core: &Core, parts: &[&str], days: u64) {
    core.add_path(Kind::File, &at(parts), days_ago(days));
}

fn add_folder(core: &Core, parts: &[&str], days: u64) {
    core.add_path(Kind::Folder, &at(parts), days_ago(days));
}

fn add_app(core: &Core, name: &str) {
    core.add(Item {
        kind: Kind::App,
        name: name.to_string(),
        locator: format!("/Applications/{name}.app"),
    });
}

/// The Kinds, names and Tiers of the Results for a Query, in ranked order.
fn ranked(core: &Core, query: &str) -> Vec<(Kind, String, Tier)> {
    core.search(query, 50)
        .into_iter()
        .map(|result| {
            (
                result.kind,
                result.name,
                result.tier.expect("a Query has Tiers"),
            )
        })
        .collect()
}

fn file(name: &str, tier: Tier) -> (Kind, String, Tier) {
    (Kind::File, name.to_string(), tier)
}

fn folder(name: &str, tier: Tier) -> (Kind, String, Tier) {
    (Kind::Folder, name.to_string(), tier)
}

fn app(name: &str, tier: Tier) -> (Kind, String, Tier) {
    (Kind::App, name.to_string(), tier)
}

fn locator(path: &Path) -> String {
    path.to_str().unwrap().to_string()
}

#[test]
fn a_file_is_found_by_its_name_with_its_full_path_as_locator() {
    let core = Core::new();
    add_folder(&core, &["Documents"], 3);
    add_file(&core, &["Documents", "report.pdf"], 2);

    assert_eq!(
        core.search("report", 50),
        [SearchResult {
            kind: Kind::File,
            name: "report.pdf".to_string(),
            locator: locator(&at(&["Documents", "report.pdf"])),
            tier: Some(Tier::NamePrefix),
            why: Why::default(),
            keyword: None,
            words: None,
        }]
    );
}

#[test]
fn a_folder_is_found_by_its_name_with_kind_folder() {
    let core = Core::new();
    add_folder(&core, &["Projects"], 3);
    add_folder(&core, &["Projects", "ferrolight"], 2);

    assert_eq!(
        core.search("ferrolight", 50),
        [SearchResult {
            kind: Kind::Folder,
            name: "ferrolight".to_string(),
            locator: locator(&at(&["Projects", "ferrolight"])),
            tier: Some(Tier::ExactName),
            why: Why::default(),
            keyword: None,
            words: None,
        }]
    );
}

#[test]
fn a_query_matches_a_files_own_name_never_the_folders_it_is_in() {
    let core = Core::new();
    add_folder(&core, &["Taxes"], 3);
    add_file(&core, &["Taxes", "2024.pdf"], 2);

    assert_eq!(ranked(&core, "taxes"), [folder("Taxes", Tier::ExactName)]);
}

#[test]
fn an_app_matching_by_its_initials_ranks_above_files_and_folders_that_match_better() {
    let core = Core::new();
    add_file(&core, &["vscode-settings.json"], 1);
    add_file(&core, &["vsc-notes.txt"], 3);
    add_folder(&core, &["vscode"], 2);
    add_app(&core, "Visual Studio Code");

    assert_eq!(
        ranked(&core, "vsc"),
        [
            app("Visual Studio Code", Tier::Initials),
            file("vscode-settings.json", Tier::NamePrefix),
            folder("vscode", Tier::NamePrefix),
            file("vsc-notes.txt", Tier::NamePrefix),
        ]
    );
}

#[test]
fn an_app_matching_by_its_initials_is_kept_when_more_files_than_the_limit_match_better() {
    let core = Core::new();
    for n in 0..200 {
        add_file(&core, &[&format!("vsc-{n}.txt")], n);
    }
    add_app(&core, "Visual Studio Code");

    let mut expected = vec![app("Visual Studio Code", Tier::Initials)];
    expected.extend((0..49).map(|n| file(&format!("vsc-{n}.txt"), Tier::NamePrefix)));
    assert_eq!(ranked(&core, "vsc"), expected);
}

#[test]
fn an_app_matching_only_inside_a_word_or_loosely_ranks_with_the_files_by_tier() {
    let core = Core::new();
    add_file(&core, &["udiometer.txt"], 400);
    add_file(&core, &["vsdc-export.csv"], 400);
    add_app(&core, "Visual Studio Code");

    assert_eq!(
        ranked(&core, "udio"),
        [
            file("udiometer.txt", Tier::NamePrefix),
            app("Visual Studio Code", Tier::Substring),
        ]
    );
    // A Loose app is left out beside a better file, as any Loose match is.
    assert_eq!(
        ranked(&core, "vsdc"),
        [file("vsdc-export.csv", Tier::NamePrefix)]
    );
}

#[test]
fn an_exact_name_file_or_folder_ranks_right_after_the_apps_that_rank_above_everything() {
    let core = Core::new();
    add_file(&core, &["barcode.txt"], 0);
    add_file(&core, &["codes.txt"], 0);
    add_folder(&core, &["code"], 5);
    add_app(&core, "Xcode");
    add_app(&core, "Visual Studio Code");
    add_app(&core, "Codex");

    assert_eq!(
        ranked(&core, "code"),
        [
            // The apps above everything, by Tier among themselves.
            app("Codex", Tier::NamePrefix),
            app("Visual Studio Code", Tier::WordPrefix),
            // Then everything else by Tier: the exact name first, however old.
            folder("code", Tier::ExactName),
            file("codes.txt", Tier::NamePrefix),
            app("Xcode", Tier::Substring),
            file("barcode.txt", Tier::Substring),
        ]
    );
}

#[test]
fn loose_files_are_left_out_beside_an_app_that_ranks_above_everything() {
    let core = Core::new();
    add_file(&core, &["vascular.txt"], 0);
    add_file(&core, &["vascular-data.csv"], 1);
    add_app(&core, "Visual Studio Code");

    assert_eq!(
        ranked(&core, "vsc"),
        [app("Visual Studio Code", Tier::Initials)]
    );
    // When nothing matches better, Loose matches are shown, apps first.
    assert_eq!(
        ranked(&core, "vsdc"),
        [
            app("Visual Studio Code", Tier::Loose),
            file("vascular-data.csv", Tier::Loose),
        ]
    );
}

#[test]
fn within_a_tier_apps_rank_before_files_and_folders() {
    // The Query is inside a word of every name, so the app ranks with the files
    // and folders by Tier rather than above them, and comes first within it
    // although its name is the longest.
    let core = Core::new();
    add_folder(&core, &["Notes"], 0);
    add_file(&core, &["Notes", "Notes.txt"], 0);
    add_app(&core, "Notes Organiser Pro");

    assert_eq!(
        ranked(&core, "otes"),
        [
            app("Notes Organiser Pro", Tier::Substring),
            folder("Notes", Tier::Substring),
            file("Notes.txt", Tier::Substring),
        ]
    );
}

#[test]
fn within_a_tier_more_recently_modified_files_and_folders_rank_first() {
    let core = Core::new();
    add_file(&core, &["budget.xlsx"], 30);
    add_file(&core, &["budget-2025-final-final.xlsx"], 1);
    add_folder(&core, &["budget plans"], 7);

    assert_eq!(
        ranked(&core, "budget"),
        [
            file("budget-2025-final-final.xlsx", Tier::NamePrefix),
            folder("budget plans", Tier::NamePrefix),
            file("budget.xlsx", Tier::NamePrefix),
        ]
    );
}

#[test]
fn files_modified_at_the_same_time_rank_shorter_names_first_then_alphabetically() {
    let core = Core::new();
    add_file(&core, &["plan-b.txt"], 5);
    add_file(&core, &["plan.txt"], 5);
    add_file(&core, &["plan-a.txt"], 5);

    assert_eq!(
        ranked(&core, "plan"),
        [
            file("plan.txt", Tier::NamePrefix),
            file("plan-a.txt", Tier::NamePrefix),
            file("plan-b.txt", Tier::NamePrefix),
        ]
    );
}

#[test]
fn a_better_tier_ranks_first_however_recently_a_worse_match_was_modified() {
    let core = Core::new();
    add_file(&core, &["old invoice.pdf"], 0);
    add_file(&core, &["invoice.pdf"], 900);

    assert_eq!(
        ranked(&core, "invoice"),
        [
            file("invoice.pdf", Tier::NamePrefix),
            file("old invoice.pdf", Tier::WordPrefix),
        ]
    );
}

#[test]
fn a_loose_match_of_a_recent_file_is_left_out_when_an_older_one_matches_better() {
    let core = Core::new();
    add_file(&core, &["quarterly.txt"], 0);
    add_file(&core, &["qrtly.txt"], 400);

    assert_eq!(
        ranked(&core, "qrtly"),
        [file("qrtly.txt", Tier::NamePrefix)]
    );
}

#[test]
fn a_core_with_many_files_keeps_the_most_recently_modified_matches_within_a_tier() {
    // 100,000 files in 100 folders. Every 10th is "photo NNNNN.jpeg", changed
    // further back the later it was added; every 1,000th of those is instead an
    // "aphoto", changed most recently of all but only a Substring match.
    let core = Core::new();
    for folder in 0..100 {
        add_folder(&core, &[&format!("folder {folder}")], 10_000);
    }
    for position in 0u64..100_000 {
        let folder = format!("folder {}", position % 100);
        let (name, days) = match position {
            p if p % 1_000 == 0 => (format!("aphoto {p:05}.jpeg"), 0),
            p if p % 10 == 0 => (format!("photo {p:05}.jpeg"), 10 + (100_000 - p) / 10),
            p => (format!("other {p:05}.txt"), 5),
        };
        add_file(&core, &[&folder, &name], days);
    }

    // The 50 most recent NamePrefix matches are the last photos added, 99990
    // down to 99500; the more recent "aphoto" Substring matches rank below them.
    let expected: Vec<_> = (0..50)
        .map(|n| {
            file(
                &format!("photo {:05}.jpeg", 99_990 - n * 10),
                Tier::NamePrefix,
            )
        })
        .collect();
    assert_eq!(ranked(&core, "photo"), expected);
}

#[test]
fn a_name_starting_with_a_dot_is_found_only_by_a_query_starting_with_a_dot() {
    let core = Core::new();
    add_file(&core, &[".zshrc"], 1);
    add_file(&core, &["zshrc-notes.txt"], 2);
    add_folder(&core, &[".config"], 1);
    add_folder(&core, &["config"], 2);

    assert_eq!(
        ranked(&core, "zshrc"),
        [file("zshrc-notes.txt", Tier::NamePrefix)]
    );
    assert_eq!(ranked(&core, ".zsh"), [file(".zshrc", Tier::NamePrefix)]);
    assert_eq!(ranked(&core, "config"), [folder("config", Tier::ExactName)]);
    assert_eq!(
        ranked(&core, ".config"),
        [folder(".config", Tier::ExactName)]
    );
}

#[test]
fn an_app_whose_name_starts_with_a_dot_is_hidden_the_same_way() {
    let core = Core::new();
    add_app(&core, ".Hidden Helper");

    assert_eq!(ranked(&core, "hidden"), []);
    assert_eq!(
        ranked(&core, ".hidden"),
        [app(".Hidden Helper", Tier::NamePrefix)]
    );
}

#[test]
fn removing_a_folder_removes_everything_in_it() {
    let core = Core::new();
    add_folder(&core, &["Archive"], 9);
    add_folder(&core, &["Archive", "2019"], 9);
    add_file(&core, &["Archive", "2019", "report 2019.pdf"], 9);
    add_file(&core, &["report 2025.pdf"], 1);

    core.remove_path(&at(&["Archive"]));

    assert_eq!(ranked(&core, "archive"), []);
    assert_eq!(ranked(&core, "2019"), []);
    assert_eq!(
        ranked(&core, "report"),
        [file("report 2025.pdf", Tier::NamePrefix)]
    );
}

#[test]
fn adding_a_path_again_updates_its_modification_time() {
    let core = Core::new();
    add_file(&core, &["draft one.txt"], 1);
    add_file(&core, &["draft two.txt"], 5);

    add_file(&core, &["draft two.txt"], 0);

    assert_eq!(
        ranked(&core, "draft"),
        [
            file("draft two.txt", Tier::NamePrefix),
            file("draft one.txt", Tier::NamePrefix),
        ]
    );
}
