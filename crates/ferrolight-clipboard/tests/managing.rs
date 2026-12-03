//! Managing the history: pinning, deleting, clearing and pausing.

mod support;

use ferrolight_clipboard::{Copied, Recorded, Refusal};
use support::{added, at, open, previews, TempFolder};

#[test]
fn pinned_entries_are_listed_before_the_others() {
    let folder = TempFolder::new("pinned-first");
    let store = open(&folder);
    let wifi = added(
        store
            .record(Copied::text("wifi password hunter2"), at(10))
            .unwrap(),
    );
    store
        .record(Copied::text("wifi name Home"), at(20))
        .unwrap();
    store
        .record(Copied::text("call the plumber"), at(30))
        .unwrap();

    assert!(store.pin(wifi, true).unwrap());

    let listed = store.search("", 10);
    assert_eq!(
        previews(&listed),
        [
            "wifi password hunter2",
            "call the plumber",
            "wifi name Home"
        ]
    );
    assert!(listed[0].pinned);
    assert!(!listed[1].pinned);
    assert_eq!(
        previews(&store.search("wifi", 10)),
        ["wifi password hunter2", "wifi name Home"]
    );
}

#[test]
fn an_entry_stays_pinned_until_it_is_unpinned_even_across_reopening() {
    let folder = TempFolder::new("pinned-kept");
    let older = {
        let store = open(&folder);
        let older = added(store.record(Copied::text("older"), at(10)).unwrap());
        store.record(Copied::text("newer"), at(20)).unwrap();
        store.pin(older, true).unwrap();
        older
    };

    let store = open(&folder);
    assert_eq!(previews(&store.search("", 10)), ["older", "newer"]);
    assert!(store.get(older).unwrap().unwrap().pinned);

    store.pin(older, false).unwrap();
    assert_eq!(previews(&store.search("", 10)), ["newer", "older"]);
    assert!(!store.get(older).unwrap().unwrap().pinned);
}

#[test]
fn a_deleted_entry_is_gone_for_good() {
    let folder = TempFolder::new("deleted");
    let secret = {
        let store = open(&folder);
        store.record(Copied::text("keep this"), at(10)).unwrap();
        let secret = added(store.record(Copied::text("bank PIN 4821"), at(20)).unwrap());

        assert!(store.delete(secret).unwrap());

        assert_eq!(previews(&store.search("", 10)), ["keep this"]);
        assert!(store.search("pin", 10).is_empty());
        assert_eq!(store.get(secret).unwrap(), None);
        assert!(!store.delete(secret).unwrap());
        assert!(!store.pin(secret, true).unwrap());
        secret
    };

    let store = open(&folder);
    assert_eq!(previews(&store.search("", 10)), ["keep this"]);
    assert_eq!(store.get(secret).unwrap(), None);
}

#[test]
fn the_id_of_a_deleted_entry_is_never_given_to_another() {
    let folder = TempFolder::new("ids");
    let deleted = {
        let store = open(&folder);
        let deleted = added(store.record(Copied::text("first"), at(10)).unwrap());
        store.delete(deleted).unwrap();
        deleted
    };

    let store = open(&folder);
    let next = added(store.record(Copied::text("second"), at(20)).unwrap());

    assert_ne!(next, deleted);
    assert_eq!(store.get(deleted).unwrap(), None);
}

#[test]
fn clearing_removes_every_entry_except_the_pinned_ones() {
    let folder = TempFolder::new("cleared");
    {
        let store = open(&folder);
        let address = added(
            store
                .record(Copied::text("14 Rue des Lilas, Lyon"), at(10))
                .unwrap(),
        );
        store.record(Copied::text("draft reply"), at(20)).unwrap();
        store.record(Copied::text("meeting link"), at(30)).unwrap();
        store.pin(address, true).unwrap();

        store.clear().unwrap();

        assert_eq!(previews(&store.search("", 10)), ["14 Rue des Lilas, Lyon"]);
        assert!(store.search("draft", 10).is_empty());
    }

    let store = open(&folder);
    assert_eq!(previews(&store.search("", 10)), ["14 Rue des Lilas, Lyon"]);
}

#[test]
fn clearing_everything_removes_the_pinned_entries_too() {
    let folder = TempFolder::new("cleared-everything");
    {
        let store = open(&folder);
        let pinned = added(store.record(Copied::text("pinned"), at(10)).unwrap());
        store.record(Copied::text("not pinned"), at(20)).unwrap();
        store.pin(pinned, true).unwrap();

        store.clear_everything().unwrap();

        assert!(store.search("", 10).is_empty());
    }

    let store = open(&folder);
    assert!(store.search("", 10).is_empty());
}

#[test]
fn nothing_is_recorded_while_recording_is_paused() {
    let folder = TempFolder::new("paused");
    let store = open(&folder);
    assert!(!store.is_paused());

    store.set_paused(true).unwrap();

    assert!(store.is_paused());
    assert_eq!(
        store
            .record(Copied::text("copied while paused"), at(10))
            .unwrap(),
        Recorded::Refused(Refusal::Paused)
    );
    assert!(store.search("", 10).is_empty());

    store.set_paused(false).unwrap();

    assert!(!store.is_paused());
    added(
        store
            .record(Copied::text("copied after resuming"), at(20))
            .unwrap(),
    );
    assert_eq!(previews(&store.search("", 10)), ["copied after resuming"]);
}

#[test]
fn a_paused_store_is_still_paused_when_it_is_opened_again() {
    let folder = TempFolder::new("paused-kept");
    open(&folder).set_paused(true).unwrap();

    let store = open(&folder);
    assert!(store.is_paused());
    assert_eq!(
        store
            .record(Copied::text("copied while paused"), at(10))
            .unwrap(),
        Recorded::Refused(Refusal::Paused)
    );

    store.set_paused(false).unwrap();
    assert!(!open(&folder).is_paused());
}
