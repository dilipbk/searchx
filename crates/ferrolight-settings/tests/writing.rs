//! Changing a setting: only that line changes, and a file Ferrolight cannot
//! read is never written over.

mod support;

use std::fs;

use ferrolight_settings::{SearchEngine, SetError, Settings, SettingsFile, Theme, Value};
use support::{option, TempFolder};

#[test]
fn changing_a_setting_changes_only_its_value_and_keeps_comments_and_unknown_lines() {
    let original = "# My settings\n\n[general]\ntheme = \"light\" # bright rooms\nstart_at_login = true\n\n[web]\n# The engine I like.\nsearch_engine = \"google\"   # for now\nfuture_setting = 1\n";
    let folder = TempFolder::with_settings("keep", original);
    let mut file = SettingsFile::load(folder.path());

    file.set("web.search_engine", Value::Text("Brave".into()))
        .unwrap();

    assert_eq!(
        folder.settings_text(),
        original.replace("search_engine = \"google\"", "search_engine = \"brave\"")
    );
    assert_eq!(file.settings().search_engine, SearchEngine::Brave);
}

#[test]
fn a_setting_not_in_the_file_is_added_to_its_table() {
    let folder = TempFolder::with_settings("add", "[general]\ntheme = \"dark\"\n");
    let mut file = SettingsFile::load(folder.path());

    file.set("general.start_at_login", Value::Bool(true))
        .unwrap();
    file.set("clipboard.keep_history", Value::Bool(true))
        .unwrap();

    let reread = SettingsFile::load(folder.path());
    assert!(reread.problems().is_empty(), "{:?}", reread.problems());
    assert!(reread.settings().start_at_login);
    assert_eq!(reread.settings().theme, Theme::Dark);
    assert_eq!(reread.settings().keep_clipboard_history, Some(true));
    assert!(folder
        .settings_text()
        .starts_with("[general]\ntheme = \"dark\"\n"));
}

#[test]
fn every_kind_of_value_is_written_and_read_back() {
    let folder = TempFolder::new("kinds");
    let mut file = SettingsFile::load(folder.path());

    file.set("general.hotkey", Value::Text("cmd+shift+space".into()))
        .unwrap();
    file.set("clipboard.keep_days", Value::Number(90)).unwrap();
    file.set(
        "files.excluded_folders",
        Value::List(vec!["~/node_modules".into(), "/tmp".into()]),
    )
    .unwrap();
    file.set("privacy.download_exchange_rates", Value::Bool(false))
        .unwrap();
    file.set("general.show_preview", Value::Bool(true)).unwrap();

    let reread = SettingsFile::load(folder.path());
    assert!(reread.problems().is_empty(), "{:?}", reread.problems());
    assert_eq!(reread.settings(), file.settings());
    assert_eq!(reread.settings().hotkey, file.settings().hotkey);
    assert_eq!(reread.settings().clipboard_keep_days, 90);
    assert_eq!(
        reread.settings().excluded_folders,
        ["~/node_modules", "/tmp"]
    );
    assert!(!reread.settings().download_exchange_rates);
    assert!(reread.settings().show_preview);
    assert!(
        folder.settings_text().contains("# The search engine"),
        "the written file's comments are kept"
    );
}

#[test]
fn a_value_ferrolight_cannot_use_is_refused_and_nothing_is_written() {
    let folder = TempFolder::new("refused");
    let mut file = SettingsFile::load(folder.path());
    let before = folder.settings_text();

    assert!(matches!(
        file.set("general.colour", Value::Bool(true)),
        Err(SetError::UnknownKey)
    ));
    assert!(matches!(
        file.set("general.theme", Value::Bool(true)),
        Err(SetError::WrongType)
    ));
    assert!(matches!(
        file.set("general.theme", Value::Text("purple".into())),
        Err(SetError::Invalid(_))
    ));
    assert!(matches!(
        file.set("clipboard.keep_days", Value::Number(366)),
        Err(SetError::Invalid(_))
    ));
    assert!(matches!(
        file.set(
            "files.indexed_folders",
            Value::List(vec!["relative".into()])
        ),
        Err(SetError::Invalid(_))
    ));
    assert!(matches!(
        file.set("general.hotkey", Value::Text("Space".into())),
        Err(SetError::Invalid(_))
    ));

    assert_eq!(folder.settings_text(), before);
    assert_eq!(file.settings(), &Settings::default());
}

#[test]
fn a_damaged_file_is_never_written_over() {
    let damaged = "[general\ntheme = \"dark\"\n";
    let folder = TempFolder::with_settings("damaged", damaged);
    let mut file = SettingsFile::load(folder.path());

    let result = file.set("general.theme", Value::Text("light".into()));

    assert!(matches!(result, Err(SetError::Damaged)));
    assert_eq!(folder.settings_text(), damaged);
}

#[test]
fn a_change_made_in_an_editor_since_loading_is_kept_when_another_setting_changes() {
    let folder = TempFolder::new("editor");
    let mut file = SettingsFile::load(folder.path());
    let edited = folder
        .settings_text()
        .replace("theme = \"system\"", "theme = \"dark\"");
    fs::write(folder.settings_path(), edited).unwrap();

    file.set("web.search_engine", Value::Text("ecosia".into()))
        .unwrap();

    assert_eq!(file.settings().theme, Theme::Dark);
    assert_eq!(file.settings().search_engine, SearchEngine::Ecosia);
    assert!(folder.settings_text().contains("theme = \"dark\""));
}

#[test]
fn a_damaged_file_found_when_changing_a_setting_is_reported() {
    let folder = TempFolder::new("damaged-later");
    let mut file = SettingsFile::load(folder.path());
    fs::write(folder.settings_path(), "theme = \n").unwrap();

    let result = file.set("general.theme", Value::Text("light".into()));

    assert!(matches!(result, Err(SetError::Damaged)));
    assert!(file.is_damaged());
    assert_eq!(file.problems().len(), 1);
}

#[test]
fn reloading_reads_the_file_again() {
    let folder = TempFolder::new("reload");
    let mut file = SettingsFile::load(folder.path());
    fs::write(folder.settings_path(), "[general]\ntheme = \"light\"\n").unwrap();

    file.reload();

    assert_eq!(file.settings().theme, Theme::Light);
}

#[test]
fn resetting_keeps_the_old_file_beside_and_writes_the_defaults() {
    let damaged = "this is not toml";
    let folder = TempFolder::with_settings("reset", damaged);
    let mut file = SettingsFile::load(folder.path());

    file.reset().unwrap();

    assert!(!file.is_damaged());
    assert!(file.problems().is_empty());
    assert_eq!(file.settings(), &Settings::default());
    assert_eq!(
        fs::read_to_string(folder.path().join("settings.toml.old")).unwrap(),
        damaged
    );
    assert!(folder.settings_text().starts_with("# Ferrolight settings"));
}

#[test]
fn nothing_is_left_beside_the_file_after_a_change() {
    let folder = TempFolder::new("tidy");
    let mut file = SettingsFile::load(folder.path());

    file.set("general.theme", Value::Text("dark".into()))
        .unwrap();

    let names: Vec<String> = fs::read_dir(folder.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["settings.toml"]);
}

#[test]
fn the_written_file_names_this_systems_modifier_keys() {
    let folder = TempFolder::new("modifiers");

    SettingsFile::load(folder.path());

    assert!(folder
        .settings_text()
        .contains(&format!("hotkey = \"{}+Space\"", option())));
}

#[test]
fn the_clipboard_hotkey_is_set_and_taken_away_again() {
    let folder = TempFolder::new("clipboard-hotkey");
    let mut file = SettingsFile::load(folder.path());

    file.set("clipboard.hotkey", Value::Text("ctrl+f5".into()))
        .unwrap();
    assert!(file.settings().clipboard_hotkey.ends_with("+F5"));

    file.set("clipboard.hotkey", Value::Text(String::new()))
        .unwrap();
    assert_eq!(
        file.settings().get("clipboard.hotkey"),
        Some(Value::Text(String::new()))
    );
}

#[test]
fn neither_hotkey_can_be_the_other() {
    let folder = TempFolder::new("two-hotkeys");
    let mut file = SettingsFile::load(folder.path());

    let Err(SetError::Invalid(reason)) =
        file.set("clipboard.hotkey", Value::Text("alt+space".into()))
    else {
        panic!("the clipboard history cannot take the hotkey");
    };
    assert_eq!(
        reason,
        format!(
            "{}+Space already shows Ferrolight; choose other keys",
            option()
        )
    );

    file.set("clipboard.hotkey", Value::Text("F5".into()))
        .unwrap();
    let Err(SetError::Invalid(reason)) = file.set("general.hotkey", Value::Text("f5".into()))
    else {
        panic!("the hotkey cannot take the clipboard history's");
    };
    assert_eq!(
        reason,
        "F5 already shows the clipboard history; choose other keys"
    );
    assert_eq!(file.settings().hotkey, format!("{}+Space", option()));
    assert_eq!(file.settings().clipboard_hotkey, "F5");

    file.set("windows.hotkey", Value::Text("F7".into()))
        .unwrap();
    let Err(SetError::Invalid(reason)) = file.set("clipboard.hotkey", Value::Text("F7".into()))
    else {
        panic!("the clipboard history cannot take the windows' hotkey");
    };
    assert_eq!(
        reason,
        "F7 already shows your open windows; choose other keys"
    );
}
