//! Commands: Items that perform an action when chosen, such as locking the
//! screen. The interface hands them to the core, which finds, ranks and learns
//! about them as it does apps. Observed through `Core`.

mod support;

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use ferrolight_core::{Core, Item, Kind, Scope};
use support::TempFolder;

fn home() -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(r"C:\Users\me")
    } else {
        PathBuf::from("/home/me")
    }
}

fn changed(days: u64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(1_750_000_000 - days * 86_400)
}

const COMMANDS: &[(&str, &str)] = &[
    ("Lock Screen", "lock-screen"),
    ("Sleep", "sleep"),
    ("Restart", "restart"),
    ("Shut Down", "shut-down"),
    ("Empty Trash", "empty-trash"),
    ("Toggle Dark Mode", "toggle-dark-mode"),
];

fn command(name: &str, locator: &str) -> Item {
    Item {
        kind: Kind::Command,
        name: name.to_string(),
        locator: locator.to_string(),
    }
}

fn commands() -> impl Iterator<Item = Item> {
    COMMANDS
        .iter()
        .map(|(name, locator)| command(name, locator))
}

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
    core.replace(Kind::App, ["Safari", "Lockdown Browser"].map(app));
    core.replace(
        Kind::SettingsPage,
        ["Lock Screen", "Displays"].map(settings_page),
    );
    core.replace(Kind::Command, commands());
    core.add_path(Kind::Folder, &home(), changed(30));
    core.add_path(Kind::Folder, &home().join("restart"), changed(2));
    core.add_path(Kind::File, &home().join("sleep log.txt"), changed(1));
    core.add_path(Kind::File, &home().join("shutdown notes.md"), changed(3));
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

#[test]
fn a_command_is_found_by_an_ordinary_query_with_its_own_kind_and_locator() {
    let core = sample_core();

    let results = core.search("empty", 50);

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].kind, Kind::Command);
    assert_eq!(results[0].name, "Empty Trash");
    assert_eq!(results[0].locator, "empty-trash");
}

#[test]
fn a_command_is_found_by_any_word_of_its_name_and_by_its_initials() {
    let core = sample_core();

    assert_eq!(
        found(&core, "dark", None),
        kinds_and_names(&[(Kind::Command, "Toggle Dark Mode")])
    );
    assert_eq!(
        found(&core, "tdm", None),
        kinds_and_names(&[(Kind::Command, "Toggle Dark Mode")])
    );
    assert_eq!(
        found(&core, "trash", None),
        kinds_and_names(&[(Kind::Command, "Empty Trash")])
    );
}

#[test]
fn commands_rank_like_apps_above_files_and_folders_that_match_as_well_or_better() {
    let core = sample_core();

    // "restart" names the folder exactly, and the Command too: the Command,
    // like an app, comes first.
    assert_eq!(
        found(&core, "restart", None),
        kinds_and_names(&[(Kind::Command, "Restart"), (Kind::Folder, "restart")])
    );
    // The Command matches by its whole name, the file by a prefix.
    assert_eq!(
        found(&core, "sleep", None),
        kinds_and_names(&[(Kind::Command, "Sleep"), (Kind::File, "sleep log.txt")])
    );
    // "shut" begins the Command's name and the file's.
    assert_eq!(
        found(&core, "shut", None)[0],
        (Kind::Command, "Shut Down".to_string())
    );
}

#[test]
fn a_command_ranks_below_apps_and_among_settings_pages_by_tier() {
    let core = sample_core();

    assert_eq!(
        found(&core, "lock", None),
        kinds_and_names(&[
            // All three begin with "lock": the app first, though its name is
            // longer, then the settings page and the Command, shorter names
            // first.
            (Kind::App, "Lockdown Browser"),
            (Kind::SettingsPage, "Lock Screen"),
            (Kind::Command, "Lock Screen"),
        ])
    );
}

#[test]
fn an_app_ranks_above_a_command_whose_whole_name_is_the_query() {
    let core = Core::new();
    core.replace(Kind::App, ["Sleep Timer"].map(app));
    core.replace(Kind::Command, commands());

    assert_eq!(
        found(&core, "sleep", None),
        kinds_and_names(&[(Kind::App, "Sleep Timer"), (Kind::Command, "Sleep")])
    );
}

#[test]
fn replacing_the_commands_keeps_the_apps_and_settings_pages_and_the_other_way_round() {
    let core = sample_core();

    core.replace(Kind::Command, [command("Sleep", "sleep")]);
    assert_eq!(
        found(&core, "s", None)
            .into_iter()
            .filter(|(kind, _)| *kind == Kind::Command)
            .collect::<Vec<_>>(),
        kinds_and_names(&[(Kind::Command, "Sleep")])
    );
    assert_eq!(found(&core, "", Some(Scope::Apps)).len(), 2);
    assert_eq!(found(&core, "", Some(Scope::SettingsPages)).len(), 2);

    core.replace(Kind::App, [app("Terminal")]);
    core.replace(Kind::SettingsPage, [settings_page("Battery")]);
    assert_eq!(
        found(&core, "sleep", None),
        kinds_and_names(&[(Kind::Command, "Sleep"), (Kind::File, "sleep log.txt")])
    );
}

#[test]
fn no_scope_lists_the_commands() {
    let core = sample_core();

    for scope in [
        Scope::Apps,
        Scope::SettingsPages,
        Scope::Files,
        Scope::Folders,
    ] {
        for query in ["", "lock", "restart", "sleep"] {
            assert!(
                found(&core, query, Some(scope))
                    .iter()
                    .all(|(kind, _)| *kind != Kind::Command),
                "{scope:?} {query:?}"
            );
        }
    }
}

#[test]
fn a_command_chosen_before_is_remembered_like_an_app_and_after_a_restart() {
    let data = TempFolder::new("commands-learned");
    let before = sample_core();
    before.set_data_directory(data.path());

    before
        .record_pick("lock", Kind::Command, "lock-screen", SystemTime::now())
        .unwrap();
    let expected = kinds_and_names(&[
        (Kind::Command, "Lock Screen"),
        (Kind::App, "Lockdown Browser"),
        (Kind::SettingsPage, "Lock Screen"),
    ]);
    assert_eq!(found(&before, "lock", None), expected);
    assert_eq!(
        found(&before, "", None),
        kinds_and_names(&[(Kind::Command, "Lock Screen")])
    );
    drop(before);

    let after = sample_core();
    after.set_data_directory(data.path());
    assert_eq!(found(&after, "lock", None), expected);
    assert_eq!(
        found(&after, "", None),
        kinds_and_names(&[(Kind::Command, "Lock Screen")])
    );
}

#[test]
fn a_command_no_longer_handed_over_is_no_longer_listed_for_what_was_learned() {
    let core = sample_core();
    core.record_pick("", Kind::Command, "empty-trash", SystemTime::now())
        .unwrap();
    assert_eq!(
        found(&core, "", None),
        kinds_and_names(&[(Kind::Command, "Empty Trash")])
    );

    core.replace(Kind::Command, [command("Sleep", "sleep")]);

    assert!(found(&core, "", None).is_empty());
}

/// The Commands as the Windows app names them, in Windows' sentence case.
const WINDOWS_COMMANDS: &[(&str, &str)] = &[
    ("Lock", "lock"),
    ("Sleep", "sleep"),
    ("Restart", "restart"),
    ("Shut down", "shut-down"),
    ("Empty Recycle Bin", "empty-recycle-bin"),
    ("Toggle dark mode", "toggle-dark-mode"),
];

/// A core with the Windows app's Commands, and the Settings page Windows
/// names "Lock screen", as the Windows app hands them over.
fn windows_core() -> Core {
    let core = Core::new();
    core.replace(
        Kind::SettingsPage,
        [("Lock screen", "ms-settings:lockscreen")].map(|(name, locator)| Item {
            kind: Kind::SettingsPage,
            name: name.to_string(),
            locator: locator.to_string(),
        }),
    );
    core.replace(
        Kind::Command,
        WINDOWS_COMMANDS
            .iter()
            .map(|(name, locator)| command(name, locator)),
    );
    core
}

#[test]
fn the_windows_commands_are_found_by_their_words_and_initials() {
    let core = windows_core();

    // "Lock" is the whole name of the Command, and only begins the Settings page's.
    assert_eq!(
        found(&core, "lock", None),
        kinds_and_names(&[(Kind::Command, "Lock"), (Kind::SettingsPage, "Lock screen"),])
    );
    assert_eq!(
        found(&core, "recycle", None),
        kinds_and_names(&[(Kind::Command, "Empty Recycle Bin")])
    );
    assert_eq!(
        found(&core, "dark", None),
        kinds_and_names(&[(Kind::Command, "Toggle dark mode")])
    );
    assert_eq!(
        found(&core, "sd", None),
        kinds_and_names(&[(Kind::Command, "Shut down")])
    );
    assert_eq!(
        found(&core, "shut down", None),
        kinds_and_names(&[(Kind::Command, "Shut down")])
    );
}
