//! The settings file through the boundary: reading each setting from a
//! snapshot, changing one, and the settings the core applies itself.

mod support;

use std::{fs, ptr};

use ferrolight_ffi::{
    ferrolight_core_exchange_rates_due, ferrolight_core_free, ferrolight_core_new,
    ferrolight_core_reload_settings, ferrolight_core_reset_settings, ferrolight_core_search,
    ferrolight_core_set_data_directory, ferrolight_core_set_setting_bool,
    ferrolight_core_set_setting_list, ferrolight_core_set_setting_number,
    ferrolight_core_set_setting_text, ferrolight_core_settings, ferrolight_results_count,
    ferrolight_results_free, ferrolight_results_get, ferrolight_settings_bool,
    ferrolight_settings_damaged, ferrolight_settings_free, ferrolight_settings_list_count,
    ferrolight_settings_list_item, ferrolight_settings_number, ferrolight_settings_path,
    ferrolight_settings_problem, ferrolight_settings_problem_count, ferrolight_settings_refusal,
    ferrolight_settings_text, FerrolightCore, FerrolightResult, FerrolightSettings,
    FerrolightSettingsProblem, FerrolightText,
};

use crate::support::TempFolder;

const KIND_WEB_SEARCH: u32 = 8;
const SET_SETTING_SAVED: u32 = 0;
const SET_SETTING_UNKNOWN_KEY: u32 = 1;
const SET_SETTING_WRONG_TYPE: u32 = 2;
const SET_SETTING_INVALID: u32 = 3;
const SET_SETTING_DAMAGED: u32 = 4;
const SET_SETTING_FAILED: u32 = 5;

/// A core whose data folder is `folder`.
fn core_in(folder: &TempFolder) -> *mut FerrolightCore {
    let core = ferrolight_core_new();
    let data_dir = folder.text();
    // SAFETY: `data_dir` outlives the call.
    assert!(unsafe { ferrolight_core_set_data_directory(core, data_dir.as_ptr(), data_dir.len()) });
    core
}

fn free(core: *mut FerrolightCore) {
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_core_free(core) };
}

fn text(pointer: *const u8, len: usize) -> String {
    if pointer.is_null() {
        assert_eq!(len, 0);
        return String::new();
    }
    // SAFETY: the boundary promises each pointer is valid for its length until
    // the settings are freed, which they are not yet.
    let bytes = unsafe { std::slice::from_raw_parts(pointer, len) };
    String::from_utf8(bytes.to_vec()).expect("text from the boundary is UTF-8")
}

/// The settings as read back through the boundary, copied out of a snapshot.
struct Read {
    settings: *mut FerrolightSettings,
}

impl Read {
    fn of(core: *const FerrolightCore) -> Read {
        // SAFETY: `core` is live.
        let settings = unsafe { ferrolight_core_settings(core) };
        assert!(!settings.is_null());
        Read { settings }
    }

    fn bool(&self, key: &str) -> Option<bool> {
        let mut out = false;
        // SAFETY: `key` outlives the call and `out` is a valid place to write.
        unsafe { ferrolight_settings_bool(self.settings, key.as_ptr(), key.len(), &mut out) }
            .then_some(out)
    }

    fn number(&self, key: &str) -> Option<u32> {
        let mut out = 0;
        // SAFETY: as for `bool`.
        unsafe { ferrolight_settings_number(self.settings, key.as_ptr(), key.len(), &mut out) }
            .then_some(out)
    }

    fn text(&self, key: &str) -> Option<String> {
        let mut len = usize::MAX;
        // SAFETY: `key` outlives the call and `len` is a valid place to write.
        let pointer =
            unsafe { ferrolight_settings_text(self.settings, key.as_ptr(), key.len(), &mut len) };
        (!pointer.is_null()).then(|| text(pointer, len))
    }

    fn list(&self, key: &str) -> Vec<String> {
        // SAFETY: `key` outlives the call.
        let count =
            unsafe { ferrolight_settings_list_count(self.settings, key.as_ptr(), key.len()) };
        (0..count)
            .map(|index| {
                let mut len = 0;
                // SAFETY: as for `text`.
                let pointer = unsafe {
                    ferrolight_settings_list_item(
                        self.settings,
                        key.as_ptr(),
                        key.len(),
                        index,
                        &mut len,
                    )
                };
                assert!(!pointer.is_null() || len == 0);
                text(pointer, len)
            })
            .collect()
    }

    /// Each problem's line (0 when not known), key and message.
    fn problems(&self) -> Vec<(u32, String, String)> {
        // SAFETY: the settings are live.
        let count = unsafe { ferrolight_settings_problem_count(self.settings) };
        (0..count)
            .map(|index| {
                let mut problem = FerrolightSettingsProblem {
                    key: ptr::null(),
                    key_len: 0,
                    message: ptr::null(),
                    message_len: 0,
                    line: u32::MAX,
                };
                // SAFETY: `problem` is a valid place to write.
                assert!(unsafe { ferrolight_settings_problem(self.settings, index, &mut problem) });
                (
                    problem.line,
                    text(problem.key, problem.key_len),
                    text(problem.message, problem.message_len),
                )
            })
            .collect()
    }

    fn damaged(&self) -> bool {
        // SAFETY: the settings are live.
        unsafe { ferrolight_settings_damaged(self.settings) }
    }

    /// Why the last change was refused; `None` when it was saved.
    fn refusal(&self) -> Option<String> {
        let mut len = usize::MAX;
        // SAFETY: `len` is a valid place to write.
        let pointer = unsafe { ferrolight_settings_refusal(self.settings, &mut len) };
        if pointer.is_null() {
            assert_eq!(len, 0);
            return None;
        }
        Some(text(pointer, len))
    }

    fn path(&self) -> String {
        let mut len = 0;
        // SAFETY: `len` is a valid place to write.
        let pointer = unsafe { ferrolight_settings_path(self.settings, &mut len) };
        text(pointer, len)
    }
}

impl Drop for Read {
    fn drop(&mut self) {
        // SAFETY: freed once, and not used again.
        unsafe { ferrolight_settings_free(self.settings) };
    }
}

fn set_bool(core: *mut FerrolightCore, key: &str, value: bool) -> u32 {
    // SAFETY: `key` outlives the call.
    unsafe { ferrolight_core_set_setting_bool(core, key.as_ptr(), key.len(), value) }
}

fn set_number(core: *mut FerrolightCore, key: &str, value: u32) -> u32 {
    // SAFETY: `key` outlives the call.
    unsafe { ferrolight_core_set_setting_number(core, key.as_ptr(), key.len(), value) }
}

fn set_text(core: *mut FerrolightCore, key: &str, value: &str) -> u32 {
    // SAFETY: `key` and `value` outlive the call.
    unsafe {
        ferrolight_core_set_setting_text(core, key.as_ptr(), key.len(), value.as_ptr(), value.len())
    }
}

fn set_list(core: *mut FerrolightCore, key: &str, values: &[&str]) -> u32 {
    let items: Vec<FerrolightText> = values
        .iter()
        .map(|value| FerrolightText {
            text: value.as_ptr(),
            len: value.len(),
        })
        .collect();
    // SAFETY: `key`, `items` and the text they point at outlive the call.
    unsafe {
        ferrolight_core_set_setting_list(core, key.as_ptr(), key.len(), items.as_ptr(), items.len())
    }
}

/// The note and locator of the "search the web for" row for `query`.
fn web_row(core: *const FerrolightCore, query: &str) -> (String, String) {
    // SAFETY: `query` outlives the call.
    let results = unsafe { ferrolight_core_search(core, query.as_ptr(), query.len(), 50) };
    // SAFETY: `results` is alive until freed below.
    let count = unsafe { ferrolight_results_count(results) };
    let mut found = None;
    for index in 0..count {
        // SAFETY: every field is written before it is read.
        let mut result: FerrolightResult = unsafe { std::mem::zeroed() };
        // SAFETY: `results` is alive and `result` is a valid place to write.
        assert!(unsafe { ferrolight_results_get(results, index, &mut result) });
        if result.kind == KIND_WEB_SEARCH {
            found = Some((
                text(result.note, result.note_len),
                text(result.locator, result.locator_len),
            ));
        }
    }
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_results_free(results) };
    found.expect("a Query that finds nothing offers a web search")
}

#[test]
fn without_a_data_directory_there_are_no_settings_and_nothing_can_be_set() {
    let core = ferrolight_core_new();

    // SAFETY: `core` is live.
    assert!(unsafe { ferrolight_core_settings(core) }.is_null());
    assert_eq!(
        set_bool(core, "general.start_at_login", true),
        SET_SETTING_FAILED
    );
    // SAFETY: `core` is live.
    assert!(!unsafe { ferrolight_core_reload_settings(core) });
    // SAFETY: `core` is live.
    assert!(!unsafe { ferrolight_core_reset_settings(core) });
    // SAFETY: null is allowed everywhere.
    assert!(unsafe { ferrolight_core_settings(ptr::null()) }.is_null());
    free(core);
}

#[test]
fn every_kind_of_setting_reads_back_its_default() {
    let folder = TempFolder::new("settings-defaults");
    let core = core_in(&folder);

    let read = Read::of(core);

    assert!(read.text("general.hotkey").unwrap().ends_with("+Space"));
    assert_eq!(read.text("general.theme").as_deref(), Some("system"));
    assert_eq!(read.bool("general.start_at_login"), Some(false));
    assert_eq!(read.list("files.indexed_folders"), ["~"]);
    assert!(read.list("files.excluded_folders").is_empty());
    assert_eq!(read.bool("clipboard.keep_history"), None, "not asked yet");
    assert_eq!(read.number("clipboard.keep_days"), Some(30));
    assert_eq!(read.text("web.search_engine").as_deref(), Some("google"));
    assert_eq!(read.bool("privacy.download_exchange_rates"), Some(true));
    assert!(read.problems().is_empty());
    assert!(!read.damaged());
    assert_eq!(
        fs::canonicalize(read.path()).unwrap(),
        fs::canonicalize(folder.at("settings.toml")).unwrap()
    );
    drop(read);
    free(core);
}

#[test]
fn reading_a_setting_as_another_kind_or_an_unknown_key_finds_nothing() {
    let folder = TempFolder::new("settings-kinds");
    let core = core_in(&folder);
    let read = Read::of(core);

    assert_eq!(read.bool("general.theme"), None);
    assert_eq!(read.number("general.start_at_login"), None);
    assert_eq!(read.text("clipboard.keep_days"), None);
    assert!(read.list("web.search_engine").is_empty());
    assert_eq!(read.text("general.colour"), None);
    let mut len = 7;
    let key = "files.indexed_folders";
    // SAFETY: `key` outlives the call and `len` is a valid place to write.
    let past_the_end = unsafe {
        ferrolight_settings_list_item(read.settings, key.as_ptr(), key.len(), 1, &mut len)
    };
    assert!(past_the_end.is_null());
    assert_eq!(len, 0);
    drop(read);
    free(core);
}

#[test]
fn each_kind_of_setting_is_changed_saved_and_read_back() {
    let folder = TempFolder::new("settings-set");
    let core = core_in(&folder);

    assert_eq!(
        set_bool(core, "general.start_at_login", true),
        SET_SETTING_SAVED
    );
    assert_eq!(
        set_number(core, "clipboard.keep_days", 7),
        SET_SETTING_SAVED
    );
    assert_eq!(set_text(core, "general.theme", "Dark"), SET_SETTING_SAVED);
    assert_eq!(
        set_list(
            core,
            "files.excluded_folders",
            &["~/Archive", "/Volumes/Backup"]
        ),
        SET_SETTING_SAVED
    );
    assert_eq!(
        set_bool(core, "clipboard.keep_history", false),
        SET_SETTING_SAVED
    );

    let read = Read::of(core);
    assert_eq!(read.bool("general.start_at_login"), Some(true));
    assert_eq!(read.number("clipboard.keep_days"), Some(7));
    assert_eq!(read.text("general.theme").as_deref(), Some("dark"));
    assert_eq!(
        read.list("files.excluded_folders"),
        ["~/Archive", "/Volumes/Backup"]
    );
    assert_eq!(read.bool("clipboard.keep_history"), Some(false));
    drop(read);
    let saved = fs::read_to_string(folder.at("settings.toml")).unwrap();
    assert!(saved.contains("theme = \"dark\""));
    free(core);
}

#[test]
fn a_snapshot_keeps_its_values_after_a_setting_changes() {
    let folder = TempFolder::new("settings-snapshot");
    let core = core_in(&folder);
    let before = Read::of(core);

    assert_eq!(set_text(core, "general.theme", "light"), SET_SETTING_SAVED);

    assert_eq!(before.text("general.theme").as_deref(), Some("system"));
    assert_eq!(
        Read::of(core).text("general.theme").as_deref(),
        Some("light")
    );
    drop(before);
    free(core);
}

#[test]
fn a_value_the_setting_cannot_take_is_refused_with_its_reason_code() {
    let folder = TempFolder::new("settings-refused");
    let core = core_in(&folder);

    assert_eq!(
        set_bool(core, "general.colour", true),
        SET_SETTING_UNKNOWN_KEY
    );
    assert_eq!(set_number(core, "general.theme", 1), SET_SETTING_WRONG_TYPE);
    assert_eq!(
        set_text(core, "general.theme", "purple"),
        SET_SETTING_INVALID
    );
    assert_eq!(
        set_number(core, "clipboard.keep_days", 0),
        SET_SETTING_INVALID
    );
    assert_eq!(
        set_list(core, "files.indexed_folders", &["Documents"]),
        SET_SETTING_INVALID
    );
    // SAFETY: a null list with a count is refused before it is read.
    let null_list = unsafe {
        let key = "files.indexed_folders";
        ferrolight_core_set_setting_list(core, key.as_ptr(), key.len(), ptr::null(), 2)
    };
    assert_eq!(null_list, SET_SETTING_FAILED);
    // SAFETY: the bytes outlive the call; they are not UTF-8.
    let not_utf8 = unsafe {
        let key = "general.theme";
        let value = [0xFF, 0xFE];
        ferrolight_core_set_setting_text(core, key.as_ptr(), key.len(), value.as_ptr(), 2)
    };
    assert_eq!(not_utf8, SET_SETTING_INVALID);
    assert_eq!(
        Read::of(core).text("general.theme").as_deref(),
        Some("system")
    );
    free(core);
}

#[test]
fn a_refused_change_says_why_until_a_change_is_saved() {
    let folder = TempFolder::new("settings-refusal");
    let core = core_in(&folder);
    assert_eq!(Read::of(core).refusal(), None);

    assert_eq!(set_text(core, "general.hotkey", "K"), SET_SETTING_INVALID);
    let why = Read::of(core).refusal().unwrap();
    assert!(why.contains("modifier key"), "{why}");

    assert_eq!(
        set_text(core, "general.hotkey", "Command+Return"),
        SET_SETTING_INVALID
    );
    let why = Read::of(core).refusal().unwrap();
    assert!(why.contains("\"Return\""), "{why}");

    assert_eq!(
        set_text(core, "general.theme", "purple"),
        SET_SETTING_INVALID
    );
    let why = Read::of(core).refusal().unwrap();
    assert!(why.contains("system, light or dark"), "{why}");

    assert_eq!(set_number(core, "general.theme", 1), SET_SETTING_WRONG_TYPE);
    assert!(Read::of(core).refusal().is_some());
    // SAFETY: the bytes outlive the call; they are not UTF-8.
    let not_utf8 = unsafe {
        let key = "general.theme";
        let value = [0xFF, 0xFE];
        ferrolight_core_set_setting_text(core, key.as_ptr(), key.len(), value.as_ptr(), 2)
    };
    assert_eq!(not_utf8, SET_SETTING_INVALID);
    assert!(Read::of(core).refusal().is_some());

    assert_eq!(set_text(core, "general.theme", "dark"), SET_SETTING_SAVED);
    assert_eq!(Read::of(core).refusal(), None);
    free(core);
}

#[test]
fn the_clipboard_hotkey_is_empty_until_chosen_and_never_the_hotkey() {
    let folder = TempFolder::new("clipboard-hotkey");
    let core = core_in(&folder);
    assert_eq!(Read::of(core).text("clipboard.hotkey"), None);

    assert_eq!(
        set_text(core, "clipboard.hotkey", "ctrl+alt+v"),
        SET_SETTING_SAVED
    );
    let chosen = Read::of(core).text("clipboard.hotkey").unwrap();
    assert!(chosen.ends_with("+V"), "{chosen}");

    assert_eq!(
        set_text(core, "general.hotkey", &chosen),
        SET_SETTING_INVALID
    );
    assert_eq!(
        Read::of(core).refusal(),
        Some(format!(
            "{chosen} already shows the clipboard history; choose other keys"
        ))
    );

    assert_eq!(set_text(core, "clipboard.hotkey", ""), SET_SETTING_SAVED);
    assert_eq!(Read::of(core).text("clipboard.hotkey"), None);
    free(core);
}

#[test]
fn a_change_to_a_damaged_file_says_why_and_a_reset_forgets_it() {
    let folder = TempFolder::new("settings-refusal-damaged");
    fs::write(folder.at("settings.toml"), "[general\n").unwrap();
    let core = core_in(&folder);

    assert_eq!(set_text(core, "general.theme", "dark"), SET_SETTING_DAMAGED);
    let why = Read::of(core).refusal().unwrap();
    assert!(why.contains("not valid TOML"), "{why}");

    // SAFETY: `core` is live.
    assert!(unsafe { ferrolight_core_reset_settings(core) });
    assert_eq!(Read::of(core).refusal(), None);
    free(core);
}

#[test]
fn reloading_forgets_a_refusal() {
    let folder = TempFolder::new("settings-refusal-reload");
    let core = core_in(&folder);
    assert_eq!(
        set_text(core, "general.theme", "purple"),
        SET_SETTING_INVALID
    );

    // SAFETY: `core` is live.
    assert!(unsafe { ferrolight_core_reload_settings(core) });

    assert_eq!(Read::of(core).refusal(), None);
    free(core);
}

#[test]
fn problems_in_the_file_cross_with_their_line_key_and_message() {
    let folder = TempFolder::new("settings-problems");
    fs::write(
        folder.at("settings.toml"),
        "[general]\ntheme = \"purple\"\n[web]\nsearch_engine = \"bing\"\n",
    )
    .unwrap();
    let core = core_in(&folder);

    let read = Read::of(core);

    let problems = read.problems();
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].0, 2);
    assert_eq!(problems[0].1, "general.theme");
    assert!(problems[0].2.contains("system, light or dark"));
    assert_eq!(read.text("web.search_engine").as_deref(), Some("bing"));
    let mut out = FerrolightSettingsProblem {
        key: ptr::null(),
        key_len: 0,
        message: ptr::null(),
        message_len: 0,
        line: 0,
    };
    // SAFETY: `out` is a valid place to write.
    assert!(!unsafe { ferrolight_settings_problem(read.settings, 1, &mut out) });
    drop(read);
    free(core);
}

#[test]
fn a_damaged_file_is_reported_kept_and_can_be_reset() {
    let folder = TempFolder::new("settings-damaged");
    fs::write(folder.at("settings.toml"), "[general\n").unwrap();
    let core = core_in(&folder);

    assert!(Read::of(core).damaged());
    assert_eq!(set_text(core, "general.theme", "dark"), SET_SETTING_DAMAGED);
    assert_eq!(
        fs::read_to_string(folder.at("settings.toml")).unwrap(),
        "[general\n"
    );

    // SAFETY: `core` is live.
    assert!(unsafe { ferrolight_core_reset_settings(core) });

    let read = Read::of(core);
    assert!(!read.damaged());
    assert!(read.problems().is_empty());
    drop(read);
    assert_eq!(
        fs::read_to_string(folder.at("settings.toml.old")).unwrap(),
        "[general\n"
    );
    free(core);
}

#[test]
fn reloading_picks_up_an_edit_made_in_a_text_editor() {
    let folder = TempFolder::new("settings-reload");
    let core = core_in(&folder);
    fs::write(folder.at("settings.toml"), "[clipboard]\nkeep_days = 90\n").unwrap();

    // SAFETY: `core` is live.
    assert!(unsafe { ferrolight_core_reload_settings(core) });

    assert_eq!(Read::of(core).number("clipboard.keep_days"), Some(90));
    free(core);
}

#[test]
fn the_web_search_row_uses_the_chosen_search_engine() {
    let folder = TempFolder::new("settings-engine");
    let core = core_in(&folder);
    assert_eq!(
        web_row(core, "rust lang"),
        (
            "Google".to_string(),
            "https://www.google.com/search?q=rust+lang".to_string()
        )
    );

    assert_eq!(
        set_text(core, "web.search_engine", "duckduckgo"),
        SET_SETTING_SAVED
    );

    assert_eq!(
        web_row(core, "rust lang"),
        (
            "DuckDuckGo".to_string(),
            "https://duckduckgo.com/?q=rust+lang".to_string()
        )
    );
    free(core);
}

#[test]
fn without_a_data_directory_the_web_search_uses_google() {
    let core = ferrolight_core_new();

    assert_eq!(web_row(core, "rust").0, "Google");
    free(core);
}

#[test]
fn turning_exchange_rates_off_means_they_are_never_due() {
    let folder = TempFolder::new("settings-rates");
    let core = core_in(&folder);
    // SAFETY: `core` is live.
    assert!(unsafe { ferrolight_core_exchange_rates_due(core) });

    assert_eq!(
        set_bool(core, "privacy.download_exchange_rates", false),
        SET_SETTING_SAVED
    );

    // SAFETY: `core` is live.
    assert!(!unsafe { ferrolight_core_exchange_rates_due(core) });
    free(core);
}
