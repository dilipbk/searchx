//! Indexing the folders the settings name: several at once, and folders left
//! out with everything in them.

mod support;

use std::fs;
use std::path::PathBuf;

use ferrolight_core::Core;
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
    home.file("Archive/2019/plan b.txt");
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
    assert!(found(&core, "2019").is_empty());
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
