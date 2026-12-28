//! Indexing the folders the settings name, through the boundary, and indexing
//! them again when those settings change.

mod support;

use std::fs;
use std::path::PathBuf;

use ferrolight_ffi::{
    ferrolight_core_free, ferrolight_core_index_folder, ferrolight_core_index_folders,
    ferrolight_core_new, ferrolight_core_reload_settings, ferrolight_core_search,
    ferrolight_core_set_data_directory, ferrolight_core_set_drives,
    ferrolight_core_set_own_folders, ferrolight_core_set_setting_bool,
    ferrolight_core_set_setting_list, ferrolight_results_count, ferrolight_results_free,
    ferrolight_results_get, FerrolightCore, FerrolightResult, FerrolightText,
};

use crate::support::{eventually, TempFolder};

const KIND_FILE: u32 = 1;
const KIND_FOLDER: u32 = 2;
const INDEX_FOLDER_STARTED: u32 = 0;
const INDEX_FOLDER_NOT_A_FOLDER: u32 = 1;
const SET_SETTING_SAVED: u32 = 0;

/// A core keeping its settings in `data`.
fn core_with_settings(data: &TempFolder) -> *mut FerrolightCore {
    let core = ferrolight_core_new();
    let data_dir = data.text();
    // SAFETY: `data_dir` outlives the call.
    assert!(unsafe { ferrolight_core_set_data_directory(core, data_dir.as_ptr(), data_dir.len()) });
    core
}

fn index_folders(core: *mut FerrolightCore, home: &str, data_dir: &str) -> u32 {
    // SAFETY: `home` and `data_dir` outlive the call.
    unsafe {
        ferrolight_core_index_folders(
            core,
            home.as_ptr(),
            home.len(),
            data_dir.as_ptr(),
            data_dir.len(),
        )
    }
}

fn set_folders(core: *mut FerrolightCore, key: &str, folders: &[&str]) -> u32 {
    let items: Vec<FerrolightText> = folders
        .iter()
        .map(|folder| FerrolightText {
            text: folder.as_ptr(),
            len: folder.len(),
        })
        .collect();
    // SAFETY: `key`, `items` and the text they point at outlive the call.
    unsafe {
        ferrolight_core_set_setting_list(core, key.as_ptr(), key.len(), items.as_ptr(), items.len())
    }
}

fn texts(items: &[&str]) -> Vec<FerrolightText> {
    items
        .iter()
        .map(|item| FerrolightText {
            text: item.as_ptr(),
            len: item.len(),
        })
        .collect()
}

fn set_own_folders(core: *mut FerrolightCore, folders: &[&str]) -> bool {
    let items = texts(folders);
    // SAFETY: `items` and the text they point at outlive the call.
    unsafe { ferrolight_core_set_own_folders(core, items.as_ptr(), items.len()) }
}

fn set_drives(core: *mut FerrolightCore, drives: &[&str]) -> bool {
    let items = texts(drives);
    // SAFETY: `items` and the text they point at outlive the call.
    unsafe { ferrolight_core_set_drives(core, items.as_ptr(), items.len()) }
}

/// The locators of the files `query` finds, sorted.
fn files_found(core: *const FerrolightCore, query: &str) -> Vec<PathBuf> {
    items_found(core, query, KIND_FILE)
}

/// The locators of the Items of `kind` `query` finds, sorted.
fn items_found(core: *const FerrolightCore, query: &str, kind: u32) -> Vec<PathBuf> {
    // SAFETY: `query` outlives the call.
    let results = unsafe { ferrolight_core_search(core, query.as_ptr(), query.len(), 50) };
    // SAFETY: `results` is alive until freed below.
    let count = unsafe { ferrolight_results_count(results) };
    let mut found = Vec::new();
    for index in 0..count {
        // SAFETY: every field is written before it is read.
        let mut result: FerrolightResult = unsafe { std::mem::zeroed() };
        // SAFETY: `results` is alive and `result` is a valid place to write.
        assert!(unsafe { ferrolight_results_get(results, index, &mut result) });
        if result.kind == kind {
            // SAFETY: valid for its length until the Results are freed.
            let bytes = unsafe { std::slice::from_raw_parts(result.locator, result.locator_len) };
            found.push(PathBuf::from(String::from_utf8(bytes.to_vec()).unwrap()));
        }
    }
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_results_free(results) };
    found.sort();
    found
}

fn eventually_finds(core: *const FerrolightCore, query: &str, expected: &[PathBuf]) {
    eventually(&format!("{query:?} finds {expected:?}"), || {
        files_found(core, query) == expected
    });
}

fn free(core: *mut FerrolightCore) {
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_core_free(core) };
}

fn sample_home() -> TempFolder {
    let home = TempFolder::new("folders-home");
    home.file("Work/plan.txt");
    home.file("Archive/plan old.txt");
    home.file("plan home.txt");
    home
}

#[test]
fn by_default_the_whole_home_folder_is_indexed() {
    let home = sample_home();
    let data = TempFolder::new("folders-default-data");
    let core = core_with_settings(&data);

    assert_eq!(
        index_folders(core, home.text(), data.text()),
        INDEX_FOLDER_STARTED
    );

    let mut expected = vec![
        PathBuf::from(home.at("Archive/plan old.txt")),
        PathBuf::from(home.at("Work/plan.txt")),
        PathBuf::from(home.at("plan home.txt")),
    ];
    expected.sort();
    eventually_finds(core, "plan", &expected);
    free(core);
}

#[test]
fn excluding_a_folder_in_the_settings_leaves_it_out_at_once() {
    let home = sample_home();
    let data = TempFolder::new("folders-exclude-data");
    let core = core_with_settings(&data);
    assert_eq!(
        index_folders(core, home.text(), data.text()),
        INDEX_FOLDER_STARTED
    );
    eventually("the archive is indexed", || {
        files_found(core, "plan").len() == 3
    });

    assert_eq!(
        set_folders(core, "files.excluded_folders", &["~/Archive"]),
        SET_SETTING_SAVED
    );

    let mut expected = vec![
        PathBuf::from(home.at("Work/plan.txt")),
        PathBuf::from(home.at("plan home.txt")),
    ];
    expected.sort();
    eventually_finds(core, "plan", &expected);
    free(core);
}

#[test]
fn indexing_other_folders_in_the_settings_replaces_the_ones_before() {
    let home = sample_home();
    let data = TempFolder::new("folders-indexed-data");
    let core = core_with_settings(&data);
    assert_eq!(
        index_folders(core, home.text(), data.text()),
        INDEX_FOLDER_STARTED
    );

    assert_eq!(
        set_folders(core, "files.indexed_folders", &["~/Work"]),
        SET_SETTING_SAVED
    );

    eventually_finds(core, "plan", &[PathBuf::from(home.at("Work/plan.txt"))]);
    free(core);
}

#[test]
fn folders_edited_in_a_text_editor_are_indexed_once_the_settings_are_reloaded() {
    let home = sample_home();
    let data = TempFolder::new("folders-reload-data");
    let core = core_with_settings(&data);
    assert_eq!(
        index_folders(core, home.text(), data.text()),
        INDEX_FOLDER_STARTED
    );

    fs::write(
        data.at("settings.toml"),
        "[files]\nindexed_folders = [\"~/Work\"]\n",
    )
    .unwrap();
    // SAFETY: `core` is live.
    assert!(unsafe { ferrolight_core_reload_settings(core) });

    eventually_finds(core, "plan", &[PathBuf::from(home.at("Work/plan.txt"))]);
    free(core);
}

#[test]
fn settings_already_saved_are_used_from_the_start() {
    let home = sample_home();
    let data = TempFolder::new("folders-saved-data");
    fs::write(
        data.at("settings.toml"),
        "[files]\nexcluded_folders = [\"~/Archive\", \"~/Work\"]\n",
    )
    .unwrap();
    let core = core_with_settings(&data);

    assert_eq!(
        index_folders(core, home.text(), data.text()),
        INDEX_FOLDER_STARTED
    );

    eventually_finds(core, "plan", &[PathBuf::from(home.at("plan home.txt"))]);
    free(core);
}

#[test]
fn a_home_folder_that_is_not_there_is_not_a_folder() {
    let home = TempFolder::new("folders-missing");
    let data = TempFolder::new("folders-missing-data");
    let core = core_with_settings(&data);

    assert_eq!(
        index_folders(core, &home.at("Not There"), data.text()),
        INDEX_FOLDER_NOT_A_FOLDER
    );
    assert_eq!(
        index_folders(core, "", data.text()),
        INDEX_FOLDER_NOT_A_FOLDER
    );
    free(core);
}

#[test]
fn indexing_one_folder_by_hand_stops_following_the_folder_settings() {
    let home = sample_home();
    let data = TempFolder::new("folders-by-hand-data");
    let core = core_with_settings(&data);
    assert_eq!(
        index_folders(core, home.text(), data.text()),
        INDEX_FOLDER_STARTED
    );
    let work = home.at("Work");
    // SAFETY: `work` outlives the call; no data directory.
    let started = unsafe {
        ferrolight_core_index_folder(core, work.as_ptr(), work.len(), std::ptr::null(), 0)
    };
    assert_eq!(started, INDEX_FOLDER_STARTED);
    eventually_finds(core, "plan", &[PathBuf::from(home.at("Work/plan.txt"))]);

    assert_eq!(
        set_folders(core, "files.excluded_folders", &["~/Archive"]),
        SET_SETTING_SAVED
    );

    std::thread::sleep(std::time::Duration::from_millis(300));
    assert_eq!(
        files_found(core, "plan"),
        [PathBuf::from(home.at("Work/plan.txt"))]
    );
    free(core);
}

#[test]
fn the_persons_own_folders_moved_out_of_the_home_folder_are_indexed_with_it() {
    let home = sample_home();
    let moved = TempFolder::new("folders-moved-documents");
    moved.file("plan moved.txt");
    let data = TempFolder::new("folders-moved-data");
    let core = core_with_settings(&data);
    // Documents moved to another drive, and one still in the home folder.
    assert!(set_own_folders(core, &[moved.text(), &home.at("Work")]));

    assert_eq!(
        index_folders(core, home.text(), data.text()),
        INDEX_FOLDER_STARTED
    );

    let mut expected = vec![
        PathBuf::from(home.at("Archive/plan old.txt")),
        PathBuf::from(home.at("Work/plan.txt")),
        PathBuf::from(home.at("plan home.txt")),
        PathBuf::from(moved.at("plan moved.txt")),
    ];
    expected.sort();
    eventually_finds(core, "plan", &expected);
    free(core);
}

#[test]
fn the_persons_own_folders_are_left_out_when_the_settings_do_not_index_the_home_folder() {
    let home = sample_home();
    let moved = TempFolder::new("folders-moved-not-home");
    moved.file("plan moved.txt");
    let data = TempFolder::new("folders-moved-not-home-data");
    let core = core_with_settings(&data);
    assert_eq!(
        set_folders(core, "files.indexed_folders", &["~/Work"]),
        SET_SETTING_SAVED
    );
    assert!(set_own_folders(core, &[moved.text()]));

    assert_eq!(
        index_folders(core, home.text(), data.text()),
        INDEX_FOLDER_STARTED
    );

    eventually_finds(core, "plan", &[PathBuf::from(home.at("Work/plan.txt"))]);
    free(core);
}

#[test]
fn the_built_in_drives_are_indexed_with_the_home_folder_until_turned_off() {
    let home = sample_home();
    let drive = TempFolder::new("folders-drive");
    drive.file("Sayusha/plan image.jpg");
    let data = TempFolder::new("folders-drive-data");
    let core = core_with_settings(&data);
    assert!(set_drives(core, &[drive.text()]));

    assert_eq!(
        index_folders(core, home.text(), data.text()),
        INDEX_FOLDER_STARTED
    );

    let image = [PathBuf::from(drive.at("Sayusha/plan image.jpg"))];
    eventually_finds(core, "plan image", &image);

    // Turned off, what is on them is no longer found; the home folder still is.
    let key = "files.built_in_drives";
    let turn = |on: bool| {
        // SAFETY: `key` outlives the call.
        unsafe { ferrolight_core_set_setting_bool(core, key.as_ptr(), key.len(), on) }
    };
    assert_eq!(turn(false), SET_SETTING_SAVED);
    eventually("only the home folder is indexed", || {
        files_found(core, "plan").len() == 3 && files_found(core, "plan image").is_empty()
    });

    assert_eq!(turn(true), SET_SETTING_SAVED);
    eventually_finds(core, "plan image", &image);
    free(core);
}

#[test]
fn the_built_in_drives_are_left_out_when_the_settings_do_not_index_the_home_folder() {
    let home = sample_home();
    let drive = TempFolder::new("folders-drive-not-home");
    drive.file("plan image.jpg");
    let data = TempFolder::new("folders-drive-not-home-data");
    let core = core_with_settings(&data);
    assert_eq!(
        set_folders(core, "files.indexed_folders", &["~/Work"]),
        SET_SETTING_SAVED
    );
    assert!(set_drives(core, &[drive.text()]));

    assert_eq!(
        index_folders(core, home.text(), data.text()),
        INDEX_FOLDER_STARTED
    );

    eventually_finds(core, "plan", &[PathBuf::from(home.at("Work/plan.txt"))]);
    free(core);
}

#[test]
fn own_folders_that_are_not_text_are_refused() {
    let core = ferrolight_core_new();
    let bad = [0xFFu8, 0xFE];
    let items = [FerrolightText {
        text: bad.as_ptr(),
        len: bad.len(),
    }];
    // SAFETY: `items` and the bytes it points at outlive the calls.
    unsafe {
        assert!(!ferrolight_core_set_own_folders(core, items.as_ptr(), 1));
        assert!(!ferrolight_core_set_own_folders(
            std::ptr::null_mut(),
            items.as_ptr(),
            1
        ));
        assert!(!ferrolight_core_set_own_folders(core, std::ptr::null(), 1));
    }
    free(core);
}

#[test]
fn a_folder_added_in_the_settings_is_found_by_its_own_name_and_the_home_folder_is_not() {
    let home = sample_home();
    let usb = TempFolder::new("folders-added");
    usb.file("Photos/beach.jpg");
    let data = TempFolder::new("folders-added-data");
    let core = core_with_settings(&data);
    assert_eq!(
        index_folders(core, home.text(), data.text()),
        INDEX_FOLDER_STARTED
    );

    assert_eq!(
        set_folders(core, "files.indexed_folders", &["~", &usb.at("Photos")]),
        SET_SETTING_SAVED
    );

    let photos = [PathBuf::from(usb.at("Photos"))];
    eventually("the added folder is found", || {
        items_found(core, "photos", KIND_FOLDER) == photos
    });
    assert!(items_found(core, "ferrolight-", KIND_FOLDER).is_empty());
    free(core);
}
