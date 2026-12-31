//! The Keyword of any Item: typed whole it puts the Item first, and in part it
//! matches as a second name (ADR 0020). Observed through `Core`.

mod support;

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use ferrolight_core::{Core, Item, Keyword, Kind, Picked, Quicklink, Scope, SearchResult, Tier};

fn home() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\Users\me")
    } else {
        PathBuf::from("/home/me")
    }
}

fn path(name: &str) -> String {
    home().join(name).to_str().unwrap().to_string()
}

fn item(kind: Kind, name: &str) -> Item {
    Item {
        kind,
        name: name.to_string(),
        locator: locator(name),
    }
}

fn locator(name: &str) -> String {
    format!("/Applications/{name}.app")
}

fn keyword(kind: Kind, locator: &str, keyword: &str) -> Keyword {
    Keyword {
        kind,
        locator: locator.to_string(),
        keyword: keyword.to_string(),
    }
}

fn changed() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_750_000_000)
}

fn core() -> Core {
    let core = Core::new();
    core.replace(
        Kind::App,
        ["PS Remote", "Adobe Photoshop", "Notes"].map(|name| item(Kind::App, name)),
    );
    core.replace(Kind::SettingsPage, [item(Kind::SettingsPage, "Displays")]);
    core.replace(Kind::Command, [item(Kind::Command, "Lock screen")]);
    core.replace_quicklinks(vec![Quicklink {
        name: "Google".to_string(),
        keyword: Some("g".to_string()),
        locator: "https://www.google.com/search?q={query}".to_string(),
        takes_words: true,
    }]);
    core.add_path(Kind::Folder, &home(), changed());
    core.add_path(Kind::File, &home().join("budget 2026.xlsx"), changed());
    core.add_path(Kind::File, &home().join("reports of ps.txt"), changed());
    core.add_path(Kind::File, &home().join(".zshrc"), changed());
    core.add_path(Kind::Folder, &home().join("Work"), changed());
    core.set_keywords(vec![
        keyword(Kind::App, &locator("Adobe Photoshop"), "ps"),
        keyword(Kind::SettingsPage, &locator("Displays"), "mon"),
        keyword(Kind::Command, &locator("Lock screen"), "zz"),
        keyword(Kind::File, &path("budget 2026.xlsx"), "Géld"),
        keyword(Kind::File, &path(".zshrc"), "shellrc"),
        keyword(Kind::Folder, &path("Work"), "job"),
        keyword(Kind::App, &locator("Removed"), "gone"),
    ]);
    core
}

fn names(results: &[SearchResult]) -> Vec<&str> {
    results.iter().map(|result| result.name.as_str()).collect()
}

fn first(core: &Core, query: &str) -> SearchResult {
    core.search(query, 50)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("nothing for {query:?}"))
}

#[test]
fn a_whole_keyword_puts_its_item_first_whatever_its_kind() {
    let core = core();
    // "PS Remote" starts with it, and is an app too.
    let results = core.search("ps", 50);
    assert_eq!(names(&results)[..2], ["Adobe Photoshop", "PS Remote"]);
    assert!(results[0].why.by_keyword);
    assert_eq!(results[0].tier, Some(Tier::ExactName));
    assert_eq!(results[0].keyword.as_deref(), Some("ps"));
    assert_eq!(results[0].words, None);
    assert_eq!(results[1].keyword, None);

    for (query, kind, name) in [
        ("mon", Kind::SettingsPage, "Displays"),
        ("zz", Kind::Command, "Lock screen"),
        ("geld", Kind::File, "budget 2026.xlsx"),
        ("GÉLD ", Kind::File, "budget 2026.xlsx"),
        ("job", Kind::Folder, "Work"),
        ("shellrc", Kind::File, ".zshrc"),
    ] {
        let first = first(&core, query);
        assert_eq!((first.kind, first.name.as_str()), (kind, name), "{query:?}");
        assert!(first.why.by_keyword, "{query:?}");
    }
    assert_eq!(names(&core.search("ps", 1)), ["Adobe Photoshop"]);
    assert!(core.search("ps", 0).is_empty());
}

#[test]
fn part_of_a_keyword_matches_as_a_second_name() {
    let core = core();
    let results = core.search("jo", 50);
    assert_eq!(names(&results), ["Work"]);
    assert_eq!(results[0].tier, Some(Tier::NamePrefix));
    assert!(!results[0].why.by_keyword);
    assert_eq!(results[0].keyword.as_deref(), Some("job"));
    // Among the apps, by its Tier: both start with it, and a shorter name is first.
    assert_eq!(
        names(&core.search("p", 50))[..2],
        ["PS Remote", "Adobe Photoshop"]
    );
}

#[test]
fn an_item_is_still_found_by_its_name_and_listed_once() {
    let core = core();
    for query in ["photoshop", "ps"] {
        let results = core.search(query, 50);
        let times = results.iter().filter(|r| r.name == "Adobe Photoshop");
        assert_eq!(times.count(), 1, "{query:?}");
    }
    let by_name = first(&core, "adobe");
    assert_eq!(by_name.keyword.as_deref(), Some("ps"));
    assert!(!by_name.why.by_keyword);
}

#[test]
fn a_keyword_counts_only_when_it_is_all_that_is_typed() {
    let core = core();
    let results = core.search("ps remote", 50);
    assert_eq!(names(&results), ["PS Remote"]);
    assert!(core.search("ps holiday", 50).is_empty());
}

#[test]
fn a_keyword_goes_before_a_pick() {
    let core = core();
    core.record_pick("ps", Kind::App, &locator("PS Remote"), SystemTime::now())
        .unwrap();
    let results = core.search("ps", 50);
    assert_eq!(names(&results)[..2], ["Adobe Photoshop", "PS Remote"]);
    assert_eq!(results[1].why.picked, Some(Picked::ThisQuery));
}

#[test]
fn an_item_found_only_by_its_keyword_is_ranked_by_what_is_learned_too() {
    let core = core();
    core.set_keywords(vec![
        keyword(Kind::App, &locator("Notes"), "xy1"),
        keyword(Kind::App, &locator("Adobe Photoshop"), "xy2"),
    ]);
    assert_eq!(names(&core.search("xy", 50)), ["Notes", "Adobe Photoshop"]);
    let photoshop = locator("Adobe Photoshop");
    core.record_pick("", Kind::App, &photoshop, SystemTime::now())
        .unwrap();
    let results = core.search("xy", 50);
    assert_eq!(names(&results), ["Adobe Photoshop", "Notes"]);
    assert!(results[0].why.opened_before);
    assert!(first(&core, "xy2").why.opened_before);
}

#[test]
fn the_keyword_of_an_item_that_is_gone_finds_nothing_until_it_is_back() {
    let core = core();
    assert!(core.search("gone", 50).is_empty());
    assert!(core.item_at(Kind::App, &locator("Removed")).is_none());
    core.add(item(Kind::App, "Removed"));
    assert_eq!(first(&core, "gone").name, "Removed");

    let budget = home().join("budget 2026.xlsx");
    core.remove_path(&budget);
    assert!(core.search("geld", 50).is_empty());
    core.add_path(Kind::File, &budget, changed());
    assert_eq!(first(&core, "geld").name, "budget 2026.xlsx");
    // A folder of that name is another Item.
    core.remove_path(&budget);
    core.add_path(Kind::Folder, &budget, changed());
    assert!(core.search("geld", 50).is_empty());
}

#[test]
fn an_item_is_gone_only_once_those_of_its_kind_are_listed() {
    let app = locator("Notes");
    let file = path("budget 2026.xlsx");
    let items = [
        (Kind::App, app.as_str()),
        (Kind::App, "/nowhere"),
        (Kind::File, file.as_str()),
        (Kind::Folder, file.as_str()),
        (Kind::Command, "never handed over"),
    ];
    let core = core();
    assert_eq!(core.are_gone(&items), [false, true, false, true, true]);
    assert_eq!(Core::new().are_gone(&items), [false; 5]);
}

#[test]
fn a_keyword_works_within_a_scope_that_lists_its_item() {
    let core = core();
    let in_apps = core.search_in("ps", Some(Scope::Apps), 50);
    assert_eq!(names(&in_apps)[0], "Adobe Photoshop");
    assert!(in_apps[0].why.by_keyword);
    let in_files = core.search_in("ps", Some(Scope::Files), 50);
    assert_eq!(names(&in_files), ["reports of ps.txt"]);
    assert_eq!(
        names(&core.search_in("job", Some(Scope::Folders), 50)),
        ["Work"]
    );
    assert!(core.search_in("job", Some(Scope::Files), 50).is_empty());
}

#[test]
fn a_typo_in_a_keyword_is_corrected() {
    let core = core();
    let found = core.search_correcting("shelrc", None, 50);
    assert_eq!(found.correction.as_deref(), Some("shellrc"));
    assert_eq!(names(&found.results), [".zshrc"]);
}

#[test]
fn a_quicklink_and_an_item_keep_their_own_keywords() {
    let core = core();
    let google = first(&core, "g rust");
    assert_eq!(
        (google.name.as_str(), google.words.as_deref()),
        ("Google", Some("rust"))
    );
    // Set again, as when the settings are read again, the old ones are forgotten.
    core.set_keywords(vec![keyword(Kind::App, &locator("Notes"), "n")]);
    assert!(!first(&core, "ps").why.by_keyword);
    assert!(first(&core, "n").why.by_keyword);
}

#[test]
fn an_item_is_looked_up_by_where_it_is() {
    let core = core();
    let photoshop = core
        .item_at(Kind::App, &locator("Adobe Photoshop"))
        .unwrap();
    assert_eq!(photoshop.name, "Adobe Photoshop");
    assert_eq!(photoshop.keyword.as_deref(), Some("ps"));
    assert_eq!(photoshop.tier, None);
    assert!(core.item_at(Kind::Command, &locator("Notes")).is_none());
    let file = core.item_at(Kind::File, &path("budget 2026.xlsx")).unwrap();
    assert_eq!(file.locator, path("budget 2026.xlsx"));
    let google = "https://www.google.com/search?q={query}";
    assert_eq!(
        core.item_at(Kind::Quicklink, google).unwrap().name,
        "Google"
    );
}
