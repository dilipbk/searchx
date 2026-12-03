//! Indexing a real folder: files and folders on disk are found by `search`, and
//! the index follows them as they are created, renamed, moved and deleted.
//!
//! Most tests bring the index in line with the disk with `Core::reconcile`, so
//! they do not depend on timing; the ones that check live watching wait up to
//! fifteen seconds for the index to catch up by itself.

mod support;

use std::fs;

use ferrolight_core::{Core, IndexState, Kind, Tier};
use support::{eventually, eventually_found, file, folder, found, TempFolder};

/// A Core indexing `tree`, already in line with the disk.
fn indexing(tree: &TempFolder) -> Core {
    let core = Core::new();
    core.index_folder(tree.path(), None).unwrap();
    core.reconcile();
    core
}

#[test]
fn files_and_folders_in_an_indexed_folder_are_found_with_their_full_paths() {
    let tree = TempFolder::new("found");
    tree.file("Documents/Taxes/receipt 2024.pdf");
    tree.file("receipt.txt");

    let core = indexing(&tree);

    assert_eq!(
        found(&core, "receipt"),
        [
            file(tree.at("Documents/Taxes/receipt 2024.pdf")),
            file(tree.at("receipt.txt")),
        ]
    );
    assert_eq!(found(&core, "taxes"), [folder(tree.at("Documents/Taxes"))]);
}

#[test]
fn the_indexed_folder_itself_is_not_an_item() {
    let tree = TempFolder::new("rootname");
    tree.file("inside.txt");

    let core = indexing(&tree);

    assert_eq!(found(&core, "rootname"), []);
    assert_eq!(found(&core, "inside"), [file(tree.at("inside.txt"))]);
}

#[test]
fn indexing_a_folder_that_does_not_exist_is_an_error() {
    let tree = TempFolder::new("missing");
    let core = Core::new();

    assert!(core.index_folder(&tree.at("not there"), None).is_err());
}

#[test]
fn a_file_created_after_indexing_is_found_once_the_index_is_reconciled() {
    let tree = TempFolder::new("created");
    tree.folder("Notes");
    let core = indexing(&tree);

    tree.file("Notes/shopping list.md");
    core.reconcile();

    assert_eq!(
        found(&core, "shopping"),
        [file(tree.at("Notes/shopping list.md"))]
    );
}

#[test]
fn a_deleted_file_is_not_found_once_the_index_is_reconciled() {
    let tree = TempFolder::new("deleted");
    tree.file("draft.txt");
    let core = indexing(&tree);

    tree.remove("draft.txt");
    core.reconcile();

    assert_eq!(found(&core, "draft"), []);
}

#[test]
fn a_renamed_file_is_found_by_its_new_name_only() {
    let tree = TempFolder::new("renamed");
    tree.file("Notes/old name.txt");
    let core = indexing(&tree);

    tree.rename("Notes/old name.txt", "Notes/new name.txt");
    core.reconcile();

    assert_eq!(found(&core, "old"), []);
    assert_eq!(found(&core, "new"), [file(tree.at("Notes/new name.txt"))]);
}

#[test]
fn a_renamed_folder_takes_everything_inside_it_to_its_new_path() {
    let tree = TempFolder::new("renamedfolder");
    tree.file("Holiday/Photos/beach.jpeg");
    let core = indexing(&tree);

    tree.rename("Holiday", "Holiday 2025");
    core.reconcile();

    assert_eq!(
        found(&core, "beach"),
        [file(tree.at("Holiday 2025/Photos/beach.jpeg"))]
    );
    assert_eq!(
        found(&core, "photos"),
        [folder(tree.at("Holiday 2025/Photos"))]
    );
    assert_eq!(found(&core, "holiday"), [folder(tree.at("Holiday 2025"))]);
}

#[test]
fn a_moved_folder_takes_everything_inside_it_to_its_new_path() {
    let tree = TempFolder::new("moved");
    tree.file("Inbox/Project X/plan.md");
    tree.file("Inbox/Project X/Design/sketch.png");
    tree.folder("Archive");
    let core = indexing(&tree);

    tree.rename("Inbox/Project X", "Archive/Project X");
    core.reconcile();

    assert_eq!(
        found(&core, "plan"),
        [file(tree.at("Archive/Project X/plan.md"))]
    );
    assert_eq!(
        found(&core, "sketch"),
        [file(tree.at("Archive/Project X/Design/sketch.png"))]
    );
    assert_eq!(
        found(&core, "project"),
        [folder(tree.at("Archive/Project X"))]
    );
}

#[test]
fn a_deleted_folder_takes_everything_inside_it() {
    let tree = TempFolder::new("deletedfolder");
    tree.file("Old Stuff/Deeper/forgotten.txt");
    tree.file("kept.txt");
    let core = indexing(&tree);

    tree.remove("Old Stuff");
    core.reconcile();

    assert_eq!(found(&core, "forgotten"), []);
    assert_eq!(found(&core, "deeper"), []);
    assert_eq!(found(&core, "old"), []);
    assert_eq!(found(&core, "kept"), [file(tree.at("kept.txt"))]);
}

#[test]
fn a_file_replaced_by_a_folder_of_the_same_name_is_found_as_a_folder() {
    let tree = TempFolder::new("replaced");
    tree.file("thing");
    let core = indexing(&tree);

    tree.remove("thing");
    tree.file("thing/inside.txt");
    core.reconcile();

    assert_eq!(found(&core, "thing"), [folder(tree.at("thing"))]);
    assert_eq!(found(&core, "inside"), [file(tree.at("thing/inside.txt"))]);
}

#[test]
fn files_on_disk_rank_by_how_recently_they_were_modified() {
    let tree = TempFolder::new("recency");
    tree.file("budget.xlsx");
    tree.file("budget-final.xlsx");
    tree.touch("budget.xlsx", 2);
    tree.touch("budget-final.xlsx", 9);
    let core = indexing(&tree);

    let names = |core: &Core| -> Vec<String> {
        core.search("budget", 50)
            .into_iter()
            .map(|result| result.name)
            .collect()
    };
    assert_eq!(names(&core), ["budget.xlsx", "budget-final.xlsx"]);

    tree.touch("budget-final.xlsx", 1);
    core.reconcile();

    assert_eq!(names(&core), ["budget-final.xlsx", "budget.xlsx"]);
}

#[test]
fn a_result_from_disk_carries_its_name_kind_tier_and_locator() {
    let tree = TempFolder::new("result");
    tree.file("Reports/annual report.pdf");
    let core = indexing(&tree);

    let results = core.search("annual report", 50);

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].kind, Kind::File);
    assert_eq!(results[0].name, "annual report.pdf");
    assert_eq!(results[0].tier, Some(Tier::NamePrefix));
    assert_eq!(
        results[0].locator,
        tree.at("Reports/annual report.pdf").to_str().unwrap()
    );
}

#[test]
fn the_contents_of_dependency_build_and_cache_folders_are_skipped_but_the_folders_are_found() {
    let tree = TempFolder::new("skipped");
    for skipped in [
        "node_modules",
        "__pycache__",
        "Pods",
        "DerivedData",
        "bower_components",
    ] {
        tree.file(&format!("app/{skipped}/hidden inside/needle.txt"));
    }
    tree.file("app/needle.txt");
    let core = indexing(&tree);

    assert_eq!(found(&core, "needle"), [file(tree.at("app/needle.txt"))]);
    assert_eq!(found(&core, "hidden inside"), []);
    assert_eq!(
        found(&core, "node_modules"),
        [folder(tree.at("app/node_modules"))]
    );
    assert_eq!(found(&core, "pods"), [folder(tree.at("app/Pods"))]);
    assert_eq!(
        found(&core, "deriveddata"),
        [folder(tree.at("app/DerivedData"))]
    );
}

#[test]
fn a_folder_holding_a_cache_directory_tag_has_its_contents_skipped() {
    let tree = TempFolder::new("cachedir");
    tree.file("project/target/CACHEDIR.TAG");
    tree.file("project/target/debug/needle.o");
    tree.file("project/src/needle.rs");
    let core = indexing(&tree);

    assert_eq!(
        found(&core, "needle"),
        [file(tree.at("project/src/needle.rs"))]
    );
    assert_eq!(found(&core, "cachedir"), []);
    assert_eq!(found(&core, "target"), [folder(tree.at("project/target"))]);
}

#[test]
fn caches_is_skipped_only_directly_inside_library() {
    let tree = TempFolder::new("caches");
    tree.file("Library/Caches/com.example/needle.cache");
    tree.file("Library/Preferences/needle.plist");
    tree.file("Work/Caches/needle.txt");
    let core = indexing(&tree);

    assert_eq!(
        found(&core, "needle"),
        [
            file(tree.at("Library/Preferences/needle.plist")),
            file(tree.at("Work/Caches/needle.txt")),
        ]
    );
    assert_eq!(
        found(&core, "caches"),
        [
            folder(tree.at("Library/Caches")),
            folder(tree.at("Work/Caches")),
        ]
    );
}

#[test]
fn other_apps_containers_directly_inside_library_have_their_contents_skipped() {
    // Reading inside these makes macOS ask whether Ferrolight may access data
    // from other apps, so they are never read; the folders themselves are found.
    let tree = TempFolder::new("containers");
    tree.file("Library/Containers/com.example.notes/Data/needle.db");
    tree.file("Library/Group Containers/group.com.example/needle.sqlite");
    tree.file("Library/Daemon Containers/0A1B2C/needle.plist");
    tree.file("Library/Preferences/needle.plist");
    tree.file("Work/Containers/needle.txt");
    let core = indexing(&tree);

    assert_eq!(
        found(&core, "needle"),
        [
            file(tree.at("Library/Preferences/needle.plist")),
            file(tree.at("Work/Containers/needle.txt")),
        ]
    );
    assert_eq!(
        found(&core, "containers"),
        [
            folder(tree.at("Library/Containers")),
            folder(tree.at("Library/Daemon Containers")),
            folder(tree.at("Library/Group Containers")),
            folder(tree.at("Work/Containers")),
        ]
    );
    assert_eq!(found(&core, "com.example"), []);
}

#[test]
fn the_contents_of_a_dot_folder_are_skipped_and_the_folder_is_found_only_by_a_dot_query() {
    let tree = TempFolder::new("dotfolder");
    tree.file(".git/objects/needle");
    tree.file(".config/needle.toml");
    tree.file("needle.md");
    let core = indexing(&tree);

    assert_eq!(found(&core, "needle"), [file(tree.at("needle.md"))]);
    assert_eq!(found(&core, "git"), []);
    assert_eq!(found(&core, ".git"), [folder(tree.at(".git"))]);
    assert_eq!(found(&core, ".config"), [folder(tree.at(".config"))]);
}

#[test]
fn dotfiles_are_indexed_but_found_only_by_a_query_starting_with_a_dot() {
    let tree = TempFolder::new("dotfiles");
    tree.file(".zshrc");
    tree.file("zshrc backup.txt");
    let core = indexing(&tree);

    assert_eq!(found(&core, "zshrc"), [file(tree.at("zshrc backup.txt"))]);
    assert_eq!(found(&core, ".zsh"), [file(tree.at(".zshrc"))]);
}

#[test]
fn a_package_is_one_file_item_and_nothing_inside_it_is_indexed() {
    let tree = TempFolder::new("packages");
    tree.file("Applications/Needle Maker.app/Contents/MacOS/needle");
    tree.file("Code/Needle.xcodeproj/project.pbxproj");
    tree.file("Photos/Needle Trip.photoslibrary/database/needle.db");
    tree.file("Code/Other.XCWORKSPACE/contents.xcworkspacedata");
    tree.file("Code/needle.swift");
    let core = indexing(&tree);

    assert_eq!(
        found(&core, "needle"),
        [
            file(tree.at("Applications/Needle Maker.app")),
            file(tree.at("Code/Needle.xcodeproj")),
            file(tree.at("Code/needle.swift")),
            file(tree.at("Photos/Needle Trip.photoslibrary")),
        ]
    );
    assert_eq!(found(&core, "contents"), []);
    assert_eq!(
        found(&core, "other"),
        [file(tree.at("Code/Other.XCWORKSPACE"))]
    );
}

#[cfg(unix)]
#[test]
fn links_are_indexed_as_files_and_never_followed() {
    let tree = TempFolder::new("links");
    tree.file("Real/needle.txt");
    std::os::unix::fs::symlink(tree.at("Real"), tree.at("Shortcut to Real")).unwrap();
    std::os::unix::fs::symlink(tree.at("nowhere"), tree.at("Broken link")).unwrap();
    let core = indexing(&tree);

    assert_eq!(found(&core, "needle"), [file(tree.at("Real/needle.txt"))]);
    assert_eq!(
        found(&core, "shortcut"),
        [file(tree.at("Shortcut to Real"))]
    );
    assert_eq!(found(&core, "broken"), [file(tree.at("Broken link"))]);
}

#[cfg(windows)]
#[test]
fn links_are_indexed_as_files_and_never_followed() {
    let tree = TempFolder::new("links");
    tree.file("Real/needle.txt");
    // Creating a link can need a privilege the runner may not have.
    if std::os::windows::fs::symlink_dir(tree.at("Real"), tree.at("Shortcut to Real")).is_err() {
        eprintln!("skipped: this account cannot create links");
        return;
    }
    let core = indexing(&tree);

    assert_eq!(found(&core, "needle"), [file(tree.at("Real/needle.txt"))]);
    assert_eq!(
        found(&core, "shortcut"),
        [file(tree.at("Shortcut to Real"))]
    );
}

#[cfg(unix)]
#[test]
fn a_file_that_cannot_be_read_is_still_indexed_by_its_name() {
    use std::os::unix::fs::PermissionsExt;
    let tree = TempFolder::new("unreadablefile");
    let secret = tree.file("secret.txt");
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).unwrap();

    let core = indexing(&tree);

    assert_eq!(found(&core, "secret"), [file(secret)]);
}

#[cfg(unix)]
#[test]
fn a_folder_that_cannot_be_read_is_skipped_quietly_and_counted() {
    use std::os::unix::fs::PermissionsExt;
    let tree = TempFolder::new("unreadable");
    tree.file("Locked/needle.txt");
    tree.file("Open/needle.txt");
    let locked = tree.at("Locked");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_dir(&locked).is_ok() {
        // Running with rights that read any folder: nothing can be locked here.
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        eprintln!("skipped: this account can read every folder");
        return;
    }

    let core = indexing(&tree);
    let status = core.index_status();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(found(&core, "needle"), [file(tree.at("Open/needle.txt"))]);
    assert_eq!(found(&core, "locked"), [folder(locked)]);
    assert_eq!(status.unreadable_folders, 1);
}

#[cfg(any(target_os = "linux", windows))]
#[test]
fn names_that_are_not_unicode_are_skipped_and_counted() {
    let tree = TempFolder::new("notunicode");
    tree.file("good needle.txt");
    fs::write(tree.path().join(not_unicode("bad needle")), b"").unwrap();

    let core = indexing(&tree);

    assert_eq!(found(&core, "needle"), [file(tree.at("good needle.txt"))]);
    assert_eq!(core.index_status().non_unicode_names, 1);
}

/// A file name that starts with `text` and then holds something that is not Unicode.
#[cfg(target_os = "linux")]
fn not_unicode(text: &str) -> std::ffi::OsString {
    use std::os::unix::ffi::OsStringExt;
    let mut bytes = text.as_bytes().to_vec();
    bytes.push(0xFF);
    std::ffi::OsString::from_vec(bytes)
}

/// A file name that starts with `text` and then holds something that is not Unicode.
#[cfg(windows)]
fn not_unicode(text: &str) -> std::ffi::OsString {
    use std::os::windows::ffi::OsStringExt;
    let mut units: Vec<u16> = text.encode_utf16().collect();
    // A lone surrogate: allowed in a Windows file name, but not Unicode text.
    units.push(0xD800);
    std::ffi::OsString::from_wide(&units)
}

#[test]
fn the_status_counts_files_and_folders_and_says_when_the_index_is_watching() {
    let tree = TempFolder::new("status");
    tree.file("a/one.txt");
    tree.file("a/b/two.txt");
    tree.file("three.txt");
    let core = Core::new();
    assert_eq!(core.index_status().state, IndexState::Idle);

    core.index_folder(tree.path(), None).unwrap();
    core.reconcile();
    let status = core.index_status();

    assert_eq!((status.files, status.folders), (3, 2));
    eventually("watching", || {
        core.index_status().state == IndexState::Watching
    });
}

#[test]
fn a_file_created_while_watching_is_found_without_reconciling() {
    let tree = TempFolder::new("livecreate");
    tree.folder("Inbox");
    let core = indexing(&tree);
    eventually("watching", || {
        core.index_status().state == IndexState::Watching
    });

    tree.file("Inbox/fresh idea.txt");
    tree.file("Brand New/Deeper/also fresh.txt");

    eventually_found(
        &core,
        "fresh",
        &[
            file(tree.at("Brand New/Deeper/also fresh.txt")),
            file(tree.at("Inbox/fresh idea.txt")),
        ],
    );
}

#[test]
fn a_file_renamed_or_deleted_while_watching_is_followed_without_reconciling() {
    let tree = TempFolder::new("liverename");
    tree.file("Notes/before.txt");
    tree.file("Notes/doomed.txt");
    let core = indexing(&tree);
    eventually("watching", || {
        core.index_status().state == IndexState::Watching
    });

    tree.rename("Notes/before.txt", "Notes/after.txt");
    tree.remove("Notes/doomed.txt");

    eventually_found(&core, "after", &[file(tree.at("Notes/after.txt"))]);
    eventually_found(&core, "before", &[]);
    eventually_found(&core, "doomed", &[]);
}

#[test]
fn a_file_written_to_while_watching_ranks_as_just_modified() {
    let tree = TempFolder::new("livewrite");
    tree.file("budget a.txt");
    tree.file("budget b.txt");
    tree.touch("budget a.txt", 5);
    tree.touch("budget b.txt", 2);
    let core = indexing(&tree);
    let names = |core: &Core| -> Vec<String> {
        core.search("budget", 50)
            .into_iter()
            .map(|result| result.name)
            .collect()
    };
    assert_eq!(names(&core), ["budget b.txt", "budget a.txt"]);
    eventually("watching", || {
        core.index_status().state == IndexState::Watching
    });

    fs::write(tree.at("budget a.txt"), b"new figures").unwrap();

    eventually("the written file to rank first", || {
        names(&core) == ["budget a.txt", "budget b.txt"]
    });
}

#[cfg(unix)]
#[test]
fn a_folder_made_readable_while_watching_has_its_contents_found() {
    use std::os::unix::fs::PermissionsExt;
    let tree = TempFolder::new("livereadable");
    tree.file("Locked/needle.txt");
    let locked = tree.at("Locked");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read_dir(&locked).is_ok() {
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        eprintln!("skipped: this account can read every folder");
        return;
    }
    let core = indexing(&tree);
    assert_eq!(found(&core, "needle"), []);
    eventually("watching", || {
        core.index_status().state == IndexState::Watching
    });

    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

    eventually_found(&core, "needle", &[file(tree.at("Locked/needle.txt"))]);
}

/// How many files the live folder-move and folder-delete tests put in a folder.
const MANY: usize = 500;

#[test]
fn a_folder_with_many_files_moved_while_watching_takes_its_contents_with_it() {
    let tree = TempFolder::new("livemove");
    for n in 0..MANY {
        tree.file(&format!(
            "Inbox/Big Project/part {}/piece {n:03}.txt",
            n % 10
        ));
    }
    tree.folder("Archive");
    let core = indexing(&tree);
    eventually("watching", || {
        core.index_status().state == IndexState::Watching
    });

    tree.rename("Inbox/Big Project", "Archive/Big Project");

    eventually_found(
        &core,
        "piece 007",
        &[file(tree.at("Archive/Big Project/part 7/piece 007.txt"))],
    );
    eventually("every piece moved", || {
        let pieces = found(&core, "piece");
        pieces.len() == MANY
            && pieces
                .iter()
                .all(|(_, path)| path.starts_with(tree.at("Archive/Big Project")))
    });
}

#[test]
fn a_folder_with_many_files_deleted_while_watching_takes_its_contents_with_it() {
    let tree = TempFolder::new("livedelete");
    for n in 0..MANY {
        tree.file(&format!("Old/part {}/piece {n:03}.txt", n % 10));
    }
    tree.file("kept piece.txt");
    let core = indexing(&tree);
    eventually("watching", || {
        core.index_status().state == IndexState::Watching
    });

    tree.remove("Old");

    eventually_found(&core, "piece", &[file(tree.at("kept piece.txt"))]);
    eventually_found(&core, "part", &[]);
}
