//! The offer to move the app to the computer's applications folder: turned
//! down, it is not made again by the same version, and the next version makes
//! it once more. Kept in the data folder beside the settings file but never in
//! it, so a settings file copied to another computer does not answer for it.

mod support;

use std::fs;

use ferrolight_settings::{decline_move_offer, move_offer_due};
use support::TempFolder;

#[test]
fn the_offer_is_due_until_it_is_turned_down() {
    let folder = TempFolder::new("move-new");

    assert!(move_offer_due(folder.path(), "1.4.0"));
    assert!(move_offer_due(&folder.path().join("not yet made"), "1.4.0"));
}

#[test]
fn turned_down_it_is_not_due_again_for_the_same_version() {
    let folder = TempFolder::new("move-decline");

    decline_move_offer(folder.path(), "1.4.0").unwrap();

    assert!(!move_offer_due(folder.path(), "1.4.0"));
}

#[test]
fn the_next_version_offers_once_more() {
    let folder = TempFolder::new("move-next");

    decline_move_offer(folder.path(), "1.4.0").unwrap();
    assert!(move_offer_due(folder.path(), "1.4.1"));
    assert!(move_offer_due(folder.path(), "1.4.0.1"), "compared whole");

    decline_move_offer(folder.path(), "1.4.1").unwrap();
    assert!(!move_offer_due(folder.path(), "1.4.1"));
}

#[test]
fn turning_it_down_makes_the_data_folder_if_there_is_none() {
    let folder = TempFolder::new("move-make");
    let data = folder.path().join("Ferrolight");

    decline_move_offer(&data, "1.4.0").unwrap();

    assert!(!move_offer_due(&data, "1.4.0"));
}

#[test]
fn a_record_that_cannot_be_read_leaves_the_offer_due() {
    let folder = TempFolder::new("move-unreadable");
    fs::write(folder.path().join("move-declined"), [0xff, 0xfe, b'\n']).unwrap();

    assert!(move_offer_due(folder.path(), "1.4.0"));
}

#[test]
fn the_record_says_what_it_is_for_whoever_opens_the_data_folder() {
    let folder = TempFolder::new("move-text");

    decline_move_offer(folder.path(), "1.4.0").unwrap();

    let text = fs::read_to_string(folder.path().join("move-declined")).unwrap();
    assert!(text.starts_with("1.4.0\n"), "{text}");
    assert!(text.contains("Delete this file"), "{text}");
    assert!(!folder.path().join("move-declined.tmp").exists());
}
