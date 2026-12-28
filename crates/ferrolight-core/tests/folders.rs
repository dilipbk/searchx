//! Indexing the folders the settings name: several at once, and folders left
//! out with everything in them.

mod support;

use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use ferrolight_core::{Core, Kind, Scope};
use support::{eventually, eventually_found, file, folder, found, TempFolder};

/// A Core indexing `indexed`, leaving out `excluded`, saving its index in `data`.
fn indexing(indexed: &[PathBuf], excluded: &[PathBuf], data: Option<&TempFolder>) -> Core {
    let core = Core::new();
    core.index_folders(indexed, excluded, data.map(TempFolder::path))
        .unwrap();
    core.reconcile();
    core
}

#[test]
fn files_in_every_indexed_folder_are_found_with_their_full_paths() {
    let work = TempFolder::new("work");
    let photos = TempFolder::new("photos");
    work.file("plan.txt");
    photos.file("Trips/plan.jpg");

    let core = indexing(&[work.path().into(), photos.path().into()], &[], None);

    assert_eq!(found(&core, "plan"), {
        let mut expected = vec![file(work.at("plan.txt")), file(photos.at("Trips/plan.jpg"))];
        expected.sort_by(|a, b| a.1.cmp(&b.1));
        expected
    });
    assert_eq!(found(&core, "trips"), [folder(photos.at("Trips"))]);
}

#[test]
fn an_excluded_folder_and_everything_in_it_are_left_out() {
    let home = TempFolder::new("excluded");
    home.file("Archive/old plan.txt");
    home.file("Archive/Trips/plan b.txt");
    home.file("Work/plan.txt");
    home.file("Archived plan.txt");

    let core = indexing(&[home.path().into()], &[home.at("Archive")], None);

    assert_eq!(
        found(&core, "plan"),
        [
            file(home.at("Archived plan.txt")),
            file(home.at("Work/plan.txt"))
        ]
    );
    assert!(found(&core, "archive")
        .iter()
        .all(|(_, path)| path != &home.at("Archive")));
    assert!(found(&core, "trips").is_empty());
}

#[test]
fn a_file_can_be_excluded_too() {
    let home = TempFolder::new("excluded-file");
    home.file("notes.txt");
    home.file("notes-private.txt");

    let core = indexing(&[home.path().into()], &[home.at("notes-private.txt")], None);

    assert_eq!(found(&core, "notes"), [file(home.at("notes.txt"))]);
}

#[test]
fn a_folder_inside_another_indexed_folder_is_indexed_once() {
    let home = TempFolder::new("nested");
    home.file("Documents/report.pdf");

    let core = indexing(&[home.path().into(), home.at("Documents")], &[], None);

    assert_eq!(
        found(&core, "report"),
        [file(home.at("Documents/report.pdf"))]
    );
    assert_eq!(found(&core, "documents"), [folder(home.at("Documents"))]);
}

#[test]
fn an_indexed_folder_inside_an_excluded_one_is_left_out() {
    let home = TempFolder::new("inside-excluded");
    home.file("Archive/Keep/report.pdf");
    home.file("Work/report.txt");

    let core = indexing(
        &[home.at("Work"), home.at("Archive/Keep")],
        &[home.at("Archive")],
        None,
    );

    assert_eq!(found(&core, "report"), [file(home.at("Work/report.txt"))]);
}

#[test]
fn a_folder_that_cannot_be_reached_is_skipped_and_the_others_are_indexed() {
    let home = TempFolder::new("missing");
    home.file("plan.txt");

    let core = indexing(&[home.at("Not There"), home.path().into()], &[], None);

    assert_eq!(found(&core, "plan"), [file(home.at("plan.txt"))]);
}

#[test]
fn when_no_folder_can_be_reached_indexing_is_an_error() {
    let home = TempFolder::new("none");
    let core = Core::new();

    assert!(core
        .index_folders(&[home.at("Not There")], &[], None)
        .is_err());
    assert!(core.index_folders(&[], &[], None).is_err());
}

#[test]
fn changes_in_every_indexed_folder_are_followed_and_those_in_an_excluded_one_are_not() {
    let work = TempFolder::new("follow-work");
    let photos = TempFolder::new("follow-photos");
    work.folder("Archive");
    let core = indexing(
        &[work.path().into(), photos.path().into()],
        &[work.at("Archive")],
        None,
    );

    work.file("Archive/budget old.txt");
    work.file("budget.txt");
    photos.file("budget.jpg");

    let mut expected = vec![file(work.at("budget.txt")), file(photos.at("budget.jpg"))];
    expected.sort_by(|a, b| a.1.cmp(&b.1));
    eventually_found(&core, "budget", &expected);
    core.reconcile();
    assert_eq!(found(&core, "budget"), expected);
}

#[test]
fn every_indexed_folder_is_saved_and_found_again_as_soon_as_it_is_loaded() {
    let work = TempFolder::new("saved-work");
    let photos = TempFolder::new("saved-photos");
    let data = TempFolder::new("saved-data");
    work.file("plan.txt");
    photos.file("plan.jpg");
    let indexed = [work.path().into(), photos.path().into()];
    {
        let core = indexing(&indexed, &[], Some(&data));
        core.save_index().unwrap();
    }

    let core = Core::new();
    core.index_folders(&indexed, &[], Some(data.path()))
        .unwrap();

    assert!(core.index_status().loaded_saved_index);
    let mut expected = vec![file(work.at("plan.txt")), file(photos.at("plan.jpg"))];
    expected.sort_by(|a, b| a.1.cmp(&b.1));
    assert_eq!(found(&core, "plan"), expected);
}

#[test]
fn a_folder_excluded_since_the_index_was_saved_is_left_out_as_soon_as_it_is_loaded() {
    let home = TempFolder::new("excluded-later");
    let data = TempFolder::new("excluded-later-data");
    home.file("Archive/plan old.txt");
    home.file("plan.txt");
    {
        let core = indexing(&[home.path().into()], &[], Some(&data));
        core.save_index().unwrap();
    }

    let core = Core::new();
    core.index_folders(
        &[home.path().into()],
        &[home.at("Archive")],
        Some(data.path()),
    )
    .unwrap();

    assert!(core.index_status().loaded_saved_index);
    assert_eq!(found(&core, "plan"), [file(home.at("plan.txt"))]);
}

#[test]
fn a_folder_added_since_the_index_was_saved_is_read_and_the_saved_ones_kept() {
    let work = TempFolder::new("added-work");
    let photos = TempFolder::new("added-photos");
    let data = TempFolder::new("added-data");
    work.file("plan.txt");
    photos.file("plan.jpg");
    {
        let core = indexing(&[work.path().into()], &[], Some(&data));
        core.save_index().unwrap();
    }

    let core = Core::new();
    core.index_folders(
        &[work.path().into(), photos.path().into()],
        &[],
        Some(data.path()),
    )
    .unwrap();

    assert!(core.index_status().loaded_saved_index);
    assert!(found(&core, "plan").contains(&file(work.at("plan.txt"))));
    let mut expected = vec![file(work.at("plan.txt")), file(photos.at("plan.jpg"))];
    expected.sort_by(|a, b| a.1.cmp(&b.1));
    eventually_found(&core, "plan", &expected);
}

#[test]
fn a_folder_no_longer_indexed_is_forgotten() {
    let work = TempFolder::new("dropped-work");
    let photos = TempFolder::new("dropped-photos");
    let data = TempFolder::new("dropped-data");
    work.file("plan.txt");
    photos.file("plan.jpg");
    {
        let core = indexing(
            &[work.path().into(), photos.path().into()],
            &[],
            Some(&data),
        );
        core.save_index().unwrap();
    }

    let core = Core::new();
    core.index_folders(&[work.path().into()], &[], Some(data.path()))
        .unwrap();

    assert_eq!(found(&core, "plan"), [file(work.at("plan.txt"))]);
}

#[test]
fn indexing_other_folders_replaces_the_ones_indexed_before() {
    let work = TempFolder::new("replaced-work");
    let photos = TempFolder::new("replaced-photos");
    work.file("plan.txt");
    photos.file("plan.jpg");
    let core = indexing(&[work.path().into()], &[], None);

    core.index_folders(&[photos.path().into()], &[], None)
        .unwrap();
    core.reconcile();

    assert_eq!(found(&core, "plan"), [file(photos.at("plan.jpg"))]);
    eventually("watching again", || {
        core.index_status().state == ferrolight_core::IndexState::Watching
            || core.index_status().state == ferrolight_core::IndexState::NotWatching
    });
    fs::write(photos.at("plan 2.jpg"), b"").unwrap();
    eventually_found(
        &core,
        "plan",
        &[file(photos.at("plan 2.jpg")), file(photos.at("plan.jpg"))],
    );
}

/// A Core indexing the home folder at `home`, then `added`, as the settings
/// name them, saving its index in `data`.
fn with_added(home: &TempFolder, added: &[PathBuf], data: Option<&TempFolder>) -> Core {
    let core = Core::new();
    let mut roots = vec![home.path().to_path_buf()];
    roots.extend(added.iter().cloned());
    core.index_folders_and_drives(
        Some(home.path()),
        &roots,
        &[],
        &[],
        data.map(TempFolder::path),
    )
    .unwrap();
    core
}

#[test]
fn an_added_folder_is_found_by_its_own_name_as_a_folder() {
    let home = TempFolder::new("own-name-home");
    let usb = TempFolder::new("own-name-usb");
    home.file("notes.txt");
    usb.file("Photos/Trip/beach.jpg");

    let core = with_added(&home, &[usb.at("Photos")], None);
    core.reconcile();

    assert_eq!(found(&core, "photos"), [folder(usb.at("Photos"))]);
    let photos = &core.search("photos", 1)[0];
    assert_eq!(photos.name, "Photos");
    assert_eq!(
        core.search_in("photos", Some(Scope::Folders), 9),
        std::slice::from_ref(photos)
    );
    assert!(core.search_in("photos", Some(Scope::Files), 9).is_empty());
    // With nothing typed, the folder Scope lists it beside the one in it.
    assert_eq!(core.search_in("", Some(Scope::Folders), 9).len(), 2);
    assert_eq!(core.index_status().folders, 2);
}

#[test]
fn the_home_folder_is_not_found_by_its_own_name() {
    let home = TempFolder::new("unlisted-home");
    let usb = TempFolder::new("unlisted-usb");
    home.file("notes.txt");
    usb.folder("Photos");

    let core = with_added(&home, &[usb.at("Photos")], None);
    core.reconcile();

    assert!(found(&core, "ferrolight-unlisted-home").is_empty());
    assert_eq!(
        core.search_in("", Some(Scope::Folders), 9).len(),
        1,
        "only the added folder is listed"
    );
}

#[test]
fn an_added_folder_inside_the_home_folder_is_listed_once() {
    let home = TempFolder::new("added-inside-home");
    home.file("Photos/beach.jpg");

    let core = with_added(&home, &[home.at("Photos"), home.at("Photos")], None);
    core.reconcile();

    assert_eq!(found(&core, "photos"), [folder(home.at("Photos"))]);
}

#[test]
fn an_added_folder_that_is_excluded_is_not_found_by_its_own_name() {
    let work = TempFolder::new("added-excluded");
    work.folder("Photos");
    work.file("Plans/plan.txt");

    let core = indexing(
        &[work.at("Plans"), work.at("Photos")],
        &[work.at("Photos")],
        None,
    );

    assert!(found(&core, "photos").is_empty());
    assert_eq!(found(&core, "plans"), [folder(work.at("Plans"))]);
}

#[test]
fn an_added_folder_is_learned_about_as_any_folder_is() {
    let home = TempFolder::new("added-learned-home");
    let usb = TempFolder::new("added-learned-usb");
    let data = TempFolder::new("added-learned-data");
    home.folder("Report 2");
    usb.folder("Report");
    home.touch_folder("Report 2", 1);
    usb.touch_folder("Report", 9);
    let added = usb.at("Report");
    let locator = added.to_str().unwrap().to_string();
    let first = |core: &Core, query: &str| core.search(query, 1)[0].locator.clone();
    {
        let core = with_added(&home, std::slice::from_ref(&added), None);
        core.set_data_directory(data.path());
        core.reconcile();
        // The one changed most recently comes first until something is learned.
        assert_ne!(first(&core, "rep"), locator);

        core.record_pick("rep", Kind::Folder, &locator, SystemTime::now())
            .unwrap();

        assert_eq!(first(&core, "rep"), locator);
    }

    let core = with_added(&home, &[added], None);
    core.set_data_directory(data.path());
    core.reconcile();

    assert_eq!(first(&core, "rep"), locator);
    // Its Frecency lists it with nothing typed.
    assert_eq!(first(&core, ""), locator);
}

#[test]
fn an_added_folder_ranks_by_when_it_last_changed() {
    let usb = TempFolder::new("added-recency");
    usb.folder("Report A");
    usb.folder("Report B");
    usb.touch_folder("Report A", 9);
    usb.touch_folder("Report B", 5);
    let core = indexing(&[usb.at("Report A"), usb.at("Report B")], &[], None);
    let first = || core.search("report", 1)[0].name.clone();
    assert_eq!(first(), "Report B");

    usb.touch_folder("Report A", 1);
    core.reconcile();

    assert_eq!(first(), "Report A");
}

#[test]
fn an_added_folder_that_goes_away_is_not_found_until_it_is_back() {
    let home = TempFolder::new("added-gone-home");
    let usb = TempFolder::new("added-gone-usb");
    usb.file("Photos/beach.jpg");
    let photos = usb.at("Photos");
    let core = with_added(&home, std::slice::from_ref(&photos), None);
    core.reconcile();
    // Picked, so it would be offered whatever its name.
    core.record_pick(
        "holiday",
        Kind::Folder,
        photos.to_str().unwrap(),
        SystemTime::now(),
    )
    .unwrap();
    assert_eq!(found(&core, "holiday"), [folder(photos.clone())]);

    usb.rename("Photos", "Away");
    core.reconcile();

    for query in ["photos", "beach", "holiday", ""] {
        assert!(found(&core, query).is_empty(), "{query:?}");
    }
    assert_eq!(core.index_status().folders, 0);

    usb.rename("Away", "Photos");
    core.reconcile();

    assert_eq!(found(&core, "photos"), [folder(photos.clone())]);
    assert_eq!(found(&core, "holiday"), [folder(photos)]);
}

#[test]
fn an_added_folder_removed_while_followed_is_no_longer_found() {
    let home = TempFolder::new("added-removed-home");
    let usb = TempFolder::new("added-removed-usb");
    usb.file("Photos/beach.jpg");
    let core = with_added(&home, &[usb.at("Photos")], None);
    eventually("watching", || {
        core.index_status().state == ferrolight_core::IndexState::Watching
    });

    usb.remove("Photos");

    eventually_found(&core, "photos", &[]);
}

#[test]
fn an_added_folder_is_found_as_soon_as_a_saved_index_is_loaded() {
    let home = TempFolder::new("added-saved-home");
    let usb = TempFolder::new("added-saved-usb");
    let data = TempFolder::new("added-saved-data");
    usb.file("Photos/beach.jpg");
    {
        let core = with_added(&home, &[usb.at("Photos")], Some(&data));
        core.reconcile();
        core.save_index().unwrap();
    }

    let core = with_added(&home, &[usb.at("Photos")], Some(&data));

    assert!(core.index_status().loaded_saved_index);
    assert_eq!(found(&core, "photos"), [folder(usb.at("Photos"))]);
    assert_eq!(found(&core, "beach"), [file(usb.at("Photos/beach.jpg"))]);
}
