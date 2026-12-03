//! One store used from several threads at once, as the app's capture thread
//! and interface thread will use it.

mod support;

use std::sync::Arc;
use std::thread;

use ferrolight_clipboard::{ClipboardStore, Copied};
use support::{at, open, TempFolder};

#[test]
fn several_threads_can_record_and_search_at_once() {
    fn shared_between_threads<T: Send + Sync>() {}
    shared_between_threads::<ClipboardStore>();

    let folder = TempFolder::new("threads");
    let store = Arc::new(open(&folder));

    let threads: Vec<_> = (0..4)
        .map(|thread| {
            let store = Arc::clone(&store);
            thread::spawn(move || {
                for n in 0..25 {
                    store
                        .record(
                            Copied::text(format!("thread-{thread} copy {n}")),
                            at(thread * 100 + n),
                        )
                        .unwrap();
                    store.search("copy", 10);
                }
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }

    assert_eq!(store.search("", 1_000).len(), 100);
    assert_eq!(store.search("thread-2", 1_000).len(), 25);
}
