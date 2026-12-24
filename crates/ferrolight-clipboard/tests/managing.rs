//! Managing the history: pinning, deleting, clearing and pausing, and naming
//! an entry by the number its id is handed out as.

mod support;

use ferrolight_clipboard::{Content, Copied, EntryId, Recorded, Refusal};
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

#[test]
fn an_entrys_number_names_the_same_entry_after_the_store_is_opened_again() {
    let folder = TempFolder::new("numbers");
    let number = {
        let store = open(&folder);
        let id = added(store.record(Copied::text("handed out"), at(10)).unwrap());
        store.record(Copied::text("newer"), at(20)).unwrap();
        id.number()
    };

    let store = open(&folder);
    let id = EntryId::from_number(number);

    assert_eq!(id.number(), number);
    let entry = store.get(id).unwrap().unwrap();
    assert_eq!(entry.content, Content::Text("handed out".to_string()));
    assert!(store.pin(id, true).unwrap());
    assert_eq!(previews(&store.search("", 10)), ["handed out", "newer"]);
}

#[test]
fn a_number_no_entry_has_names_nothing() {
    let folder = TempFolder::new("unknown-numbers");
    let store = open(&folder);
    let id = added(
        store
            .record(Copied::text("the only entry"), at(10))
            .unwrap(),
    );

    for number in [0, -1, id.number() + 1, i64::MAX, i64::MIN] {
        let unknown = EntryId::from_number(number);
        assert_eq!(store.get(unknown).unwrap(), None, "{number}");
        assert!(!store.pin(unknown, true).unwrap(), "{number}");
        assert!(!store.delete(unknown).unwrap(), "{number}");
    }
    assert_eq!(previews(&store.search("", 10)), ["the only entry"]);
}

#[test]
fn undoing_a_delete_puts_the_entry_back_as_it_was_and_where_it_was() {
    let folder = TempFolder::new("undo-delete");
    let store = open(&folder);
    let mut ids = Vec::new();
    for (text, second) in [("oldest", 10), ("middle", 20), ("newest", 30)] {
        ids.push(added(store.record(Copied::text(text), at(second)).unwrap()));
    }
    let before = (store.search("", 10), store.get(ids[1]).unwrap());

    assert!(store.delete(ids[1]).unwrap());
    store.record(Copied::text("copied since"), at(40)).unwrap();
    assert_eq!(store.undo_delete().unwrap(), Some(ids[1]));

    let after = store.search("", 10);
    assert_eq!(
        previews(&after),
        ["copied since", "newest", "middle", "oldest"]
    );
    assert_eq!(after[1..], before.0);
    assert_eq!(store.get(ids[1]).unwrap(), before.1);
    assert_eq!(previews(&store.search("middle", 10)), ["middle"]);
    drop(store);
    assert_eq!(open(&folder).search("", 10), after, "kept on the disk too");
}

#[test]
fn deletes_are_undone_last_first_and_a_pinned_entry_comes_back_pinned() {
    let folder = TempFolder::new("undo-deletes");
    let store = open(&folder);
    let first = added(store.record(Copied::text("first"), at(10)).unwrap());
    let second = added(store.record(Copied::text("second"), at(20)).unwrap());
    store.pin(first, true).unwrap();
    store.delete(first).unwrap();
    store.delete(second).unwrap();

    assert_eq!(store.undo_delete().unwrap(), Some(second));
    assert_eq!(store.undo_delete().unwrap(), Some(first));
    assert_eq!(store.undo_delete().unwrap(), None);

    let listed = store.search("", 10);
    assert_eq!(previews(&listed), ["first", "second"]);
    assert!(listed[0].pinned);
}

#[test]
fn an_entry_copied_again_since_it_was_deleted_is_not_put_back_twice() {
    let folder = TempFolder::new("undo-copied-again");
    let store = open(&folder);
    let deleted = added(store.record(Copied::text("the same"), at(10)).unwrap());
    store.delete(deleted).unwrap();
    let again = added(store.record(Copied::text("the same"), at(20)).unwrap());

    assert_eq!(store.undo_delete().unwrap(), Some(again));

    assert_eq!(previews(&store.search("", 10)), ["the same"]);
}

#[test]
fn a_delete_cannot_be_undone_once_forgotten_or_the_history_is_cleared() {
    let folder = TempFolder::new("undo-forgotten");
    let store = open(&folder);
    let forget: [fn(&ferrolight_clipboard::ClipboardStore); 3] = [
        |store| store.forget_deleted(),
        |store| store.clear().unwrap(),
        |store| store.clear_everything().unwrap(),
    ];
    for (second, forget) in (10..).zip(forget) {
        let id = added(store.record(Copied::text("secret"), at(second)).unwrap());
        store.delete(id).unwrap();

        forget(&store);

        assert_eq!(store.undo_delete().unwrap(), None);
        assert_eq!(store.search("", 10), []);
    }
}
