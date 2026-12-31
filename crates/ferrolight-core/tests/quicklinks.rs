//! Quicklinks: Items that open an address, found by their name or their
//! Keyword, with the words typed after it (ADR 0019). Observed through `Core`.

mod support;

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use ferrolight_core::{Core, FileType, Item, Kind, Quicklink, Scope, SearchResult, Tier};
use support::TempFolder;

fn home() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\Users\me")
    } else {
        PathBuf::from("/home/me")
    }
}

fn link(name: &str, keyword: Option<&str>, locator: &str) -> Quicklink {
    Quicklink {
        name: name.to_string(),
        keyword: keyword.map(str::to_string),
        locator: locator.to_string(),
        takes_words: locator.contains("{query}"),
    }
}

const GOOGLE: &str = "https://www.google.com/search?q={query}";
const STANDUP: &str = "https://notes.example/standup";

fn quicklinks() -> Vec<Quicklink> {
    vec![
        link("Google", Some("g"), GOOGLE),
        link("Wikipedia", Some("w"), "https://en.wikipedia.org/{query}"),
        link("GitHub", Some("gh"), "https://github.com/search?q={query}"),
        link("Daily notes", Some("standup"), STANDUP),
        link("Team chat", None, "slack://channel?id=C1"),
    ]
}

fn item(kind: Kind, name: &str) -> Item {
    Item {
        kind,
        name: name.to_string(),
        locator: format!("/Applications/{name}.app"),
    }
}

fn core() -> Core {
    let core = Core::new();
    core.replace(
        Kind::App,
        ["Word", "Standup Timer", "Gopher Go"].map(|name| item(Kind::App, name)),
    );
    core.replace(Kind::Command, [item(Kind::Command, "Go to sleep")]);
    core.replace_quicklinks(quicklinks());
    let changed = SystemTime::UNIX_EPOCH + Duration::from_secs(1_750_000_000);
    core.add_path(Kind::Folder, &home(), changed);
    core.add_path(Kind::File, &home().join("g rust notes.md"), changed);
    core.add_path(Kind::File, &home().join("google bill.pdf"), changed);
    core
}

fn names(results: &[SearchResult]) -> Vec<&str> {
    results.iter().map(|result| result.name.as_str()).collect()
}

/// The name and words of the first Result for `query`.
fn first(core: &Core, query: &str) -> (String, Option<String>) {
    let first = core.search(query, 50).into_iter().next();
    first.map_or_else(Default::default, |first| (first.name, first.words))
}

fn with_words(name: &str, words: &str) -> (String, Option<String>) {
    (name.to_string(), Some(words.to_string()))
}

#[test]
fn a_keyword_a_space_and_a_character_put_the_quicklink_first_with_the_words() {
    let core = core();

    let results = core.search("g r", 50);
    // "Gopher Go" has a g and an r in it.
    assert_eq!(names(&results), ["Google", "g rust notes.md", "Gopher Go"]);
    let google = &results[0];
    assert_eq!(google.kind, Kind::Quicklink);
    assert_eq!(google.words.as_deref(), Some("r"));
    assert_eq!(google.keyword.as_deref(), Some("g"));
    assert_eq!(google.locator, GOOGLE);
    assert_eq!(google.tier, None);
    assert!(google.why.by_keyword);
    assert_eq!(results[1].words, None);

    // The words are kept as typed, but for the space around them.
    assert_eq!(
        first(&core, "  G  Rust  É/x "),
        with_words("Google", "Rust  É/x")
    );
    assert_eq!(first(&core, "gh rust"), with_words("GitHub", "rust"));
}

#[test]
fn a_keyword_alone_waits_for_its_words_below_the_apps() {
    let core = core();
    for query in ["w", "w "] {
        let results = core.search(query, 50);
        assert_eq!(names(&results)[..2], ["Word", "Wikipedia"], "{query:?}");
        assert_eq!(results[1].words, None);
        assert_eq!(results[1].tier, Some(Tier::ExactName), "by its Keyword");
        assert!(!results[1].why.by_keyword);
    }
    // Among the settings pages and Commands, which match worse here.
    let results = core.search("g", 50);
    assert_eq!(
        names(&results)[..4],
        ["Gopher Go", "Google", "GitHub", "Go to sleep"]
    );
}

#[test]
fn the_keyword_of_a_quicklink_without_words_puts_it_above_apps_once_whole() {
    let core = core();
    for query in ["standup", "StandUp", "standup "] {
        let results = core.search(query, 50);
        assert_eq!(names(&results), ["Daily notes", "Standup Timer"]);
        assert_eq!(results[0].words, None);
        assert!(results[0].why.by_keyword);
    }
    let results = core.search("stand", 50);
    assert_eq!(names(&results), ["Standup Timer", "Daily notes"]);
    // It takes no words.
    assert_eq!(first(&core, "standup t").0, "Standup Timer");
}

#[test]
fn a_quicklink_is_found_by_its_name_too() {
    let core = core();
    let results = core.search("goo", 50);
    assert_eq!(names(&results), ["Google", "google bill.pdf"]);
    assert_eq!(results[0].tier, Some(Tier::NamePrefix));
    assert_eq!(first(&core, "chat").0, "Team chat");
    assert_eq!(core.search("chat", 50)[0].keyword, None);
}

#[test]
fn only_a_pick_for_this_very_query_comes_before_a_keyword() {
    let core = core();
    let file = home().join("g rust notes.md");
    let now = SystemTime::now();
    core.record_pick("g rust", Kind::File, file.to_str().unwrap(), now)
        .unwrap();
    assert_eq!(
        names(&core.search("g rust", 50)),
        ["g rust notes.md", "Google"]
    );
    assert_eq!(
        names(&core.search("g rust n", 50)),
        ["Google", "g rust notes.md"],
        "a Pick for a shorter Query does not"
    );
    assert_eq!(names(&core.search("g rust", 1)), ["g rust notes.md"]);
    assert_eq!(names(&core.search("g rust n", 1)), ["Google"]);
    assert!(core.search("g rust", 0).is_empty());
}

#[test]
fn a_keyword_picked_for_itself_keeps_the_order_of_the_picks() {
    let core = core();
    let day = Duration::from_secs(86_400);
    let now = SystemTime::now();
    core.record_pick("standup", Kind::Quicklink, STANDUP, now - day)
        .unwrap();
    let timer = "/Applications/Standup Timer.app";
    assert_eq!(names(&core.search("standup", 50))[0], "Daily notes");
    core.record_pick("standup", Kind::App, timer, now).unwrap();
    let results = core.search("standup", 50);
    assert_eq!(names(&results), ["Standup Timer", "Daily notes"]);
    assert!(results[1].why.by_keyword);
}

#[test]
fn an_app_added_after_the_quicklinks_does_not_mix_them_up() {
    let core = core();
    core.add(item(Kind::App, "Maps"));
    assert_eq!(first(&core, "maps").0, "Maps");
    assert_eq!(first(&core, "gh rust"), with_words("GitHub", "rust"));
    assert_eq!(
        core.search_correcting("mapps", None, 50).results[0].name,
        "Maps"
    );
}

#[test]
fn a_quicklink_is_listed_once() {
    let core = core();
    core.replace_quicklinks(vec![link("G Rust", Some("g"), GOOGLE)]);
    let results = core.search("g rust", 50);
    assert_eq!(names(&results), ["G Rust", "g rust notes.md"]);
    assert_eq!(results[0].words.as_deref(), Some("rust"));
}

#[test]
fn of_two_with_the_same_keyword_the_first_counts() {
    let core = core();
    core.replace_quicklinks(vec![
        link("One", Some("x"), "https://one.example/{query}"),
        link("Two", Some("X"), "https://two.example/{query}"),
    ]);
    assert_eq!(names(&core.search("x y", 50)), ["One"]);
}

#[test]
fn a_keyword_in_any_script_is_matched() {
    let core = core();
    core.replace_quicklinks(vec![
        link("Nepali", Some("नेपाल"), "https://ne.example/{query}"),
        link("Écoute", Some("É"), "https://fr.example/{query}"),
    ]);
    assert_eq!(first(&core, "नेपाल क"), with_words("Nepali", "क"));
    assert_eq!(first(&core, "é la"), with_words("Écoute", "la"));
}

#[test]
fn the_scope_lists_every_quicklink_and_nothing_else() {
    let core = core();
    let scope = Some(Scope::Quicklinks);
    let all = core.search_in("", scope, 50);
    assert_eq!(
        names(&all),
        ["Daily notes", "GitHub", "Google", "Team chat", "Wikipedia"]
    );
    assert!(all.iter().all(|result| result.kind == Kind::Quicklink));
    assert_eq!(names(&core.search_in("goo", scope, 50)), ["Google"]);
    assert_eq!(
        names(&core.search_in("standup", scope, 50)),
        ["Daily notes"]
    );
    let results = core.search_in("g rust", scope, 50);
    assert_eq!(names(&results), ["Google"]);
    assert_eq!(results[0].words.as_deref(), Some("rust"));

    for other in [Scope::Apps, Scope::SettingsPages, Scope::Files] {
        for query in ["", "g", "g rust", "standup"] {
            let results = core.search_in(query, Some(other), 50);
            let quicklink = results.iter().find(|r| r.kind == Kind::Quicklink);
            assert_eq!(quicklink, None, "{other:?} {query:?}");
        }
    }
}

#[test]
fn the_scopes_of_quicklinks_and_of_videos_never_mix() {
    let core = core();
    let changed = SystemTime::UNIX_EPOCH + Duration::from_secs(1_750_000_000);
    core.add_path(Kind::File, &home().join("google talk.mov"), changed);
    let videos = Some(Scope::FileType(FileType::Video));
    for query in ["", "goo", "g rust"] {
        let quicklinks = core.search_in(query, Some(Scope::Quicklinks), 50);
        assert!(!quicklinks.is_empty(), "{query:?}");
        assert!(quicklinks.iter().all(|r| r.kind == Kind::Quicklink));
        assert!(core
            .search_in(query, videos, 50)
            .iter()
            .all(|r| r.kind == Kind::File));
    }
    assert_eq!(
        names(&core.search_in("goo", videos, 50)),
        ["google talk.mov"]
    );
}

#[test]
fn a_quicklink_whose_name_starts_with_a_dot_is_found_and_listed_like_any_other() {
    let core = core();
    let docs = "https://learn.example/{query}";
    core.replace_quicklinks(vec![link(".NET docs", Some("net"), docs)]);
    assert_eq!(
        names(&core.search_in("", Some(Scope::Quicklinks), 50)),
        [".NET docs"]
    );
    assert_eq!(names(&core.search("net do", 50)), [".NET docs"]);
    assert_eq!(names(&core.search("docs", 50)), [".NET docs"]);
    core.record_pick("", Kind::Quicklink, docs, SystemTime::now())
        .unwrap();
    assert_eq!(names(&core.search("", 50)), [".NET docs"]);
}

#[test]
fn a_quicklink_to_a_settings_page_leaves_that_page_learned() {
    let core = core();
    let display = Item {
        kind: Kind::SettingsPage,
        name: "Display".to_string(),
        locator: "ms-settings:display".to_string(),
    };
    core.replace(Kind::SettingsPage, [display.clone()]);
    core.replace_quicklinks(vec![link("Screen", None, &display.locator)]);
    let now = SystemTime::now();
    core.record_pick("dis", Kind::SettingsPage, &display.locator, now)
        .unwrap();
    assert_eq!(names(&core.search("", 50)), ["Display"]);
    core.record_pick("scr", Kind::Quicklink, &display.locator, now)
        .unwrap();
    let mut both = core.search("", 50);
    both.sort_by_key(|result| result.name.clone());
    assert_eq!(names(&both), ["Display", "Screen"]);
}

#[test]
fn other_items_listed_again_keep_the_quicklinks_and_the_other_way_round() {
    let core = core();
    core.replace(Kind::App, [item(Kind::App, "Safari")]);
    assert_eq!(first(&core, "g rust"), with_words("Google", "rust"));
    core.replace_quicklinks(Vec::new());
    assert_eq!(names(&core.search("g rust", 50)), ["g rust notes.md"]);
    assert_eq!(first(&core, "saf").0, "Safari");
    assert_eq!(first(&core, "go to").0, "Go to sleep");
}

#[test]
fn a_keyword_with_words_is_never_corrected() {
    let core = core();
    core.replace(Kind::App, [item(Kind::App, "Calendar")]);
    let found = core.search_correcting("g calender", None, 50);
    assert_eq!(found.correction, None);
    assert_eq!(names(&found.results), ["Google"]);

    // Without a Keyword it is, by the Quicklinks' names and Keywords too.
    let found = core.search_correcting("gogle", None, 50);
    assert_eq!(found.correction.as_deref(), Some("google"));
    let found = core.search_correcting("standpu", None, 50);
    assert_eq!(found.correction.as_deref(), Some("standup"));
    assert_eq!(names(&found.results), ["Daily notes"]);
}

#[test]
fn a_correction_never_makes_a_keyword_of_what_was_not_one() {
    let core = core();
    core.replace_quicklinks(vec![link("Search", Some("google"), GOOGLE)]);
    core.replace(Kind::App, [item(Kind::App, "Google Earth")]);
    let found = core.search_correcting("gogle earth", None, 50);
    assert_eq!(found.correction.as_deref(), Some("google earth"));
    assert_eq!(names(&found.results)[0], "Google Earth");
    assert!(found.results.iter().all(|result| result.words.is_none()));
}

#[test]
fn a_quicklink_chosen_with_words_grows_in_frecency_and_the_words_are_kept_nowhere() {
    let folder = TempFolder::new("quicklink-words");
    let open = || {
        let core = core();
        core.set_data_directory(folder.path());
        core
    };
    let opened = open();
    opened
        .record_pick("", Kind::Quicklink, GOOGLE, SystemTime::now())
        .unwrap();

    for core in [opened, open()] {
        let opened: Vec<_> = core.search("", 50);
        assert_eq!(names(&opened), ["Google"]);
        assert!(core.suggestions("", 10).is_empty());
        assert_eq!(names(&core.search("gi", 50))[0], "GitHub");
        // Used before, so ahead of what matches as well.
        core.replace_quicklinks(vec![
            link("Goo", None, "https://goo.example/"),
            link("Google", Some("g"), GOOGLE),
        ]);
        assert_eq!(names(&core.search("go", 50))[..2], ["Gopher Go", "Google"]);
    }
}

#[test]
fn a_quicklink_found_without_words_is_learned_like_any_item() {
    let folder = TempFolder::new("quicklink-learned");
    let core = core();
    core.set_data_directory(folder.path());
    let now = SystemTime::now();
    core.record_pick(
        "w",
        Kind::Quicklink,
        "https://en.wikipedia.org/{query}",
        now,
    )
    .unwrap();
    assert_eq!(names(&core.search("w", 50))[..2], ["Wikipedia", "Word"]);

    let again = self::core();
    again.set_data_directory(folder.path());
    assert_eq!(names(&again.search("w", 50))[..2], ["Wikipedia", "Word"]);
    assert_eq!(again.suggestions("", 10), Vec::<String>::new());
    assert!(again
        .forget_item(Kind::Quicklink, "https://en.wikipedia.org/{query}")
        .unwrap());
    assert_eq!(names(&again.search("w", 50))[..2], ["Word", "Wikipedia"]);
}
