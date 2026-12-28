//! Indexing the computer's built-in drives beside the folders the settings
//! name: a folder stands in for each drive.

mod support;

use std::path::PathBuf;
use std::time::SystemTime;

use ferrolight_core::{Core, IndexState, Kind};
use support::{eventually, eventually_found, file, folder, found, TempFolder};

/// A Core indexing `roots`, none of them the home folder unless it is called
/// `me`, and `drives`, saving its index in `data`, once it has read them and
/// follows their changes.
fn indexing(roots: &[PathBuf], drives: &[&TempFolder], data: Option<&TempFolder>) -> Core {
    let core = Core::new();
    let drives: Vec<PathBuf> = drives.iter().map(|drive| drive.path().into()).collect();
    let home = roots.iter().find(|root| root.ends_with("me"));
    core.index_folders_and_drives(
        home.map(PathBuf::as_path),
        roots,
        &drives,
        &[],
        data.map(TempFolder::path),
    )
    .unwrap();
    eventually("watching", || {
        core.index_status().state == IndexState::Watching
    });
    core
}

/// A system drive holding a person's home folder, with one more on it.
fn system_drive() -> TempFolder {
    let drive = TempFolder::new("system-drive");
    drive.file("Users/me/Documents/plan home.txt");
    drive.file("Users/someone else/plan theirs.txt");
    drive.file("Tools/plan tools.txt");
    drive
}

#[test]
fn a_folder_made_at_the_top_of_a_drive_and_what_is_in_it_are_found() {
    let home = TempFolder::new("drive-home");
    home.file("notes.txt");
    let drive = TempFolder::new("drive");
    drive.file("Sayusha/imagebaby.jpg");

    let core = indexing(&[home.path().into()], &[&drive], None);

    assert_eq!(found(&core, "sayusha"), [folder(drive.at("Sayusha"))]);
    assert_eq!(
        found(&core, "imagebaby"),
        [file(drive.at("Sayusha/imagebaby.jpg"))]
    );
    assert_eq!(found(&core, "notes"), [file(home.at("notes.txt"))]);
}

#[test]
fn what_windows_and_programs_keep_on_a_drive_is_not_read() {
    let drive = TempFolder::new("drive-programs");
    for skipped in [
        "Windows/System32/plan.dll",
        "program files/Editor/plan.exe",
        "Program Files (x86)/Editor/plan.exe",
        "ProgramData/Editor/plan.dat",
        "SteamLibrary/plan.vdf",
        "Games/Steam/steamapps/common/Game/plan.pak",
        "XboxGames/Game/plan.pak",
    ] {
        drive.file(skipped);
    }
    // The same names deeper in are a person's own.
    drive.file("Backup/Windows/plan old.txt");
    drive.file("Games/Steam/plan steam.txt");

    let core = indexing(&[], &[&drive], None);

    assert_eq!(
        found(&core, "plan"),
        [
            file(drive.at("Backup/Windows/plan old.txt")),
            file(drive.at("Games/Steam/plan steam.txt")),
        ]
    );
    // The folders themselves are found.
    assert_eq!(found(&core, "xboxgames"), [folder(drive.at("XboxGames"))]);
}

#[test]
fn a_folder_a_person_indexes_is_read_whole_whatever_its_folders_are_called() {
    let drive = TempFolder::new("drive-and-folder");
    drive.file("Program Files/Editor/plan.exe");

    // As with D:\ added in the settings: the drive is indexed as that folder.
    let core = indexing(&[drive.path().into()], &[&drive], None);

    assert_eq!(
        found(&core, "plan"),
        [file(drive.at("Program Files/Editor/plan.exe"))]
    );
}

#[test]
fn the_home_folder_on_a_drive_is_found_once_and_other_peoples_are_not_read() {
    let drive = system_drive();

    let core = indexing(&[drive.at("Users/me")], &[&drive], None);

    assert_eq!(
        found(&core, "plan"),
        [
            file(drive.at("Tools/plan tools.txt")),
            file(drive.at("Users/me/Documents/plan home.txt")),
        ]
    );
    assert_eq!(
        found(&core, "documents"),
        [folder(drive.at("Users/me/Documents"))]
    );
    assert!(!found(&core, "me").contains(&folder(drive.at("Users/me"))));
}

#[test]
fn a_users_folder_holding_no_indexed_folder_is_read() {
    let drive = system_drive();
    let home = TempFolder::new("drive-home-elsewhere");
    home.file("notes.txt");

    let core = indexing(&[home.path().into()], &[&drive], None);

    assert_eq!(found(&core, "plan").len(), 3);
}

#[test]
fn an_indexed_folder_deep_in_a_drive_is_found_once_with_what_is_beside_it() {
    let drive = TempFolder::new("drive-moved");
    drive.file("Me/Documents/Taxes/plan taxes.txt");
    drive.file("Me/plan beside.txt");
    drive.file("Program Files/Mine/plan mine.txt");

    let core = indexing(
        &[drive.at("Me/Documents"), drive.at("Program Files/Mine")],
        &[&drive],
        None,
    );

    assert_eq!(
        found(&core, "plan"),
        [
            file(drive.at("Me/Documents/Taxes/plan taxes.txt")),
            file(drive.at("Me/plan beside.txt")),
            file(drive.at("Program Files/Mine/plan mine.txt")),
        ]
    );
    assert_eq!(
        found(&core, "documents"),
        [folder(drive.at("Me/Documents"))]
    );
}

#[test]
fn a_drive_given_twice_is_found_once() {
    let drive = system_drive();

    let core = indexing(&[drive.at("Users/me")], &[&drive, &drive], None);

    assert_eq!(found(&core, "plan").len(), 2);
}

#[test]
fn a_drive_macos_starts_up_from_is_left_out() {
    let home = TempFolder::new("drive-mac-home");
    home.file("plan.txt");
    let other = TempFolder::new("drive-mac-other");
    other.file("System/Library/CoreServices/SystemVersion.plist");
    other.file("plan b.txt");

    let core = indexing(&[home.path().into()], &[&other], None);

    assert_eq!(found(&core, "plan"), [file(home.at("plan.txt"))]);
}

#[test]
fn changes_on_a_drive_and_in_the_home_folder_on_it_are_followed() {
    let drive = system_drive();
    drive.file("Windows/readme.txt");
    let core = indexing(&[drive.at("Users/me")], &[&drive], None);

    drive.file("Windows/fresh system.txt");
    drive.file("Users/someone else/fresh theirs.txt");
    drive.file("Tools/fresh tools.txt");
    drive.file("Sayusha/fresh image.jpg");
    drive.file("Users/me/Documents/fresh home.txt");

    eventually_found(
        &core,
        "fresh",
        &[
            file(drive.at("Sayusha/fresh image.jpg")),
            file(drive.at("Tools/fresh tools.txt")),
            file(drive.at("Users/me/Documents/fresh home.txt")),
        ],
    );
    drive.rename("Sayusha", "Pictures of Sayusha");
    eventually_found(
        &core,
        "fresh image",
        &[file(drive.at("Pictures of Sayusha/fresh image.jpg"))],
    );
}

#[test]
fn what_changed_on_a_drive_while_nothing_was_running_is_caught_up_with() {
    let drive = TempFolder::new("drive-restart");
    drive.file("One/plan moved.txt");
    drive.file("One/Trip/plan trip.txt");
    drive.file("One/plan gone.txt");
    drive.file("Two/plan kept.txt");
    drive.file("Three/plan three.txt");
    let data = TempFolder::new("drive-restart-data");
    drop(indexing(&[], &[&drive], Some(&data)));

    drive.rename("One/plan moved.txt", "Two/plan moved.txt");
    drive.rename("One/Trip", "Two/Trip");
    drive.remove("One/plan gone.txt");
    drive.remove("Three");
    drive.file("Four/Deep/plan new.txt");
    let core = indexing(&[], &[&drive], Some(&data));

    assert!(core.index_status().loaded_saved_index);
    assert_eq!(
        found(&core, "plan"),
        [
            file(drive.at("Four/Deep/plan new.txt")),
            file(drive.at("Two/Trip/plan trip.txt")),
            file(drive.at("Two/plan kept.txt")),
            file(drive.at("Two/plan moved.txt")),
        ]
    );
    assert_eq!(core.index_status().files, 4);
    assert_eq!(core.index_status().folders, 5);
}

#[test]
fn an_indexed_folder_on_a_drive_is_learned_about_as_any_folder_is() {
    let drive = TempFolder::new("drive-learned");
    drive.folder("Me/Report");
    drive.folder("Report 2");
    drive.touch_folder("Me/Report", 9);
    drive.touch_folder("Report 2", 1);
    let core = indexing(&[drive.at("Me/Report")], &[&drive], None);
    let first = |query: &str| core.search(query, 1)[0].locator.clone();
    let indexed = drive.at("Me/Report").to_str().unwrap().to_string();
    assert_ne!(first("rep"), indexed);

    core.record_pick("rep", Kind::Folder, &indexed, SystemTime::now())
        .unwrap();

    assert_eq!(first("rep"), indexed);
}

#[test]
fn a_folder_added_on_a_drive_is_listed_once_wherever_on_it_it_is() {
    let drive = TempFolder::new("drive-added");
    drive.file("Photos/beach.jpg");
    // The drive skips what is in this one, so only the added folder lists it.
    drive.file("Program Files/Tool/tool.txt");

    let core = indexing(
        &[drive.at("Photos"), drive.at("Program Files/Tool")],
        &[&drive],
        None,
    );

    assert_eq!(found(&core, "photos"), [folder(drive.at("Photos"))]);
    assert_eq!(
        found(&core, "tool"),
        [
            folder(drive.at("Program Files/Tool")),
            file(drive.at("Program Files/Tool/tool.txt")),
        ]
    );
    // Something changed beside it: the drive is listed again, without it.
    drive.file("Photos of us.txt");
    eventually_found(
        &core,
        "photos",
        &[
            folder(drive.at("Photos")),
            file(drive.at("Photos of us.txt")),
        ],
    );
}

#[test]
fn a_folder_added_since_its_drive_was_saved_is_listed_once_as_soon_as_it_is_loaded() {
    let drive = TempFolder::new("drive-added-later");
    drive.file("Photos/beach.jpg");
    drive.file("Plans/plan.txt");
    let data = TempFolder::new("drive-added-later-data");
    drop(indexing(&[], &[&drive], Some(&data)));

    let core = Core::new();
    core.index_folders_and_drives(
        None,
        &[drive.at("Photos")],
        &[drive.path().into()],
        &[],
        Some(data.path()),
    )
    .unwrap();

    assert!(core.index_status().loaded_saved_index);
    assert_eq!(found(&core, "photos"), [folder(drive.at("Photos"))]);
    assert_eq!(found(&core, "plan").len(), 2);
    core.reconcile();
    assert_eq!(found(&core, "photos"), [folder(drive.at("Photos"))]);
    assert_eq!(found(&core, "beach"), [file(drive.at("Photos/beach.jpg"))]);
}

#[test]
fn a_folder_no_longer_added_is_listed_by_its_drive_again() {
    let drive = TempFolder::new("drive-added-before");
    drive.file("Photos/beach.jpg");
    let data = TempFolder::new("drive-added-before-data");
    drop(indexing(&[drive.at("Photos")], &[&drive], Some(&data)));

    let core = indexing(&[], &[&drive], Some(&data));

    assert_eq!(found(&core, "photos"), [folder(drive.at("Photos"))]);
    assert_eq!(found(&core, "beach"), [file(drive.at("Photos/beach.jpg"))]);
}

/// A link's path is the added folder's own, and the folder it leads to is another.
#[cfg(unix)]
#[test]
fn an_added_link_on_a_drive_is_listed_once_beside_the_folder_it_leads_to() {
    let drive = TempFolder::new("drive-added-link");
    drive.file("Albums/beach.jpg");
    std::os::unix::fs::symlink(drive.at("Albums"), drive.at("Photos")).unwrap();

    let core = indexing(&[drive.at("Photos")], &[&drive], None);

    assert_eq!(found(&core, "photos"), [folder(drive.at("Photos"))]);
    assert_eq!(found(&core, "albums"), [folder(drive.at("Albums"))]);
}

/// Windows ignores case in a path, and a person may type one in the settings file.
#[cfg(windows)]
#[test]
fn a_folder_added_in_other_letters_than_it_has_on_its_drive_is_listed_once() {
    let drive = TempFolder::new("drive-added-case");
    drive.file("Photos/beach.jpg");

    let core = indexing(&[drive.at("photos")], &[&drive], None);

    assert_eq!(found(&core, "photos"), [folder(drive.at("photos"))]);
}
