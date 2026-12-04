//! The folders the settings name, as paths on this computer.

use std::path::{Path, PathBuf};

use ferrolight_settings::{expand_folder, Settings};

#[test]
fn the_home_folder_is_written_as_a_tilde() {
    let home = Path::new("/Users/ada");

    assert_eq!(expand_folder("~", home), PathBuf::from("/Users/ada"));
    assert_eq!(
        expand_folder("~/Documents/Work", home),
        home.join("Documents").join("Work")
    );
    assert_eq!(
        expand_folder("~\\Documents\\Work", home),
        home.join("Documents").join("Work")
    );
}

#[test]
fn a_full_path_is_used_as_it_is() {
    let home = Path::new("/Users/ada");

    assert_eq!(
        expand_folder("/Volumes/Work", home),
        PathBuf::from("/Volumes/Work")
    );
    assert_eq!(expand_folder("C:\\Data", home), PathBuf::from("C:\\Data"));
}

#[test]
fn a_tilde_not_followed_by_a_separator_is_a_name_not_the_home_folder() {
    let home = Path::new("/Users/ada");

    assert_eq!(expand_folder("~ada/x", home), PathBuf::from("~ada/x"));
}

#[test]
fn the_settings_give_the_indexed_and_excluded_folders_as_paths() {
    let home = Path::new("/Users/ada");
    let settings = Settings {
        indexed_folders: vec!["~".into(), "/Volumes/Work".into()],
        excluded_folders: vec!["~/Archive".into()],
        ..Settings::default()
    };

    assert_eq!(
        settings.indexed_paths(home),
        [PathBuf::from("/Users/ada"), PathBuf::from("/Volumes/Work")]
    );
    assert_eq!(settings.excluded_paths(home), [home.join("Archive")]);
}
