//! Surviving a restart: the file index is saved, loaded into a fresh Core and
//! searched at once, and changes made on disk while no Core was running are
//! picked up after loading.

mod support;

use std::fs;
use std::path::{Path, PathBuf};

use ferrolight_core::{Core, IndexState, SearchResult};
use support::{eventually, eventually_found, file, folder, found, TempFolder};

/// A Core indexing `tree`, saving its index in `data`.
fn indexing(tree: &TempFolder, data: &TempFolder) -> Core {
    let core = Core::new();
    core.index_folder(tree.path(), Some(data.path())).unwrap();
    core
}

/// Every Result for a Query, in ranked order.
fn results(core: &Core, query: &str) -> Vec<SearchResult> {
    core.search(query, usize::MAX)
}

/// The one file the saved index is in.
fn saved_file(data: &TempFolder) -> PathBuf {
    let files: Vec<PathBuf> = fs::read_dir(data.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(
        files.len(),
        1,
        "the data directory holds one file: {files:?}"
    );
    files.into_iter().next().unwrap()
}

fn sample_tree(label: &str) -> TempFolder {
    let tree = TempFolder::new(label);
    tree.file("Documents/report 2024.pdf");
    tree.file("Documents/report 2025.pdf");
    tree.file("Music/Albums/Report Card.mp3");
    tree.file(".reportrc");
    tree.touch("Documents/report 2024.pdf", 30);
    tree.touch("Documents/report 2025.pdf", 3);
    tree.touch("Music/Albums/Report Card.mp3", 10);
    tree
}

#[test]
fn a_saved_index_gives_the_same_results_as_soon_as_it_is_loaded() {
    let tree = sample_tree("same");
    let data = TempFolder::new("same-data");
    let before = {
        let core = indexing(&tree, &data);
        core.reconcile();
        core.save_index().unwrap();
        (
            results(&core, "report"),
            results(&core, ".rep"),
            results(&core, "albums"),
        )
    };

    let core = indexing(&tree, &data);

    assert!(core.index_status().loaded_saved_index);
    let after = (
        results(&core, "report"),
        results(&core, ".rep"),
        results(&core, "albums"),
    );
    assert_eq!(after, before);
    assert_eq!(after.0.len(), 3);
    core.reconcile();
    let reconciled = (
        results(&core, "report"),
        results(&core, ".rep"),
        results(&core, "albums"),
    );
    assert_eq!(reconciled, before);
}

#[test]
fn the_index_is_saved_when_the_core_is_dropped() {
    let tree = sample_tree("dropped");
    let data = TempFolder::new("dropped-data");
    let before = {
        let core = indexing(&tree, &data);
        core.reconcile();
        results(&core, "report")
    };

    let core = indexing(&tree, &data);

    assert!(core.index_status().loaded_saved_index);
    assert_eq!(results(&core, "report"), before);
}

#[test]
fn changes_made_while_no_core_was_running_are_picked_up_after_loading() {
    let tree = TempFolder::new("offline");
    tree.file("Inbox/Project/plan.md");
    tree.file("Inbox/Project/Design/sketch.png");
    tree.file("Archive/keep.txt");
    tree.file("old name.txt");
    tree.file("doomed.txt");
    tree.file("Gone Folder/inside.txt");
    tree.file("dated.txt");
    tree.file("fresh.txt");
    tree.touch("dated.txt", 1);
    tree.touch("fresh.txt", 5);
    let data = TempFolder::new("offline-data");
    {
        let core = indexing(&tree, &data);
        core.reconcile();
    }

    tree.rename("Inbox/Project", "Archive/Project");
    tree.rename("old name.txt", "new name.txt");
    tree.remove("doomed.txt");
    tree.remove("Gone Folder");
    tree.file("Brand New/created.txt");
    tree.touch("dated.txt", 9);
    let core = indexing(&tree, &data);
    assert!(core.index_status().loaded_saved_index);
    core.reconcile();

    assert_eq!(
        found(&core, "plan"),
        [file(tree.at("Archive/Project/plan.md"))]
    );
    assert_eq!(
        found(&core, "sketch"),
        [file(tree.at("Archive/Project/Design/sketch.png"))]
    );
    assert_eq!(
        found(&core, "project"),
        [folder(tree.at("Archive/Project"))]
    );
    assert_eq!(found(&core, "old"), []);
    assert_eq!(found(&core, "new name"), [file(tree.at("new name.txt"))]);
    assert_eq!(found(&core, "doomed"), []);
    assert_eq!(found(&core, "inside"), []);
    assert_eq!(found(&core, "gone"), []);
    assert_eq!(
        found(&core, "created"),
        [file(tree.at("Brand New/created.txt"))]
    );
    let txt: Vec<String> = core
        .search("txt", 50)
        .into_iter()
        .map(|result| result.name)
        .filter(|name| name == "dated.txt" || name == "fresh.txt")
        .collect();
    assert_eq!(txt, ["fresh.txt", "dated.txt"]);
    let status = core.index_status();
    assert_eq!((status.files, status.folders), (7, 5));
}

#[test]
fn without_a_saved_index_the_folder_is_read_from_scratch() {
    let tree = sample_tree("scratch");
    let data = TempFolder::new("scratch-data");

    let core = indexing(&tree, &data);
    core.reconcile();

    assert!(!core.index_status().loaded_saved_index);
    assert_eq!(found(&core, "report").len(), 3);
}

/// Damages the saved index in `data` in one way per call, by `how`.
fn damage(data: &TempFolder, how: usize) {
    let path = saved_file(data);
    let mut bytes = fs::read(&path).unwrap();
    match how {
        // Cut short.
        0 => bytes.truncate(bytes.len() / 2),
        // A byte changed in the middle.
        1 => {
            let middle = bytes.len() / 2;
            bytes[middle] ^= 0x5A;
        }
        // Another version of the format.
        2 => bytes[8] = bytes[8].wrapping_add(1),
        // Not an index at all.
        3 => bytes = b"this is not an index".to_vec(),
        // Empty.
        _ => bytes.clear(),
    }
    fs::write(&path, bytes).unwrap();
}

#[test]
fn a_damaged_or_other_version_saved_index_is_ignored_and_the_folder_read_from_scratch() {
    for how in 0..5 {
        let tree = sample_tree("damaged");
        let data = TempFolder::new("damaged-data");
        {
            let core = indexing(&tree, &data);
            core.reconcile();
        }
        damage(&data, how);
        tree.file("Documents/report 2026.pdf");

        let core = indexing(&tree, &data);
        assert!(
            !core.index_status().loaded_saved_index,
            "damage {how} was not noticed"
        );
        core.reconcile();

        assert_eq!(found(&core, "report").len(), 4, "after damage {how}");
    }
}

#[test]
fn a_saved_index_of_another_folder_is_not_loaded() {
    let first = sample_tree("first");
    let second = TempFolder::new("second");
    second.file("other report.txt");
    let data = TempFolder::new("shared-data");
    {
        let core = indexing(&first, &data);
        core.reconcile();
    }

    let core = indexing(&second, &data);

    assert!(!core.index_status().loaded_saved_index);
    assert!(found(&core, "report")
        .iter()
        .all(|(_, path)| path.starts_with(second.path())));
    core.reconcile();
    assert_eq!(
        found(&core, "report"),
        [file(second.at("other report.txt"))]
    );
}

#[test]
fn saving_leaves_one_file_in_the_data_directory_and_saves_again_over_it() {
    let tree = sample_tree("onefile");
    let data = TempFolder::new("onefile-data");
    let core = indexing(&tree, &data);
    core.reconcile();
    core.save_index().unwrap();
    let saved = saved_file(&data);

    tree.file("Documents/report 2026.pdf");
    core.reconcile();
    core.save_index().unwrap();

    assert_eq!(saved_file(&data), saved);
    drop(core);
    let core = indexing(&tree, &data);
    assert_eq!(found(&core, "report").len(), 4);
}

#[test]
fn saving_without_a_data_directory_is_an_error() {
    let tree = sample_tree("nodata");
    let core = Core::new();
    core.index_folder(tree.path(), None).unwrap();

    assert!(core.save_index().is_err());
}

#[test]
fn a_data_directory_that_does_not_exist_yet_is_created_when_saving() {
    let tree = sample_tree("newdata");
    let data = TempFolder::new("newdata-parent");
    let inside = data.at("Ferrolight/Index");
    let core = Core::new();
    core.index_folder(tree.path(), Some(&inside)).unwrap();
    core.reconcile();

    core.save_index().unwrap();

    assert!(Path::new(&inside).is_dir());
}

#[test]
fn after_loading_the_index_catches_up_with_the_disk_by_itself() {
    let tree = sample_tree("catchup");
    let data = TempFolder::new("catchup-data");
    {
        let core = indexing(&tree, &data);
        core.reconcile();
    }
    tree.remove("Documents/report 2024.pdf");
    tree.file("Documents/report 2026.pdf");

    let core = indexing(&tree, &data);

    assert!(core.index_status().loaded_saved_index);
    eventually_found(
        &core,
        "report 20",
        &[
            file(tree.at("Documents/report 2025.pdf")),
            file(tree.at("Documents/report 2026.pdf")),
        ],
    );
}

#[test]
fn the_index_is_saved_as_soon_as_the_first_reading_ends() {
    let tree = sample_tree("first-save");
    let data = TempFolder::new("first-save-data");
    let core = indexing(&tree, &data);

    eventually("the folder is being watched", || {
        core.index_status().state == IndexState::Watching
    });

    // Saved now, not at the next periodic save a minute later: a Core that
    // starts while the first is still running loads it.
    saved_file(&data);
    let again = indexing(&tree, &data);
    assert!(again.index_status().loaded_saved_index);
    assert_eq!(results(&again, "report"), results(&core, "report"));
    assert_eq!(results(&again, "report").len(), 3);
}

#[test]
fn a_saved_index_that_is_still_current_is_not_written_again_after_loading() {
    let tree = sample_tree("still-current");
    // Fixed, so the folders are not listed with a newer time the second time.
    for folder in ["Documents", "Music/Albums", "Music"] {
        tree.touch_folder(folder, 3);
    }
    let data = TempFolder::new("still-current-data");
    {
        let core = indexing(&tree, &data);
        core.reconcile();
    }
    let saved = saved_file(&data);
    let written = fs::metadata(&saved).unwrap().modified().unwrap();
    std::thread::sleep(std::time::Duration::from_millis(50));

    let core = indexing(&tree, &data);
    assert!(core.index_status().loaded_saved_index);
    eventually("the folder is being watched", || {
        core.index_status().state == IndexState::Watching
    });

    assert_eq!(fs::metadata(&saved).unwrap().modified().unwrap(), written);
}
