//! How long and how much the history keeps: unpinned entries last copied more
//! than the retention period ago are pruned, 30 days unless the settings say
//! otherwise, and the history holds at most 5,000 entries. The database file
//! shrinks when much of what it held is deleted.

mod support;

use std::fs;

use ferrolight_clipboard::{
    ClipboardStore, Content, Copied, ImageFormat, Recorded, Refusal, Settings,
};
use rusqlite::Connection;
use support::{added, at, open, previews, TempFolder, DAY, KEY};

#[test]
fn entries_last_copied_more_than_30_days_ago_are_pruned() {
    let folder = TempFolder::new("pruned");
    {
        let store = open(&folder);
        store
            .record(Copied::text("thirty days and a second old"), at(9))
            .unwrap();
        store
            .record(Copied::text("thirty days old"), at(10))
            .unwrap();

        assert_eq!(store.prune(at(30 * DAY + 10)).unwrap(), 1);

        assert_eq!(previews(&store.search("", 10)), ["thirty days old"]);
    }
    assert_eq!(previews(&open(&folder).search("", 10)), ["thirty days old"]);
}

#[test]
fn pinned_entries_are_never_pruned() {
    let folder = TempFolder::new("pinned-kept");
    let store = open(&folder);
    let pinned = added(
        store
            .record(Copied::text("door code 4417"), at(10))
            .unwrap(),
    );
    store.pin(pinned, true).unwrap();

    assert_eq!(store.prune(at(400 * DAY)).unwrap(), 0);

    assert_eq!(previews(&store.search("", 10)), ["door code 4417"]);
}

#[test]
fn recording_prunes_the_entries_past_the_retention_period() {
    let folder = TempFolder::new("recording-prunes");
    let store = open(&folder);
    store
        .record(Copied::text("from last season"), at(10))
        .unwrap();
    store
        .record(Copied::text("from last week"), at(25 * DAY))
        .unwrap();

    store
        .record(Copied::text("from today"), at(32 * DAY))
        .unwrap();

    assert_eq!(
        previews(&store.search("", 10)),
        ["from today", "from last week"]
    );
}

#[test]
fn copying_an_old_entry_again_keeps_it_for_another_retention_period() {
    let folder = TempFolder::new("renewed");
    let store = open(&folder);
    store.record(Copied::text("standup notes"), at(10)).unwrap();
    store
        .record(Copied::text("standup notes"), at(20 * DAY))
        .unwrap();

    assert_eq!(store.prune(at(45 * DAY)).unwrap(), 0);

    assert_eq!(previews(&store.search("", 10)), ["standup notes"]);
}

#[test]
fn the_retention_period_comes_from_the_settings_the_store_is_opened_with() {
    let folder = TempFolder::new("retention-setting");
    let store = ClipboardStore::open(folder.path(), KEY, Settings { retention_days: 7 }).unwrap();
    store
        .record(Copied::text("eight days old"), at(10))
        .unwrap();
    store
        .record(Copied::text("six days old"), at(2 * DAY + 10))
        .unwrap();

    assert_eq!(store.prune(at(8 * DAY + 10)).unwrap(), 1);

    assert_eq!(previews(&store.search("", 10)), ["six days old"]);
}

#[test]
fn a_retention_period_changed_while_the_store_is_open_applies_from_the_next_prune() {
    let folder = TempFolder::new("retention-changed");
    let store = open(&folder);
    store.record(Copied::text("two days old"), at(10)).unwrap();
    store
        .record(Copied::text("half a day old"), at(DAY + DAY / 2 + 10))
        .unwrap();

    store.set_retention(1);

    assert_eq!(store.prune(at(2 * DAY + 10)).unwrap(), 1);
    assert_eq!(previews(&store.search("", 10)), ["half a day old"]);
}

#[test]
fn a_full_history_of_5000_entries_makes_room_by_deleting_the_oldest_unpinned_entry() {
    let folder = TempFolder::new("full");
    {
        let store = open(&folder);
        let oldest = added(store.record(Copied::text("entry 0"), at(0)).unwrap());
        store.pin(oldest, true).unwrap();
        for n in 1..=5_000 {
            store
                .record(Copied::text(format!("entry {n}")), at(n))
                .unwrap();
        }

        let listed = store.search("", 10_000);
        assert_eq!(listed.len(), 5_000);
        assert_eq!(
            previews(&listed[..3]),
            ["entry 0", "entry 5000", "entry 4999"]
        );
        assert_eq!(listed[4_999].preview, "entry 2");
    }
    assert_eq!(open(&folder).search("", 10_000).len(), 5_000);
}

#[test]
fn a_history_of_5000_pinned_entries_keeps_nothing_more() {
    let folder = TempFolder::new("full-of-pins");
    let store = open(&folder);
    for n in 0..5_000 {
        let id = added(
            store
                .record(Copied::text(format!("pinned {n}")), at(n))
                .unwrap(),
        );
        store.pin(id, true).unwrap();
    }

    assert_eq!(
        store.record(Copied::text("one more"), at(5_000)).unwrap(),
        Recorded::Refused(Refusal::Full)
    );
    assert_eq!(store.search("", 10_000).len(), 5_000);
    assert!(store.search("one more", 10).is_empty());
}

const MB: usize = 1_000_000;

/// An image of 2 MB, unlike any other `n`'s.
fn large_image(n: u8) -> Copied {
    Copied::new(Content::Image {
        bytes: vec![n; 2 * MB],
        format: ImageFormat::Png,
        dimensions: None,
    })
}

/// How many bytes the files in `folder` take together.
fn bytes_on_disk(folder: &TempFolder) -> usize {
    fs::read_dir(folder.path())
        .unwrap()
        .map(|file| file.unwrap().metadata().unwrap().len() as usize)
        .sum()
}

/// Records a pinned text, then five large images, the last of them long after
/// the others.
fn record_large_images(store: &ClipboardStore) {
    let pinned = added(store.record(Copied::text("door code"), at(0)).unwrap());
    store.pin(pinned, true).unwrap();
    for n in 1..=4 {
        store.record(large_image(n), at(u64::from(n))).unwrap();
    }
    store.record(large_image(5), at(20 * DAY)).unwrap();
}

#[test]
fn pruning_large_entries_gives_their_space_back_to_the_disk() {
    let folder = TempFolder::new("space-pruned");
    let store = open(&folder);
    record_large_images(&store);
    assert!(bytes_on_disk(&folder) > 10 * MB);

    assert_eq!(store.prune(at(31 * DAY)).unwrap(), 4);

    let left = bytes_on_disk(&folder);
    assert!(left < 3 * MB, "{left} bytes are left on the disk");
    let kept = store.search("", 10);
    assert_eq!(kept.len(), 2);
    let image = store.get(kept[1].id).unwrap().unwrap();
    assert!(image.content == large_image(5).content);
}

#[test]
fn clearing_the_history_gives_its_space_back_to_the_disk() {
    let folder = TempFolder::new("space-cleared");
    let store = open(&folder);
    record_large_images(&store);

    store.clear().unwrap();

    let left = bytes_on_disk(&folder);
    assert!(left < MB, "{left} bytes are left on the disk");
    assert_eq!(previews(&store.search("", 10)), ["door code"]);
}

#[test]
fn a_history_made_before_it_could_shrink_gives_its_space_back_once_opened() {
    let folder = TempFolder::new("space-older-file");
    record_large_images(&open(&folder));
    {
        // As earlier versions made the file, and left it after pruning.
        let database = Connection::open(folder.path().join("clipboard-history.sqlite")).unwrap();
        database
            .execute_batch("PRAGMA auto_vacuum = NONE; VACUUM;")
            .unwrap();
        database
            .execute("DELETE FROM entry WHERE id BETWEEN 2 AND 5", [])
            .unwrap();
    }
    assert!(bytes_on_disk(&folder) > 10 * MB);

    let store = open(&folder);

    let left = bytes_on_disk(&folder);
    assert!(left < 3 * MB, "{left} bytes are left on the disk");
    assert_eq!(store.search("", 10).len(), 2);

    // From then on it shrinks as a new one does.
    for n in 1..=4 {
        store.record(large_image(n), at(20 * DAY)).unwrap();
    }
    store.clear().unwrap();
    let left = bytes_on_disk(&folder);
    assert!(left < MB, "{left} bytes are left on the disk");
    assert_eq!(previews(&store.search("", 10)), ["door code"]);
}
