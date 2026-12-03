//! How long the history keeps entries: unpinned entries last copied more than
//! the retention period ago are pruned, 30 days unless the settings say otherwise.

mod support;

use ferrolight_clipboard::{ClipboardStore, Copied, Settings};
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
