//! What Ferrolight learns from what a person chooses: Picks, Frecency and
//! Affinity, how they reorder Results, the reasons kept for where each Result
//! is, and how what is learned is forgotten, kept and bounded. Observed through
//! `Core`.

mod support;

use std::cell::Cell;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use ferrolight_core::{Core, Item, Kind, KindOrder, Picked, SearchResult};
use support::TempFolder;

/// A folder that holds the files of these tests. Nothing is read from it.
fn home() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\Users\me")
    } else {
        PathBuf::from("/home/me")
    }
}

/// `relative`, written with `/` between its parts, under the home folder.
fn at(relative: &str) -> PathBuf {
    relative
        .split('/')
        .fold(home(), |path, part| path.join(part))
}

/// A fixed moment `days` days before a reference day, for modification times.
fn changed(days: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_750_000_000 - days * 86_400)
}

const APPS: &[&str] = &[
    "Notes",
    "Safari",
    "Terminal",
    "TextEdit",
    "Tex Studio",
    "Tex",
    "Visual Studio Code",
    "Pages",
    "Time Machine",
];

/// Folders (ending in `/`) and files under the home folder, with how many days
/// ago each changed.
const FILES: &[(&str, u64)] = &[
    ("Notes/", 3),
    ("Notes/Groceries.txt", 3),
    ("Documents/", 1),
    ("Documents/Notes.txt", 2),
    ("Documents/notes-2024.md", 10),
    ("Documents/vsc-settings.json", 1),
    ("Documents/Pages/", 5),
    ("Documents/report-2024.pdf", 1),
    ("Documents/report-final.pdf", 30),
    ("Documents/quarterly report.pdf", 2),
    ("Documents/budget-2025.xlsx", 4),
    ("Documents/invoice-03.pdf", 6),
    ("Documents/photo-strip.png", 7),
    ("Documents/safari-bookmarks.html", 8),
    ("Documents/ripe pears.txt", 9),
    (".zshrc", 40),
];

fn app_locator(name: &str) -> String {
    format!("/Applications/{name}.app")
}

fn add_apps(core: &Core) {
    for name in APPS {
        core.add(Item {
            kind: Kind::App,
            name: (*name).to_string(),
            locator: app_locator(name),
        });
    }
}

fn add_files(core: &Core) {
    for (relative, days) in FILES {
        match relative.strip_suffix('/') {
            Some(folder) => core.add_path(Kind::Folder, &at(folder), changed(*days)),
            None => core.add_path(Kind::File, &at(relative), changed(*days)),
        }
    }
}

/// The sample apps, files and folders, nothing learned.
fn sample_core() -> Core {
    let core = Core::new();
    add_apps(&core);
    add_files(&core);
    core
}

/// Someone using a Core: each choice they make is a minute after the one
/// before, starting a day ago, so the order they chose things in counts.
struct Person {
    core: Core,
    clock: Cell<SystemTime>,
}

impl Person {
    fn new() -> Self {
        Self::using(sample_core())
    }

    fn using(core: Core) -> Self {
        Person {
            core,
            clock: Cell::new(SystemTime::now() - Duration::from_secs(86_400)),
        }
    }

    fn tick(&self) -> SystemTime {
        let now = self.clock.get() + Duration::from_secs(60);
        self.clock.set(now);
        now
    }

    /// Types `query` and chooses the Result of `kind` named `name`.
    fn choose(&self, query: &str, kind: Kind, name: &str) {
        let at = self.tick();
        self.choose_at(query, kind, name, at);
    }

    fn choose_at(&self, query: &str, kind: Kind, name: &str, at: SystemTime) {
        let result = self
            .core
            .search(query, 500)
            .into_iter()
            .find(|result| result.kind == kind && result.name == name)
            .unwrap_or_else(|| panic!("{query:?} does not find the {kind:?} {name:?}"));
        self.core
            .record_pick(query, kind, &result.locator, at)
            .unwrap();
    }

    /// Opens the Item of `kind` named `name` with nothing typed.
    fn open(&self, kind: Kind, name: &str) {
        let locator = self.locator(kind, name);
        self.core
            .record_pick("", kind, &locator, self.tick())
            .unwrap();
    }

    fn locator(&self, kind: Kind, name: &str) -> String {
        self.core
            .search(name, 500)
            .into_iter()
            .find(|result| result.kind == kind && result.name == name)
            .unwrap_or_else(|| panic!("no {kind:?} {name:?}"))
            .locator
    }

    fn ranked(&self, query: &str) -> Vec<(Kind, String)> {
        ranked(&self.core, query)
    }

    fn first(&self, query: &str) -> (Kind, String) {
        self.ranked(query).into_iter().next().expect("a Result")
    }

    fn result(&self, query: &str, kind: Kind, name: &str) -> SearchResult {
        self.core
            .search(query, 500)
            .into_iter()
            .find(|result| result.kind == kind && result.name == name)
            .unwrap_or_else(|| panic!("{query:?} does not find the {kind:?} {name:?}"))
    }
}

/// The Kinds and names of the Results for a Query, in ranked order.
fn ranked(core: &Core, query: &str) -> Vec<(Kind, String)> {
    core.search(query, 500)
        .into_iter()
        .map(|result| (result.kind, result.name))
        .collect()
}

fn app(name: &str) -> (Kind, String) {
    (Kind::App, name.to_string())
}

fn file(name: &str) -> (Kind, String) {
    (Kind::File, name.to_string())
}

fn folder(name: &str) -> (Kind, String) {
    (Kind::Folder, name.to_string())
}

fn first_n(results: Vec<(Kind, String)>, n: usize) -> Vec<(Kind, String)> {
    results.into_iter().take(n).collect()
}

// Picks.

#[test]
fn nothing_is_learned_until_something_is_chosen() {
    let person = Person::new();

    assert_eq!(
        person.ranked("notes"),
        [
            app("Notes"),
            folder("Notes"),
            file("Notes.txt"),
            file("notes-2024.md"),
        ]
    );
    assert!(person.core.search("", 50).is_empty());
}

#[test]
fn one_pick_puts_the_chosen_item_first_the_next_time_the_same_query_is_typed() {
    let person = Person::new();

    person.choose("notes", Kind::File, "notes-2024.md");

    assert_eq!(
        person.ranked("notes"),
        [
            file("notes-2024.md"),
            app("Notes"),
            folder("Notes"),
            file("Notes.txt"),
        ]
    );
}

#[test]
fn a_pick_counts_for_the_query_ignoring_case_accents_and_extra_spaces() {
    let person = Person::new();

    person.choose("  NOTES ", Kind::File, "notes-2024.md");

    assert_eq!(person.first("notes"), file("notes-2024.md"));
    assert_eq!(person.first("Nötes"), file("notes-2024.md"));
}

#[test]
fn a_pick_lifts_an_item_above_better_matches_only_for_the_query_it_was_chosen_for() {
    let person = Person::new();

    person.choose("notes", Kind::File, "notes-2024.md");

    assert_eq!(person.first("note"), app("Notes"));
    assert_eq!(person.first("no"), app("Notes"));
}

#[test]
fn the_item_chosen_last_for_a_query_comes_first_then_the_others_chosen_for_it() {
    let person = Person::new();

    person.choose("notes", Kind::File, "notes-2024.md");
    person.choose("notes", Kind::Folder, "Notes");

    assert_eq!(
        person.ranked("notes"),
        [
            folder("Notes"),
            file("notes-2024.md"),
            app("Notes"),
            file("Notes.txt"),
        ]
    );

    person.choose("notes", Kind::File, "notes-2024.md");

    assert_eq!(
        first_n(person.ranked("notes"), 2),
        [file("notes-2024.md"), folder("Notes")]
    );
}

#[test]
fn a_longer_query_inherits_a_pick_within_its_tier_only() {
    let person = Person::new();
    assert_eq!(
        person.ranked("tex"),
        [app("Tex"), app("TextEdit"), app("Tex Studio")]
    );

    person.choose("te", Kind::App, "Tex Studio");

    // Tex Studio leads the other names that start with "tex", but the app
    // named exactly "Tex" matches better and stays first.
    assert_eq!(
        person.ranked("tex"),
        [app("Tex"), app("Tex Studio"), app("TextEdit")]
    );
}

#[test]
fn the_longest_picked_beginning_of_a_query_counts_most() {
    let person = Person::new();

    person.choose("te", Kind::App, "Tex Studio");
    person.choose("t", Kind::App, "TextEdit");

    assert_eq!(
        person.ranked("tex"),
        [app("Tex"), app("Tex Studio"), app("TextEdit")]
    );
}

#[test]
fn a_shorter_query_does_not_inherit_a_pick() {
    let person = Person::new();
    // TextEdit is opened more often, so it would stay ahead of Tex Studio
    // unless a Pick lifted Tex Studio.
    person.open(Kind::App, "TextEdit");
    person.open(Kind::App, "TextEdit");

    person.choose("tex s", Kind::App, "Tex Studio");

    assert_eq!(
        person.ranked("tex"),
        [app("Tex"), app("TextEdit"), app("Tex Studio")]
    );
}

// Frecency.

#[test]
fn frecency_breaks_ties_within_a_tier() {
    let person = Person::new();
    assert_eq!(
        person.ranked("report"),
        [
            file("report-2024.pdf"),
            file("report-final.pdf"),
            file("quarterly report.pdf"),
        ]
    );

    person.choose("final", Kind::File, "report-final.pdf");

    assert_eq!(
        person.ranked("report"),
        [
            file("report-final.pdf"),
            file("report-2024.pdf"),
            file("quarterly report.pdf"),
        ]
    );
}

#[test]
fn frecency_never_lifts_an_item_above_a_better_match() {
    let person = Person::new();

    for _ in 0..20 {
        person.choose("quarterly", Kind::File, "quarterly report.pdf");
    }

    assert_eq!(
        person.ranked("report"),
        [
            file("report-2024.pdf"),
            file("report-final.pdf"),
            file("quarterly report.pdf"),
        ]
    );
}

#[test]
fn the_more_often_opened_comes_first_and_catching_up_overtakes_it() {
    let person = Person::new();

    for _ in 0..3 {
        person.open(Kind::File, "report-2024.pdf");
    }
    person.open(Kind::File, "report-final.pdf");
    assert_eq!(person.first("report"), file("report-2024.pdf"));

    for _ in 0..5 {
        person.open(Kind::File, "report-final.pdf");
    }
    assert_eq!(person.first("report"), file("report-final.pdf"));
}

#[test]
fn frecency_fades_with_time() {
    let person = Person::new();
    let long_ago = SystemTime::now() - Duration::from_secs(120 * 86_400);

    for minute in 0..6 {
        person.choose_at(
            "2024",
            Kind::File,
            "report-2024.pdf",
            long_ago + Duration::from_secs(60 * minute),
        );
    }
    person.choose("final", Kind::File, "report-final.pdf");

    // Six openings four months ago weigh less than one today.
    assert_eq!(person.first("report"), file("report-final.pdf"));
}

#[test]
fn opening_with_nothing_typed_counts_toward_frecency_but_is_no_pick() {
    let person = Person::new();

    person.open(Kind::File, "notes-2024.md");

    // Not lifted above the better matches for "notes", only ahead of the
    // other file that matches as well.
    assert_eq!(
        person.ranked("notes"),
        [
            app("Notes"),
            folder("Notes"),
            file("notes-2024.md"),
            file("Notes.txt"),
        ]
    );
}

// With nothing typed.

#[test]
fn with_nothing_typed_the_items_opened_most_are_listed_best_first() {
    let person = Person::new();

    person.open(Kind::App, "Safari");
    for _ in 0..3 {
        person.choose("term", Kind::App, "Terminal");
    }
    person.choose("budget", Kind::File, "budget-2025.xlsx");
    person.choose("budget", Kind::File, "budget-2025.xlsx");

    let listed = person.core.search("", 50);
    assert_eq!(
        listed
            .iter()
            .map(|result| (result.kind, result.name.clone()))
            .collect::<Vec<_>>(),
        [app("Terminal"), file("budget-2025.xlsx"), app("Safari")]
    );
    assert!(listed.iter().all(|result| result.tier.is_none()));
    assert_eq!(person.core.search("   ", 50).len(), 3);
    assert_eq!(person.core.search("", 2).len(), 2);
}

#[test]
fn a_hidden_item_is_listed_only_when_the_query_starts_with_a_dot() {
    let person = Person::new();

    for _ in 0..5 {
        person.choose(".zsh", Kind::File, ".zshrc");
    }

    assert!(person.core.search("", 50).is_empty());
    assert!(person.core.search("zsh", 50).is_empty());
    assert_eq!(person.first(".z"), file(".zshrc"));
}

// Affinity.

#[test]
fn affinity_starts_with_apps_ahead_and_a_couple_of_file_picks_do_not_change_it() {
    let person = Person::new();

    person.choose("budget", Kind::File, "budget-2025.xlsx");
    person.choose("invoice", Kind::File, "invoice-03.pdf");

    assert_eq!(person.ranked("pages"), [app("Pages"), folder("Pages")]);
    assert_eq!(
        person.ranked("vsc"),
        [app("Visual Studio Code"), file("vsc-settings.json")]
    );
}

#[test]
fn when_most_picks_are_files_and_folders_they_come_before_apps_within_a_tier() {
    let person = Person::new();

    person.choose("budget", Kind::File, "budget-2025.xlsx");
    person.choose("invoice", Kind::File, "invoice-03.pdf");
    person.choose("photo", Kind::File, "photo-strip.png");

    assert_eq!(person.ranked("pages"), [folder("Pages"), app("Pages")]);
    // Apps are no longer lifted above files and folders that match better.
    assert_eq!(
        person.ranked("vsc"),
        [file("vsc-settings.json"), app("Visual Studio Code")]
    );
}

#[test]
fn recent_app_picks_bring_apps_back_ahead() {
    let person = Person::new();
    for query in ["budget", "invoice", "photo"] {
        let name = person.ranked(query)[0].1.clone();
        person.choose(query, Kind::File, &name);
    }
    assert_eq!(person.first("pages"), folder("Pages"));

    for _ in 0..6 {
        person.choose("saf", Kind::App, "Safari");
    }

    assert_eq!(person.ranked("pages"), [app("Pages"), folder("Pages")]);
}

#[test]
fn an_app_picked_for_a_query_is_still_first_for_it_when_files_come_first() {
    let person = Person::new();
    for query in ["budget", "invoice", "photo", "budget"] {
        let name = person.ranked(query)[0].1.clone();
        person.choose(query, Kind::File, &name);
    }

    person.choose("vsc", Kind::App, "Visual Studio Code");

    assert_eq!(person.first("vsc"), app("Visual Studio Code"));
}

// Forgetting.

#[test]
fn a_forgotten_pick_no_longer_lifts_the_item_but_its_frecency_stays() {
    let person = Person::new();
    person.choose("notes", Kind::File, "notes-2024.md");
    let locator = person.locator(Kind::File, "notes-2024.md");

    assert!(person
        .core
        .forget_pick("notes", Kind::File, &locator)
        .unwrap());

    assert_eq!(
        person.ranked("notes"),
        [
            app("Notes"),
            folder("Notes"),
            file("notes-2024.md"),
            file("Notes.txt"),
        ]
    );
    assert!(!person
        .core
        .forget_pick("notes", Kind::File, &locator)
        .unwrap());
}

#[test]
fn forgetting_one_pick_keeps_the_others_for_the_same_query() {
    let person = Person::new();
    person.choose("notes", Kind::File, "notes-2024.md");
    person.choose("notes", Kind::Folder, "Notes");

    let locator = person.locator(Kind::Folder, "Notes");
    person
        .core
        .forget_pick("notes", Kind::Folder, &locator)
        .unwrap();

    assert_eq!(person.first("notes"), file("notes-2024.md"));
}

#[test]
fn forgetting_an_item_takes_it_off_the_list_shown_with_nothing_typed() {
    let person = Person::new();
    person.open(Kind::App, "Safari");
    person.choose("notes", Kind::File, "notes-2024.md");
    person.choose("tex", Kind::App, "Tex Studio");
    let locator = person.locator(Kind::File, "notes-2024.md");

    assert!(person.core.forget_item(Kind::File, &locator).unwrap());

    // Nothing learned about it is left: not its Frecency, nor its Picks.
    assert_eq!(person.ranked(""), [app("Tex Studio"), app("Safari")]);
    assert_eq!(person.ranked("notes"), ranked(&sample_core(), "notes"));
    assert!(!person
        .core
        .forget_pick("notes", Kind::File, &locator)
        .unwrap());
    // What was learned about the others stays.
    assert_eq!(person.first("tex"), app("Tex Studio"));
    assert!(!person.core.forget_item(Kind::File, &locator).unwrap());
}

#[test]
fn a_forgotten_item_stays_forgotten_after_a_restart() {
    let data = TempFolder::new("learning-forget-item");
    let before = learning_in(&data);
    before.open(Kind::App, "Safari");
    before.open(Kind::App, "Terminal");
    let terminal = before.locator(Kind::App, "Terminal");
    assert!(before.core.forget_item(Kind::App, &terminal).unwrap());
    drop(before);

    assert_eq!(learning_in(&data).ranked(""), [app("Safari")]);
}

#[test]
fn forgetting_everything_learned_brings_back_the_order_of_a_fresh_start() {
    let person = Person::new();
    let fresh = sample_core();
    for query in ["notes", "te", "budget", "invoice", "photo"] {
        let (kind, name) = person.ranked(query).pop().unwrap();
        person.choose(query, kind, &name);
    }

    person.core.forget_learned().unwrap();

    for query in ["notes", "tex", "pages", "vsc", "report", "t"] {
        assert_eq!(person.ranked(query), ranked(&fresh, query), "for {query:?}");
    }
    assert!(person.core.search("", 50).is_empty());
}

// Kept on the device.

/// The sample Core, keeping what it learns in `data`.
fn learning_in(data: &TempFolder) -> Person {
    let core = sample_core();
    core.set_data_directory(data.path());
    Person::using(core)
}

#[test]
fn what_is_learned_survives_a_restart() {
    let data = TempFolder::new("learning-restart");
    let before = learning_in(&data);
    before.choose("notes", Kind::File, "notes-2024.md");
    before.choose("te", Kind::App, "Tex Studio");
    before.choose("final", Kind::File, "report-final.pdf");
    let expected: Vec<_> = ["notes", "tex", "report", ""]
        .iter()
        .map(|query| before.ranked(query))
        .collect();
    drop(before);

    let after = learning_in(&data);

    let found: Vec<_> = ["notes", "tex", "report", ""]
        .iter()
        .map(|query| after.ranked(query))
        .collect();
    assert_eq!(found, expected);
    assert_eq!(after.first("notes"), file("notes-2024.md"));
}

#[test]
fn what_is_forgotten_stays_forgotten_after_a_restart() {
    let data = TempFolder::new("learning-forget");
    let before = learning_in(&data);
    before.choose("notes", Kind::File, "notes-2024.md");
    before.choose("tex", Kind::App, "Tex Studio");
    let locator = before.locator(Kind::File, "notes-2024.md");
    before
        .core
        .forget_pick("notes", Kind::File, &locator)
        .unwrap();
    drop(before);

    let after = learning_in(&data);
    assert_eq!(after.first("notes"), app("Notes"));
    assert_eq!(after.first("tex"), app("Tex Studio"));

    after.core.forget_learned().unwrap();
    drop(after);

    let again = learning_in(&data);
    assert_eq!(again.first("tex"), app("Tex"));
    assert!(again.core.search("", 50).is_empty());
}

#[test]
fn what_is_learned_is_kept_in_one_plain_text_file_in_the_data_directory() {
    let data = TempFolder::new("learning-file");
    let person = learning_in(&data);
    person.choose("notes", Kind::File, "notes-2024.md");

    // Beside it, the Query History the Pick's Query was recorded in.
    let mut files: Vec<String> = fs::read_dir(data.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    assert_eq!(files, ["learned.txt", "queries.txt"]);
    let text = fs::read_to_string(data.path().join("learned.txt")).unwrap();
    assert!(text.starts_with("Ferrolight learned ranking 1\n"), "{text}");
    assert!(text.contains("notes-2024.md"), "{text}");
    assert!(text.contains("notes"), "{text}");
}

#[test]
fn a_damaged_file_of_what_was_learned_is_ignored() {
    let data = TempFolder::new("learning-damaged");
    let before = learning_in(&data);
    before.choose("notes", Kind::File, "notes-2024.md");
    drop(before);
    let path = data.path().join("learned.txt");
    let text = fs::read_to_string(&path).unwrap();
    fs::write(&path, &text[..text.len() / 2]).unwrap();

    let after = learning_in(&data);
    assert_eq!(after.first("notes"), app("Notes"));

    after.choose("tex", Kind::App, "Tex Studio");
    drop(after);
    assert_eq!(learning_in(&data).first("tex"), app("Tex Studio"));
}

#[test]
fn without_a_data_directory_learning_works_but_is_not_kept() {
    let person = Person::new();

    person.choose("notes", Kind::File, "notes-2024.md");

    assert_eq!(person.first("notes"), file("notes-2024.md"));
    assert_eq!(Person::new().first("notes"), app("Notes"));
}

// Items that come and go.

#[test]
fn an_item_that_is_gone_is_not_listed_and_its_learning_returns_with_it() {
    let person = Person::new();
    person.choose("notes", Kind::File, "notes-2024.md");
    let path = at("Documents/notes-2024.md");

    assert!(person.core.remove_path(&path));
    assert_eq!(person.first("notes"), app("Notes"));
    assert!(person.core.search("", 50).is_empty());

    // Saved again at the same place, as an editor does by replacing the file.
    person.core.add_path(Kind::File, &path, changed(0));
    assert_eq!(person.first("notes"), file("notes-2024.md"));
    assert_eq!(person.ranked(""), [file("notes-2024.md")]);
}

#[test]
fn apps_listed_again_keep_what_was_learned_about_them() {
    let person = Person::new();
    person.choose("tex", Kind::App, "Tex Studio");

    person.core.replace(
        Kind::App,
        APPS.iter().rev().map(|name| Item {
            kind: Kind::App,
            name: (*name).to_string(),
            locator: app_locator(name),
        }),
    );

    assert_eq!(person.first("tex"), app("Tex Studio"));
}

// The bounded selection.

#[test]
fn an_item_opened_before_is_found_however_many_items_match_as_well() {
    let core = Core::new();
    for n in 0..200 {
        core.add_path(Kind::File, &at(&format!("report {n:03}.pdf")), changed(n));
    }
    core.add_path(Kind::File, &at("report old.pdf"), changed(900));
    let person = Person::using(core);

    person.choose("old", Kind::File, "report old.pdf");

    let found = person.core.search("report", 5);
    assert_eq!(found.len(), 5);
    assert_eq!(found[0].name, "report old.pdf");
    assert_eq!(found[1].name, "report 000.pdf");
}

#[test]
fn files_come_first_however_many_apps_match_better() {
    let core = Core::new();
    for n in 0..60 {
        core.add(Item {
            kind: Kind::App,
            name: format!("Pad {n:02}"),
            locator: app_locator(&format!("Pad {n:02}")),
        });
    }
    core.add_path(Kind::File, &at("pad.txt"), changed(1));
    for name in ["a.txt", "b.txt", "c.txt"] {
        core.add_path(Kind::File, &at(name), changed(1));
    }
    let person = Person::using(core);
    for name in ["a.txt", "b.txt", "c.txt"] {
        person.choose(name, Kind::File, name);
    }

    let found = person.core.search("pad", 10);
    assert_eq!(found.len(), 10);
    assert_eq!(found[0].name, "pad.txt");
}

#[test]
fn the_limit_holds_with_learned_items_and_picks_first() {
    let person = Person::new();
    person.choose("t", Kind::App, "Time Machine");
    for name in ["Terminal", "TextEdit", "Tex Studio"] {
        person.open(Kind::App, name);
    }

    let found = person.core.search("t", 2);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].name, "Time Machine");
}

#[test]
fn a_loose_match_opened_before_is_still_left_out_when_better_ones_exist() {
    let person = Person::new();
    for _ in 0..5 {
        person.choose("ripe", Kind::File, "ripe pears.txt");
    }

    // "rep" is in "ripe pears.txt" only loosely, and starts other names.
    assert_eq!(
        person.ranked("rep"),
        [
            file("report-2024.pdf"),
            file("report-final.pdf"),
            file("quarterly report.pdf"),
        ]
    );
}

#[test]
fn a_loose_match_picked_for_the_query_is_shown_first() {
    let person = Person::new();
    let pears = person.locator(Kind::File, "ripe pears.txt");

    // Chosen for "rep" when it was a loose match and nothing better was found.
    person
        .core
        .record_pick("rep", Kind::File, &pears, SystemTime::now())
        .unwrap();

    assert_eq!(
        person.ranked("rep"),
        [
            file("ripe pears.txt"),
            file("report-2024.pdf"),
            file("report-final.pdf"),
            file("quarterly report.pdf"),
        ]
    );
}

// What is learned is bounded.

#[test]
fn at_most_a_thousand_items_are_remembered_and_the_least_used_go_first() {
    let core = Core::new();
    for n in 0..1100 {
        core.add_path(Kind::File, &at(&format!("item {n:04}.txt")), changed(1));
    }
    let person = Person::using(core);
    for n in 0..1100 {
        let locator = at(&format!("item {n:04}.txt"));
        person
            .core
            .record_pick("", Kind::File, &locator.to_string_lossy(), person.tick())
            .unwrap();
    }

    let listed = person.core.search("", 5000);
    assert_eq!(listed.len(), 1000);
    assert_eq!(listed[0].name, "item 1099.txt");
    assert!(listed.iter().all(|result| result.name != "item 0000.txt"));
}

#[test]
fn at_most_a_thousand_picks_are_remembered_and_the_oldest_go_first() {
    let person = Person::new();
    let notes = person.locator(Kind::File, "Notes.txt");
    for n in 0..1100 {
        person
            .core
            .record_pick(&format!("q{n}"), Kind::File, &notes, person.tick())
            .unwrap();
    }
    person.choose("notes", Kind::File, "notes-2024.md");

    let forget = |query: &str| person.core.forget_pick(query, Kind::File, &notes).unwrap();
    assert!(!forget("q0"), "the oldest Pick is forgotten");
    assert!(!forget("q100"));
    assert!(forget("q1099"), "a newer one is kept");
    assert_eq!(person.first("notes"), file("notes-2024.md"));
}

// The fixed rule, checked over many choices.

/// SplitMix64, so every run makes the same choices.
struct Generator(u64);

impl Generator {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

#[test]
fn learning_never_lifts_a_worse_match_except_by_a_pick_for_the_exact_query() {
    let queries = [
        "t", "te", "tex", "n", "no", "notes", "re", "report", "p", "pa", "pages", "v", "vsc", "s",
        "d", "doc", "b", "i", "q",
    ];
    for seed in 0..8 {
        let person = Person::new();
        let fresh = sample_core();
        let mut generator = Generator(seed);
        for _ in 0..40 {
            let query = queries[generator.below(queries.len())];
            let found = person.core.search(query, 500);
            if found.is_empty() {
                continue;
            }
            let chosen = &found[generator.below(found.len())];
            person
                .core
                .record_pick(query, chosen.kind, &chosen.locator, person.tick())
                .unwrap();
        }
        for query in queries {
            let found = person.core.search(query, 500);
            let unpicked: Vec<&SearchResult> = found
                .iter()
                .filter(|result| result.why.picked != Some(Picked::ThisQuery))
                .collect();
            // Picks for this Query come first, all of them.
            assert!(
                found[..found.len() - unpicked.len()]
                    .iter()
                    .all(|result| result.why.picked == Some(Picked::ThisQuery)),
                "seed {seed}, {query:?}: Picks first"
            );
            let files_first = unpicked
                .iter()
                .any(|result| result.why.order == KindOrder::FilesFirst);
            for pair in unpicked.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                let same_group = (a.kind == Kind::App) == (b.kind == Kind::App);
                if same_group || files_first {
                    assert!(
                        a.tier <= b.tier,
                        "seed {seed}, {query:?}: {} ({:?}) above {} ({:?})",
                        a.name,
                        a.tier,
                        b.name,
                        b.tier
                    );
                }
            }
            // Learning changes the order, never what is found, beyond Loose
            // matches picked for this very Query.
            let mut learned: Vec<(Kind, String)> = unpicked
                .iter()
                .map(|result| (result.kind, result.name.clone()))
                .collect();
            let mut usual: Vec<(Kind, String)> = ranked(&fresh, query)
                .into_iter()
                .filter(|item| {
                    !found.iter().any(|result| {
                        result.why.picked == Some(Picked::ThisQuery)
                            && (result.kind, &result.name) == (item.0, &item.1)
                    })
                })
                .collect();
            learned.sort_by_key(|(kind, name)| (format!("{kind:?}"), name.clone()));
            usual.sort_by_key(|(kind, name)| (format!("{kind:?}"), name.clone()));
            assert_eq!(learned, usual, "seed {seed}, {query:?}: the same Items");
        }
    }
}

// Why a Result is where it is: the reasons the core keeps for each, which the
// tests above use to check the fixed rule.

#[test]
fn a_result_ranked_by_how_well_it_matches_alone_has_no_other_reason() {
    let person = Person::new();

    let safari = person.result("saf", Kind::App, "Safari");
    assert_eq!(safari.why.picked, None);
    assert!(!safari.why.opened_before);
    assert_eq!(safari.why.order, KindOrder::Usual);
}

#[test]
fn a_result_first_because_of_a_pick_says_so() {
    let person = Person::new();
    person.choose("notes", Kind::File, "notes-2024.md");

    let picked = person.result("notes", Kind::File, "notes-2024.md");
    assert_eq!(picked.why.picked, Some(Picked::ThisQuery));
    assert!(picked.why.opened_before);
}

#[test]
fn a_result_lifted_by_a_pick_for_a_shorter_query_says_so() {
    let person = Person::new();
    person.choose("te", Kind::App, "Tex Studio");

    let inherited = person.result("tex", Kind::App, "Tex Studio");
    assert_eq!(
        inherited.why.picked,
        Some(Picked::ShorterQuery("te".to_string()))
    );
}

#[test]
fn a_result_opened_before_says_so() {
    let person = Person::new();
    person.open(Kind::File, "report-final.pdf");

    let opened = person.result("report", Kind::File, "report-final.pdf");
    assert!(opened.why.opened_before);
    assert_eq!(opened.why.picked, None);
    let listed = person.core.search("", 1).remove(0);
    assert!(listed.why.opened_before);
    assert_eq!(listed.tier, None);
}

#[test]
fn an_app_above_files_that_match_better_says_apps_come_first() {
    let person = Person::new();

    let lifted = person.result("vsc", Kind::App, "Visual Studio Code");
    assert_eq!(lifted.why.order, KindOrder::AppsFirst);
    // An app with no better file below it was lifted above nothing.
    assert_eq!(
        person.result("saf", Kind::App, "Safari").why.order,
        KindOrder::Usual
    );
}

#[test]
fn results_ordered_by_affinity_for_files_say_so() {
    let person = Person::new();
    for query in ["budget", "invoice", "photo"] {
        let name = person.ranked(query)[0].1.clone();
        person.choose(query, Kind::File, &name);
    }

    let pages = person.result("pages", Kind::Folder, "Pages");
    assert_eq!(pages.why.order, KindOrder::FilesFirst);
    let app = person.result("pages", Kind::App, "Pages");
    assert_eq!(app.why.order, KindOrder::FilesFirst);
}

// The three people the design is for.

#[test]
fn someone_who_opens_the_same_tool_many_times_a_day_finds_it_first() {
    let person = Person::new();
    for _ in 0..30 {
        person.choose("term", Kind::App, "Terminal");
    }
    person.choose("tex", Kind::App, "TextEdit");

    assert_eq!(person.first("term"), app("Terminal"));
    // Shorter Queries: the tool leads the names that match as well...
    assert_eq!(person.first("t"), app("Terminal"));
    assert_eq!(person.first("te"), app("Terminal"));
    // ...and is listed first with nothing typed.
    assert_eq!(person.ranked("")[0], app("Terminal"));
    // What they once chose for a Query of its own still comes first for it.
    assert_eq!(person.first("tex"), app("TextEdit"));
}

#[test]
fn someone_who_opens_something_different_every_time_keeps_the_usual_order() {
    let person = Person::new();
    let fresh = sample_core();
    let choices: [(&str, Kind, &str); 5] = [
        ("budget", Kind::File, "budget-2025.xlsx"),
        ("invoice", Kind::File, "invoice-03.pdf"),
        ("saf", Kind::App, "Safari"),
        ("time", Kind::App, "Time Machine"),
        ("groc", Kind::File, "Groceries.txt"),
    ];
    for (query, kind, name) in choices {
        person.choose(query, kind, name);
    }

    // Each comes back first for its own Query.
    for (query, kind, name) in choices {
        assert_eq!(person.first(query), (kind, name.to_string()));
    }
    // A Query that finds none of them is ranked exactly as before.
    for query in ["notes", "report", "pages", "vsc", "tex"] {
        assert_eq!(person.ranked(query), ranked(&fresh, query), "for {query:?}");
    }
}

#[test]
fn someone_who_wants_the_file_and_not_the_app_gets_files_first() {
    let person = Person::new();
    person.choose("notes", Kind::File, "Notes.txt");
    person.choose("budget", Kind::File, "budget-2025.xlsx");
    person.choose("invoice", Kind::File, "invoice-03.pdf");

    assert_eq!(person.first("notes"), file("Notes.txt"));
    // Files and folders before apps that match as well...
    assert_eq!(person.first("pages"), folder("Pages"));
    // ...and before apps that match worse.
    assert_eq!(person.first("vsc"), file("vsc-settings.json"));
    // An app that matches better is still above them.
    assert_eq!(
        person.ranked("safari"),
        [app("Safari"), file("safari-bookmarks.html")]
    );
}
