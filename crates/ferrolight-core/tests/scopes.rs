//! Scopes: a Query narrowed to one Kind, or to files of one type, and what a
//! Scope with nothing after it lists. Also settings pages as Items. Observed
//! through `Core::search_in` and `Core::search`.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use ferrolight_core::{Core, FileType, Item, Kind, KindOrder, Scope};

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

fn changed(days: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_750_000_000 - days * 86_400)
}

const APPS: &[&str] = &[
    "Safari",
    "Photos",
    "Photo Booth",
    "Music",
    "QuickTime Player",
    "Preview",
    "Pages",
];

const SETTINGS_PAGES: &[&str] = &[
    "Displays",
    "Sound",
    "Wi-Fi",
    "Desktop & Dock",
    "Privacy & Security",
];

/// Folders (ending in `/`) and files, with how many days ago each changed.
const FILES: &[(&str, u64)] = &[
    ("Movies/", 30),
    ("Movies/holiday.mp4", 3),
    ("Movies/HOLIDAY clip.MOV", 1),
    ("Pictures/", 30),
    ("Pictures/holiday.jpg", 2),
    ("Pictures/photo booth.PNG", 4),
    ("Pictures/display settings.png", 5),
    ("Music/", 30),
    ("Music/holiday mix.mp3", 6),
    ("Documents/", 30),
    ("Documents/holiday plan.pdf", 7),
    ("Documents/holiday budget.xlsx", 8),
    ("Documents/holiday.pages", 9),
    ("Documents/notes.txt", 10),
    ("Documents/mp4", 11),
    ("Documents/archive.zip", 12),
    ("Documents/.secret plan.pdf", 1),
    ("Documents/holiday.mp4/", 13),
    ("Holiday/", 14),
    ("Downloads/", 30),
    ("Downloads/sound.wav", 15),
];

fn app(name: &str) -> Item {
    Item {
        kind: Kind::App,
        name: name.to_string(),
        locator: format!("/Applications/{name}.app"),
    }
}

fn settings_page(name: &str) -> Item {
    Item {
        kind: Kind::SettingsPage,
        name: name.to_string(),
        locator: format!("x-apple.systempreferences:{name}"),
    }
}

fn sample_core() -> Core {
    let core = Core::new();
    core.replace(Kind::App, APPS.iter().map(|name| app(name)));
    core.replace(
        Kind::SettingsPage,
        SETTINGS_PAGES.iter().map(|name| settings_page(name)),
    );
    for (relative, days) in FILES {
        match relative.strip_suffix('/') {
            Some(folder) => core.add_path(Kind::Folder, &at(folder), changed(*days)),
            None => core.add_path(Kind::File, &at(relative), changed(*days)),
        }
    }
    core
}

fn found(core: &Core, query: &str, scope: Option<Scope>) -> Vec<(Kind, String)> {
    core.search_in(query, scope, 500)
        .into_iter()
        .map(|result| (result.kind, result.name))
        .collect()
}

fn kinds_and_names(pairs: &[(Kind, &str)]) -> Vec<(Kind, String)> {
    pairs
        .iter()
        .map(|(kind, name)| (*kind, name.to_string()))
        .collect()
}

/// The Locator of the Item of `kind` named `name`.
fn locator(core: &Core, kind: Kind, name: &str) -> String {
    core.search(name, 500)
        .into_iter()
        .find(|result| result.kind == kind && result.name == name)
        .unwrap_or_else(|| panic!("no {kind:?} {name:?}"))
        .locator
}

fn open(core: &Core, kind: Kind, name: &str, minutes_ago: u64) {
    let locator = locator(core, kind, name);
    let at = SystemTime::now() - Duration::from_secs(60 * minutes_ago);
    core.record_pick("", kind, &locator, at).unwrap();
}

#[test]
fn without_a_scope_every_kind_is_found() {
    let core = sample_core();

    let found = found(&core, "holiday", None);

    for kind in [Kind::File, Kind::Folder] {
        assert!(
            found.iter().any(|(k, _)| *k == kind),
            "{kind:?} in {found:?}"
        );
    }
    assert_eq!(found.len(), 9, "{found:?}");
}

#[test]
fn the_apps_scope_finds_only_apps() {
    let core = sample_core();

    assert_eq!(
        found(&core, "photo", Some(Scope::Apps)),
        kinds_and_names(&[(Kind::App, "Photos"), (Kind::App, "Photo Booth")])
    );
}

#[test]
fn the_settings_scope_finds_only_settings_pages() {
    let core = sample_core();

    assert_eq!(
        found(&core, "sound", Some(Scope::SettingsPages)),
        kinds_and_names(&[(Kind::SettingsPage, "Sound")])
    );
    assert_eq!(
        found(&core, "d", Some(Scope::SettingsPages)),
        kinds_and_names(&[
            (Kind::SettingsPage, "Displays"),
            (Kind::SettingsPage, "Desktop & Dock"),
            // Only inside a word.
            (Kind::SettingsPage, "Sound"),
        ])
    );
}

#[test]
fn the_files_scope_finds_files_and_never_folders() {
    let core = sample_core();

    let found = found(&core, "holiday", Some(Scope::Files));

    assert_eq!(found.len(), 7, "{found:?}");
    assert!(
        found.iter().all(|(kind, _)| *kind == Kind::File),
        "{found:?}"
    );
}

#[test]
fn the_folders_scope_finds_folders_even_one_named_like_a_video() {
    let core = sample_core();

    assert_eq!(
        found(&core, "holiday", Some(Scope::Folders)),
        kinds_and_names(&[(Kind::Folder, "Holiday"), (Kind::Folder, "holiday.mp4")])
    );
}

#[test]
fn a_file_type_scope_goes_by_the_extension_in_any_case() {
    let core = sample_core();

    assert_eq!(
        found(&core, "holiday", Some(Scope::FileType(FileType::Video))),
        kinds_and_names(&[
            (Kind::File, "HOLIDAY clip.MOV"),
            (Kind::File, "holiday.mp4"),
        ])
    );
    assert_eq!(
        found(&core, "g", Some(Scope::FileType(FileType::Image))),
        kinds_and_names(&[
            (Kind::File, "holiday.jpg"),
            (Kind::File, "photo booth.PNG"),
            (Kind::File, "display settings.png"),
        ])
    );
    assert_eq!(
        found(&core, "o", Some(Scope::FileType(FileType::Audio))),
        kinds_and_names(&[(Kind::File, "holiday mix.mp3"), (Kind::File, "sound.wav")])
    );
    assert_eq!(
        found(&core, "holiday", Some(Scope::FileType(FileType::Document))),
        kinds_and_names(&[
            (Kind::File, "holiday plan.pdf"),
            (Kind::File, "holiday budget.xlsx"),
            (Kind::File, "holiday.pages"),
        ])
    );
}

#[test]
fn a_name_that_only_ends_like_a_type_without_a_dot_is_not_of_that_type() {
    let core = sample_core();

    assert_eq!(
        found(&core, "mp4", Some(Scope::FileType(FileType::Video))),
        kinds_and_names(&[(Kind::File, "holiday.mp4")])
    );
    assert_eq!(
        found(&core, "mp4", Some(Scope::Files)),
        kinds_and_names(&[(Kind::File, "mp4"), (Kind::File, "holiday.mp4")])
    );
}

#[test]
fn a_scope_keeps_hidden_names_hidden_unless_the_query_starts_with_a_dot() {
    let core = sample_core();
    let documents = Some(Scope::FileType(FileType::Document));

    assert!(!found(&core, "plan", documents).contains(&(Kind::File, ".secret plan.pdf".into())));
    assert_eq!(
        found(&core, ".sec", documents),
        kinds_and_names(&[(Kind::File, ".secret plan.pdf")])
    );
}

#[test]
fn loose_matches_in_a_scope_are_shown_when_nothing_in_the_scope_matches_better() {
    let core = sample_core();

    // "hdy" starts nothing, but is in order in "holiday": only loose matches,
    // and the video Scope still shows its own.
    assert_eq!(
        found(&core, "hdy", Some(Scope::FileType(FileType::Video))),
        kinds_and_names(&[
            (Kind::File, "HOLIDAY clip.MOV"),
            (Kind::File, "holiday.mp4"),
        ])
    );
}

#[test]
fn what_was_learned_never_brings_an_item_into_a_scope_it_is_not_in() {
    let core = sample_core();
    open(&core, Kind::File, "holiday.mp4", 1);
    let folder = locator(&core, Kind::Folder, "Holiday");
    core.record_pick("holiday", Kind::Folder, &folder, SystemTime::now())
        .unwrap();

    assert_eq!(
        found(&core, "holiday", Some(Scope::Files))[0],
        (Kind::File, "holiday.mp4".to_string())
    );
    assert!(!found(&core, "holiday", Some(Scope::Files))
        .iter()
        .any(|(kind, _)| *kind == Kind::Folder));
    assert_eq!(found(&core, "hol", Some(Scope::Apps)), []);
    // Without a Scope, the folder picked for "holiday" is first.
    assert_eq!(
        found(&core, "holiday", None)[0],
        (Kind::Folder, "Holiday".to_string())
    );
}

// Settings pages.

#[test]
fn settings_pages_are_found_by_an_ordinary_query_with_their_own_kind() {
    let core = sample_core();

    let results = core.search("wi", 50);

    assert_eq!(results[0].kind, Kind::SettingsPage);
    assert_eq!(results[0].name, "Wi-Fi");
    assert_eq!(results[0].locator, "x-apple.systempreferences:Wi-Fi");
}

#[test]
fn settings_pages_rank_like_apps_above_files_that_match_as_well_or_better() {
    let core = sample_core();

    assert_eq!(
        found(&core, "displ", None),
        kinds_and_names(&[
            (Kind::SettingsPage, "Displays"),
            (Kind::File, "display settings.png"),
        ])
    );
}

/// A core with the apps and settings pages named, and nothing else.
fn apps_and_settings_pages(apps: &[&str], pages: &[&str]) -> Core {
    let core = Core::new();
    core.replace(Kind::App, apps.iter().map(|name| app(name)));
    core.replace(
        Kind::SettingsPage,
        pages.iter().map(|name| settings_page(name)),
    );
    core
}

#[test]
fn an_app_ranks_above_a_settings_page_whose_whole_name_is_the_query() {
    // #125: "vpn" is the settings page's whole name, and only the start of a
    // word in the app's; the app still comes first.
    let core = apps_and_settings_pages(&["NordVPN"], &["VPN"]);

    for query in ["vpn", "vp", "v"] {
        assert_eq!(
            found(&core, query, None),
            kinds_and_names(&[(Kind::App, "NordVPN"), (Kind::SettingsPage, "VPN")]),
            "{query}"
        );
    }
}

#[test]
fn an_app_lifted_above_a_settings_page_that_matches_better_says_apps_come_first() {
    let core = apps_and_settings_pages(&["NordVPN", "Safari"], &["VPN", "Sound"]);

    let results = core.search("vpn", 50);
    assert_eq!(results[0].name, "NordVPN");
    assert_eq!(results[0].why.order, KindOrder::AppsFirst);
    assert_eq!(results[1].why.order, KindOrder::Usual);
    // An app with no better match below it was lifted above nothing.
    assert_eq!(core.search("saf", 50)[0].why.order, KindOrder::Usual);
}

#[test]
fn an_app_is_found_first_even_when_settings_pages_matching_better_would_fill_the_limit() {
    let core = apps_and_settings_pages(&["NordVPN"], &["VPN", "VPN 2", "VPN 3"]);

    let first = core.search("vpn", 1);
    assert_eq!(first.len(), 1);
    assert_eq!(
        (first[0].kind, first[0].name.as_str()),
        (Kind::App, "NordVPN")
    );
}

#[test]
fn within_a_tier_apps_come_before_settings_pages_even_with_longer_names() {
    // Both begin with "displ"; the settings page's name is shorter.
    let core = apps_and_settings_pages(&["DisplayBuddy"], &["Displays"]);

    assert_eq!(
        found(&core, "displ", None),
        kinds_and_names(&[
            (Kind::App, "DisplayBuddy"),
            (Kind::SettingsPage, "Displays"),
        ])
    );
}

#[test]
fn an_app_matching_only_inside_a_word_stays_below_a_settings_page_that_matches_by_name() {
    // "vpn" is inside "Privpn", not at the start of a word: the app ranks by
    // Tier, below the settings page.
    let core = apps_and_settings_pages(&["Privpn"], &["VPN"]);

    assert_eq!(
        found(&core, "vpn", None),
        kinds_and_names(&[(Kind::SettingsPage, "VPN"), (Kind::App, "Privpn")])
    );
}

#[test]
fn a_settings_page_picked_for_the_query_comes_first_above_the_app() {
    let core = apps_and_settings_pages(&["NordVPN"], &["VPN"]);
    let vpn = locator(&core, Kind::SettingsPage, "VPN");

    core.record_pick("vpn", Kind::SettingsPage, &vpn, SystemTime::now())
        .unwrap();

    assert_eq!(
        found(&core, "vpn", None),
        kinds_and_names(&[(Kind::SettingsPage, "VPN"), (Kind::App, "NordVPN")])
    );
}

#[test]
fn the_settings_scope_still_finds_a_settings_page_an_app_would_rank_above() {
    let core = apps_and_settings_pages(&["NordVPN"], &["VPN"]);

    assert_eq!(
        found(&core, "vpn", Some(Scope::SettingsPages)),
        kinds_and_names(&[(Kind::SettingsPage, "VPN")])
    );
    assert_eq!(
        found(&core, "vpn", Some(Scope::Apps)),
        kinds_and_names(&[(Kind::App, "NordVPN")])
    );
}

#[test]
fn replacing_the_apps_keeps_the_settings_pages_and_the_other_way_round() {
    let core = sample_core();

    core.replace(Kind::App, [app("Terminal")]);
    assert_eq!(
        found(&core, "", Some(Scope::Apps)),
        kinds_and_names(&[(Kind::App, "Terminal")])
    );
    assert_eq!(found(&core, "", Some(Scope::SettingsPages)).len(), 5);

    core.replace(Kind::SettingsPage, [settings_page("Battery")]);
    assert_eq!(
        found(&core, "", Some(Scope::SettingsPages)),
        kinds_and_names(&[(Kind::SettingsPage, "Battery")])
    );
    assert_eq!(
        found(&core, "", Some(Scope::Apps)),
        kinds_and_names(&[(Kind::App, "Terminal")])
    );
}

#[test]
fn a_settings_page_chosen_before_is_remembered_like_an_app() {
    let core = sample_core();
    let sound = locator(&core, Kind::SettingsPage, "Sound");

    core.record_pick("s", Kind::SettingsPage, &sound, SystemTime::now())
        .unwrap();

    assert_eq!(
        found(&core, "s", None)[0],
        (Kind::SettingsPage, "Sound".to_string())
    );
    assert_eq!(
        found(&core, "", None),
        kinds_and_names(&[(Kind::SettingsPage, "Sound")])
    );
}

// A Scope with nothing after it.

#[test]
fn a_scope_with_nothing_typed_lists_its_apps_opened_most_first_then_alphabetically() {
    let core = sample_core();
    open(&core, Kind::App, "QuickTime Player", 3);
    open(&core, Kind::App, "Safari", 2);
    open(&core, Kind::App, "Safari", 1);

    assert_eq!(
        found(&core, "", Some(Scope::Apps)),
        kinds_and_names(&[
            (Kind::App, "Safari"),
            (Kind::App, "QuickTime Player"),
            (Kind::App, "Music"),
            (Kind::App, "Pages"),
            (Kind::App, "Photo Booth"),
            (Kind::App, "Photos"),
            (Kind::App, "Preview"),
        ])
    );
    assert_eq!(found(&core, "  ", Some(Scope::Apps)).len(), 7);
    assert_eq!(core.search_in("", Some(Scope::Apps), 3).len(), 3);
}

#[test]
fn a_scope_with_nothing_typed_lists_its_files_opened_most_first_then_most_recent() {
    let core = sample_core();
    open(&core, Kind::File, "holiday budget.xlsx", 1);

    assert_eq!(
        found(&core, "", Some(Scope::FileType(FileType::Document))),
        kinds_and_names(&[
            (Kind::File, "holiday budget.xlsx"),
            (Kind::File, "holiday plan.pdf"),
            (Kind::File, "holiday.pages"),
            (Kind::File, "notes.txt"),
        ])
    );
    assert_eq!(
        found(&core, "", Some(Scope::Folders)),
        kinds_and_names(&[
            (Kind::Folder, "holiday.mp4"),
            (Kind::Folder, "Holiday"),
            // Changed the same day: shorter names first, then alphabetical.
            (Kind::Folder, "Music"),
            (Kind::Folder, "Movies"),
            (Kind::Folder, "Pictures"),
            (Kind::Folder, "Documents"),
            (Kind::Folder, "Downloads"),
        ])
    );
    assert_eq!(core.search_in("", Some(Scope::Files), 2).len(), 2);
}

#[test]
fn with_nothing_typed_and_no_scope_only_what_was_opened_is_listed() {
    let core = sample_core();
    assert!(core.search_in("", None, 50).is_empty());

    open(&core, Kind::File, "notes.txt", 1);

    assert_eq!(
        found(&core, "", None),
        kinds_and_names(&[(Kind::File, "notes.txt")])
    );
}
