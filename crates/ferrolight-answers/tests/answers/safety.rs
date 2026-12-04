//! `answer` runs on every keystroke, so it must give up on what would take too
//! long rather than hang.

use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

use ferrolight_answers::InstantAnswer;

use crate::support::ask;

/// Asks on another thread, failing the test if no reply comes within `limit`.
fn ask_within(query: &'static str, limit: Duration) -> (Option<InstantAnswer>, Duration) {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let start = Instant::now();
        let answer = ask(query);
        let _ = sender.send((answer, start.elapsed()));
    });
    receiver
        .recv_timeout(limit)
        .unwrap_or_else(|_| panic!("{query:?} took longer than {limit:?}"))
}

#[test]
fn gives_up_on_a_calculation_that_would_take_too_long() {
    for query in ["9^9^9^9", "1000000!", "10^10^10", "2^1000000"] {
        let (answer, took) = ask_within(query, Duration::from_secs(5));
        assert_eq!(answer, None, "for {query:?}");
        // The budget is about 50 ms of work; allow for a slow, busy machine.
        assert!(took < Duration::from_secs(1), "{query:?} took {took:?}");
    }
}
