//! Reading the settings file: defaults, values, and what happens to values
//! Ferrolight cannot use.

mod support;

use ferrolight_settings::{SearchEngine, Settings, SettingsFile, Theme, Value, KEYS};
use support::{command, control, option, written, TempFolder};

#[test]
fn with_no_file_every_setting_has_its_default_and_a_commented_file_is_written() {
    let folder = TempFolder::new("missing");

    let file = SettingsFile::load(folder.path());

    assert_eq!(file.settings(), &Settings::default());
    assert!(file.problems().is_empty());
    assert_eq!(file.path(), folder.settings_path());
    let written = folder.settings_text();
    assert!(written.starts_with("# Ferrolight settings"));
    assert!(written.contains("search_engine = \"google\""));
}

#[test]
fn the_defaults_are_what_the_app_does_without_a_settings_file() {
    let settings = Settings::default();

    assert_eq!(settings.hotkey, format!("{}+Space", option()));
    assert_eq!(settings.theme, Theme::System);
    assert!(!settings.start_at_login);
    assert!(!settings.show_preview);
    assert_eq!(settings.indexed_folders, vec!["~".to_string()]);
    assert!(settings.built_in_drives);
    assert!(settings.excluded_folders.is_empty());
    assert_eq!(settings.keep_clipboard_history, None);
    assert_eq!(settings.clipboard_keep_days, 30);
    assert_eq!(settings.clipboard_hotkey, "");
    assert!(settings.show_windows_in_search);
    assert_eq!(settings.windows_hotkey, "");
    assert_eq!(settings.search_engine, SearchEngine::Google);
    assert!(settings.download_exchange_rates);
}

#[test]
fn the_clipboard_hotkey_is_written_one_way_or_empty() {
    for (written, read) in [("cmd + shift + v", "V"), ("", ""), ("  ", "")] {
        let folder = TempFolder::with_settings(
            "clipboard-hotkey",
            &format!("[clipboard]\nhotkey = \"{written}\"\n"),
        );

        let file = SettingsFile::load(folder.path());

        assert!(file.problems().is_empty(), "{:?}", file.problems());
        let hotkey = &file.settings().clipboard_hotkey;
        assert!(hotkey.ends_with(read), "{hotkey}");
        assert_eq!(hotkey.is_empty(), read.is_empty());
        assert!(!hotkey.contains(' '), "{hotkey}");
    }
}

#[test]
fn a_clipboard_hotkey_that_already_shows_ferrolight_is_left_out_and_reported() {
    let folder = TempFolder::with_settings(
        "same-hotkey",
        "[clipboard]\nhotkey = \"alt+space\"\n\n[general]\ntheme = \"dark\"\n",
    );

    let file = SettingsFile::load(folder.path());

    assert_eq!(file.settings().clipboard_hotkey, "");
    assert_eq!(file.settings().theme, Theme::Dark);
    let [problem] = file.problems() else {
        panic!("one problem: {:?}", file.problems());
    };
    assert_eq!(problem.key, "clipboard.hotkey");
    assert_eq!(problem.line, Some(2));
    assert_eq!(
        problem.message,
        format!(
            "{}+Space already shows Ferrolight; choose other keys",
            option()
        )
    );
}

#[test]
fn of_ferrolights_own_hotkeys_the_windows_one_counts_last() {
    let folder = TempFolder::with_settings(
        "windows-hotkey",
        "[windows]\nhotkey = \"F5\"\n\n[clipboard]\nhotkey = \"f5\"\n",
    );

    let file = SettingsFile::load(folder.path());

    assert_eq!(file.settings().clipboard_hotkey, "F5");
    assert_eq!(file.settings().windows_hotkey, "");
    let [problem] = file.problems() else {
        panic!("one problem: {:?}", file.problems());
    };
    assert_eq!(
        (problem.key.as_str(), problem.line),
        ("windows.hotkey", Some(2))
    );
    assert_eq!(
        problem.message,
        "F5 already shows the clipboard history; choose other keys"
    );
}

#[test]
fn the_written_file_reads_back_as_the_defaults_with_no_problems() {
    let folder = TempFolder::new("template");
    SettingsFile::load(folder.path());

    let file = SettingsFile::load(folder.path());

    assert_eq!(file.settings(), &Settings::default());
    assert!(file.problems().is_empty(), "{:?}", file.problems());
}

#[test]
fn a_folder_that_cannot_be_written_still_gives_the_defaults() {
    let folder = TempFolder::new("unwritable");
    let not_a_folder = folder.path().join("a-file");
    std::fs::write(&not_a_folder, "").unwrap();

    let file = SettingsFile::load(&not_a_folder);

    assert_eq!(file.settings(), &Settings::default());
}

#[test]
fn every_setting_is_read_from_the_file() {
    let folder = TempFolder::with_settings(
        "every",
        &format!(
            r#"
[general]
hotkey = "{}+Shift+K"
theme = "dark"
start_at_login = true
show_preview = true

[files]
indexed_folders = ["~/Documents", "/Volumes/Work"]
built_in_drives = false
excluded_folders = ["~/Documents/Archive"]

[clipboard]
keep_history = false
keep_days = 7

[windows]
show_in_search = false
hotkey = "F7"

[web]
search_engine = "duckduckgo"

[privacy]
download_exchange_rates = false
"#,
            command()
        ),
    );

    let file = SettingsFile::load(folder.path());

    assert!(file.problems().is_empty(), "{:?}", file.problems());
    let settings = file.settings();
    assert_eq!(settings.hotkey, written(&["Shift", command()], "K"));
    assert_eq!(settings.theme, Theme::Dark);
    assert!(settings.start_at_login);
    assert!(settings.show_preview);
    assert_eq!(settings.indexed_folders, ["~/Documents", "/Volumes/Work"]);
    assert!(!settings.built_in_drives);
    assert_eq!(settings.excluded_folders, ["~/Documents/Archive"]);
    assert_eq!(settings.keep_clipboard_history, Some(false));
    assert_eq!(settings.clipboard_keep_days, 7);
    assert!(!settings.show_windows_in_search);
    assert_eq!(settings.windows_hotkey, "F7");
    assert_eq!(settings.search_engine, SearchEngine::DuckDuckGo);
    assert!(!settings.download_exchange_rates);
}

#[test]
fn a_setting_left_out_has_its_default() {
    let folder = TempFolder::with_settings("partial", "[web]\nsearch_engine = \"kagi\"\n");

    let file = SettingsFile::load(folder.path());

    assert!(file.problems().is_empty());
    let expected = Settings {
        search_engine: SearchEngine::Kagi,
        ..Settings::default()
    };
    assert_eq!(file.settings(), &expected);
}

#[test]
fn settings_can_be_written_as_dotted_keys_or_inline_tables() {
    let folder = TempFolder::with_settings(
        "dotted",
        "web.search_engine = \"bing\"\nprivacy = { download_exchange_rates = false }\n",
    );

    let file = SettingsFile::load(folder.path());

    assert!(file.problems().is_empty(), "{:?}", file.problems());
    assert_eq!(file.settings().search_engine, SearchEngine::Bing);
    assert!(!file.settings().download_exchange_rates);
}

#[test]
fn choices_and_hotkeys_ignore_case_and_spaces_and_are_written_one_way() {
    let folder = TempFolder::with_settings(
        "case",
        &format!(
            "[general]\nhotkey = \" cmd + {} + space \"\ntheme = \"Light\"\n[web]\nsearch_engine = \"DuckDuckGo\"\n",
            "ctrl"
        ),
    );

    let file = SettingsFile::load(folder.path());

    assert!(file.problems().is_empty(), "{:?}", file.problems());
    assert_eq!(
        file.settings().hotkey,
        written(&[control(), command()], "Space")
    );
    assert_eq!(file.settings().theme, Theme::Light);
    assert_eq!(file.settings().search_engine, SearchEngine::DuckDuckGo);
}

#[test]
fn a_wrong_value_falls_back_to_its_default_and_is_reported_with_its_line() {
    let folder = TempFolder::with_settings(
        "wrong",
        "[general]\ntheme = \"purple\"\nstart_at_login = true\n\n[clipboard]\nkeep_days = 0\n[web]\nsearch_engine = 3\n",
    );

    let file = SettingsFile::load(folder.path());

    let settings = file.settings();
    assert_eq!(settings.theme, Theme::System);
    assert!(settings.start_at_login, "the other settings still apply");
    assert_eq!(settings.clipboard_keep_days, 30);
    assert_eq!(settings.search_engine, SearchEngine::Google);
    let problems: Vec<(Option<usize>, &str)> = file
        .problems()
        .iter()
        .map(|problem| (problem.line, problem.key.as_str()))
        .collect();
    assert_eq!(
        problems,
        [
            (Some(2), "general.theme"),
            (Some(6), "clipboard.keep_days"),
            (Some(8), "web.search_engine"),
        ]
    );
    assert!(file.problems()[0].message.contains("system, light or dark"));
}

#[test]
fn hotkeys_that_cannot_work_are_refused() {
    for hotkey in [
        "Space",
        "Option+",
        "Option+Option+Space",
        "Option+Space+K",
        "Hyper+Space",
        "Option+Enter",
        "Option+F21",
        "",
    ] {
        let folder =
            TempFolder::with_settings("hotkey", &format!("[general]\nhotkey = \"{hotkey}\"\n"));

        let file = SettingsFile::load(folder.path());

        assert_eq!(
            file.settings().hotkey,
            Settings::default().hotkey,
            "{hotkey}"
        );
        assert_eq!(file.problems().len(), 1, "{hotkey}");
        assert_eq!(file.problems()[0].key, "general.hotkey");
    }
}

#[test]
fn every_name_for_the_command_or_windows_key_is_read_and_written_as_this_system_names_it() {
    for name in ["cmd", "Command", "super", "Win", "windows", "Meta"] {
        let folder = TempFolder::with_settings(
            "names",
            &format!("[general]\nhotkey = \"alt+{name}+space\"\n"),
        );

        let file = SettingsFile::load(folder.path());

        assert!(file.problems().is_empty(), "{name}: {:?}", file.problems());
        assert_eq!(
            file.settings().hotkey,
            written(&[option(), command()], "Space"),
            "{name}"
        );
    }
}

#[cfg(windows)]
#[test]
fn on_windows_the_windows_key_is_win_and_comes_first_as_windows_writes_it() {
    let folder = TempFolder::with_settings(
        "win",
        "[general]\nhotkey = \"Shift + Ctrl + Super + Alt + k\"\n",
    );

    let file = SettingsFile::load(folder.path());

    assert!(file.problems().is_empty(), "{:?}", file.problems());
    assert_eq!(file.settings().hotkey, "Win+Ctrl+Alt+Shift+K");
    let template = TempFolder::new("win-template");
    SettingsFile::load(template.path());
    assert!(template
        .settings_text()
        .contains("modifier keys (Win, Ctrl, Alt, Shift)"));
}

#[test]
fn a_function_key_alone_is_a_hotkey() {
    let folder = TempFolder::with_settings("f-key", "[general]\nhotkey = \"f13\"\n");

    let file = SettingsFile::load(folder.path());

    assert!(file.problems().is_empty());
    assert_eq!(file.settings().hotkey, "F13");
}

#[test]
fn a_folder_that_is_not_a_full_path_is_left_out_and_reported_with_its_line() {
    let folder = TempFolder::with_settings(
        "folders",
        "[files]\nindexed_folders = [\n  \"~/Work\",\n  \"Documents\",\n  \"\",\n  'C:\\Users\\me',\n  \"\\\\\\\\server\\\\share\",\n]\nexcluded_folders = \"~/Archive\"\n",
    );

    let file = SettingsFile::load(folder.path());

    assert_eq!(
        file.settings().indexed_folders,
        ["~/Work", "C:\\Users\\me", "\\\\server\\share"]
    );
    assert!(file.settings().excluded_folders.is_empty());
    let problems: Vec<(Option<usize>, &str)> = file
        .problems()
        .iter()
        .map(|problem| (problem.line, problem.key.as_str()))
        .collect();
    assert_eq!(
        problems,
        [
            (Some(4), "files.indexed_folders"),
            (Some(5), "files.indexed_folders"),
            (Some(9), "files.excluded_folders"),
        ]
    );
}

#[test]
fn a_setting_ferrolight_does_not_know_is_reported_but_changes_nothing() {
    let folder = TempFolder::with_settings(
        "unknown",
        "[general]\nthme = \"dark\"\n\n[plugins]\nweather = true\n",
    );

    let file = SettingsFile::load(folder.path());

    assert_eq!(file.settings(), &Settings::default());
    let problems: Vec<(Option<usize>, &str)> = file
        .problems()
        .iter()
        .map(|problem| (problem.line, problem.key.as_str()))
        .collect();
    assert_eq!(problems, [(Some(2), "general.thme"), (Some(4), "plugins")]);
}

#[test]
fn a_file_that_is_not_toml_gives_the_defaults_and_one_problem_and_is_kept() {
    let damaged = "[general]\ntheme = \"dark\"\nhotkey = \n";
    let folder = TempFolder::with_settings("damaged", damaged);

    let file = SettingsFile::load(folder.path());

    assert_eq!(file.settings(), &Settings::default());
    assert_eq!(file.problems().len(), 1);
    assert_eq!(file.problems()[0].line, Some(3));
    assert_eq!(file.problems()[0].key, "");
    assert!(file.is_damaged());
    assert_eq!(folder.settings_text(), damaged);
}

#[test]
fn a_known_table_that_is_not_a_table_is_reported() {
    let folder = TempFolder::with_settings("not-table", "web = \"duckduckgo\"\n");

    let file = SettingsFile::load(folder.path());

    assert_eq!(file.settings(), &Settings::default());
    assert_eq!(file.problems().len(), 1);
    assert_eq!(file.problems()[0].key, "web");
    assert_eq!(file.problems()[0].line, Some(1));
}

#[test]
fn every_known_setting_can_be_looked_up_by_its_dotted_key() {
    let settings = Settings::default();

    assert_eq!(
        settings.get("general.theme"),
        Some(Value::Text("system".into()))
    );
    assert_eq!(
        settings.get("general.start_at_login"),
        Some(Value::Bool(false))
    );
    assert_eq!(
        settings.get("files.indexed_folders"),
        Some(Value::List(vec!["~".into()]))
    );
    assert_eq!(settings.get("clipboard.keep_days"), Some(Value::Number(30)));
    assert_eq!(
        settings.get("clipboard.keep_history"),
        None,
        "not asked yet"
    );
    assert_eq!(
        settings.get("web.search_engine"),
        Some(Value::Text("google".into()))
    );
    assert_eq!(settings.get("web.nothing"), None);
    for key in KEYS.iter().filter(|key| **key != "clipboard.keep_history") {
        assert!(settings.get(key).is_some(), "{key}");
    }
}

#[test]
fn each_search_engine_has_a_name_and_an_address() {
    assert_eq!(SearchEngine::Google.name(), "Google");
    assert_eq!(
        SearchEngine::Google.address(),
        "https://www.google.com/search?q="
    );
    assert_eq!(SearchEngine::DuckDuckGo.name(), "DuckDuckGo");
    assert_eq!(
        SearchEngine::DuckDuckGo.address(),
        "https://duckduckgo.com/?q="
    );
    assert_eq!(
        SearchEngine::Bing.address(),
        "https://www.bing.com/search?q="
    );
    assert_eq!(
        SearchEngine::Brave.address(),
        "https://search.brave.com/search?q="
    );
    assert_eq!(
        SearchEngine::Ecosia.address(),
        "https://www.ecosia.org/search?q="
    );
    assert_eq!(SearchEngine::Kagi.address(), "https://kagi.com/search?q=");
}
