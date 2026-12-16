//! The offer to move the app to the applications folder, through the boundary:
//! the core says whether this version may make it and records when it is turned
//! down; the interface only asks.

mod support;

use std::ptr;

use ferrolight_ffi::{
    ferrolight_core_decline_move_offer, ferrolight_core_free, ferrolight_core_move_offer_due,
    ferrolight_core_new, ferrolight_core_set_data_directory, FerrolightCore,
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

fn due(core: *const FerrolightCore, version: &str) -> bool {
    // SAFETY: `core` is null or live; `version` outlives the call.
    unsafe { ferrolight_core_move_offer_due(core, version.as_ptr(), version.len()) }
}

fn decline(core: *mut FerrolightCore, version: &str) -> bool {
    // SAFETY: `core` is null or live; `version` outlives the call.
    unsafe { ferrolight_core_decline_move_offer(core, version.as_ptr(), version.len()) }
}

#[test]
fn turned_down_the_offer_waits_for_the_next_version_even_after_a_restart() {
    let folder = TempFolder::new("move-restart");
    let core = core_in(&folder);
    assert!(due(core, "1.4.0"));

    assert!(decline(core, "1.4.0"));
    assert!(!due(core, "1.4.0"));
    free(core);

    let next = core_in(&folder);
    assert!(!due(next, "1.4.0"));
    assert!(due(next, "1.4.1"));
    free(next);
}

#[test]
fn a_core_with_no_data_directory_makes_no_offer_it_could_not_remember() {
    let core = ferrolight_core_new();

    assert!(!due(core, "1.4.0"));
    assert!(!decline(core, "1.4.0"));

    free(core);
}

#[test]
fn a_null_core_makes_no_offer() {
    assert!(!due(ptr::null(), "1.4.0"));
    assert!(!decline(ptr::null_mut(), "1.4.0"));
}
