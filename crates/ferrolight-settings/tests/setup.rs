//! First-run setup: whether it is due on this computer, kept in the data
//! folder beside the settings file but never in it, so a settings file copied
//! to another computer still leads to setup there.

mod support;

use std::fs;

use ferrolight_settings::{finish_setup, setup_due, SettingsFile, Value};
use support::TempFolder;

#[test]
fn setup_is_due_in_a_new_data_folder() {
    let folder = TempFolder::new("setup-new");

    assert!(setup_due(folder.path()));
}

#[test]
fn setup_is_due_in_a_data_folder_that_does_not_exist_yet() {
    let folder = TempFolder::new("setup-missing");

    assert!(setup_due(&folder.path().join("not yet made")));
}

#[test]
fn finishing_setup_is_remembered_in_the_data_folder() {
    let folder = TempFolder::new("setup-finish");

    finish_setup(folder.path()).unwrap();

    assert!(!setup_due(folder.path()));
    assert!(!setup_due(folder.path()), "reading it changes nothing");
}

#[test]
fn finishing_setup_makes_the_data_folder_if_there_is_none() {
    let folder = TempFolder::new("setup-make");
    let data = folder.path().join("Ferrolight");

    finish_setup(&data).unwrap();

    assert!(!setup_due(&data));
}

#[test]
fn finishing_setup_twice_is_the_same_as_once() {
    let folder = TempFolder::new("setup-twice");

    finish_setup(folder.path()).unwrap();
    finish_setup(folder.path()).unwrap();

    assert!(!setup_due(folder.path()));
}

#[test]
fn finishing_setup_leaves_the_settings_file_as_it_was() {
    let original = "# Mine\n[general]\nstart_at_login = true\n";
    let folder = TempFolder::with_settings("setup-keep", original);

    finish_setup(folder.path()).unwrap();

    assert_eq!(folder.settings_text(), original);
}

#[test]
fn a_settings_file_copied_to_another_computer_still_leads_to_setup_there() {
    let old = TempFolder::new("setup-old-mac");
    let mut file = SettingsFile::load(old.path());
    file.set("general.start_at_login", Value::Bool(true))
        .unwrap();
    file.set("clipboard.keep_history", Value::Bool(true))
        .unwrap();
    finish_setup(old.path()).unwrap();

    let new = TempFolder::with_settings("setup-new-mac", &old.settings_text());

    assert!(setup_due(new.path()));
    let copied = SettingsFile::load(new.path());
    assert!(copied.settings().start_at_login, "the answers come along");
    assert_eq!(copied.settings().keep_clipboard_history, Some(true));
}

#[test]
fn an_install_from_before_setup_existed_has_setup_due_once() {
    let folder = TempFolder::with_settings(
        "setup-existing",
        "[general]\nhotkey = \"cmd+space\"\n[clipboard]\nkeep_history = false\n",
    );

    assert!(setup_due(folder.path()));
    finish_setup(folder.path()).unwrap();
    assert!(!setup_due(folder.path()));
}

#[test]
fn the_record_says_what_it_is_for_whoever_opens_the_data_folder() {
    let folder = TempFolder::new("setup-text");

    finish_setup(folder.path()).unwrap();

    let names: Vec<String> = fs::read_dir(folder.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name != "settings.toml")
        .collect();
    assert_eq!(names, ["setup-finished"]);
    let text = fs::read_to_string(folder.path().join("setup-finished")).unwrap();
    assert!(text.contains("first-run setup"), "{text}");
    assert!(text.contains("Delete this file"), "{text}");
}
