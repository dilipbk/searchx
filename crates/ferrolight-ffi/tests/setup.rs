//! First-run setup through the boundary: the core says whether it is due on
//! this computer and records when it is finished; the interface only asks.

mod support;

use std::{fs, ptr};

use ferrolight_ffi::{
    ferrolight_core_finish_setup, ferrolight_core_free, ferrolight_core_new,
    ferrolight_core_reset_settings, ferrolight_core_set_data_directory,
    ferrolight_core_set_setting_bool, ferrolight_core_setup_due, FerrolightCore,
};

use crate::support::TempFolder;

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

fn due(core: *const FerrolightCore) -> bool {
    // SAFETY: `core` is null or live.
    unsafe { ferrolight_core_setup_due(core) }
}

fn finish(core: *mut FerrolightCore) -> bool {
    // SAFETY: `core` is null or live.
    unsafe { ferrolight_core_finish_setup(core) }
}

#[test]
fn setup_is_due_on_first_run() {
    let folder = TempFolder::new("setup-first");
    let core = core_in(&folder);

    assert!(due(core));

    free(core);
}

#[test]
fn finished_setup_is_not_due_again_even_after_a_restart() {
    let folder = TempFolder::new("setup-restart");
    let core = core_in(&folder);

    assert!(finish(core));
    assert!(!due(core));
    free(core);

    let next = core_in(&folder);
    assert!(!due(next));
    free(next);
}

#[test]
fn quitting_midway_leaves_setup_due_with_the_answers_kept() {
    let folder = TempFolder::new("setup-midway");
    let core = core_in(&folder);
    let key = "general.start_at_login";
    // SAFETY: `key` outlives the call.
    unsafe { ferrolight_core_set_setting_bool(core, key.as_ptr(), key.len(), true) };
    free(core);

    let next = core_in(&folder);
    assert!(due(next));
    free(next);
    let text = fs::read_to_string(folder.path.join("settings.toml")).unwrap();
    assert!(text.contains("start_at_login = true"), "{text}");
}

#[test]
fn a_settings_file_copied_from_another_computer_still_leads_to_setup() {
    let old = TempFolder::new("setup-old");
    let core = core_in(&old);
    assert!(finish(core));
    free(core);

    let new = TempFolder::new("setup-new");
    fs::copy(
        old.path.join("settings.toml"),
        new.path.join("settings.toml"),
    )
    .unwrap();
    let copied = core_in(&new);

    assert!(due(copied));

    free(copied);
}

#[test]
fn resetting_the_settings_does_not_bring_setup_back() {
    let folder = TempFolder::new("setup-reset");
    let core = core_in(&folder);
    assert!(finish(core));

    // SAFETY: `core` is live.
    assert!(unsafe { ferrolight_core_reset_settings(core) });

    assert!(!due(core));
    free(core);
}

#[test]
fn a_core_with_no_data_directory_has_no_setup_to_go_through_or_finish() {
    let core = ferrolight_core_new();

    assert!(!due(core));
    assert!(!finish(core));

    free(core);
}

#[test]
fn a_null_core_has_no_setup_to_go_through_or_finish() {
    assert!(!due(ptr::null()));
    assert!(!finish(ptr::null_mut()));
}
