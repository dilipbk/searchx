//! An Instant Answer's "now" is in the system's time zone. A test binary of its
//! own, so the time zone it sets through `TZ` is seen by nothing else.

use std::ptr;

use ferrolight_ffi::{
    ferrolight_core_free, ferrolight_core_new, ferrolight_core_search, ferrolight_results_count,
    ferrolight_results_free, ferrolight_results_get, FerrolightResult,
};

const KIND_ANSWER: u32 = 3;

#[test]
fn a_time_without_a_place_is_read_in_the_systems_time_zone() {
    // Read by every operating system's time-zone lookup the core uses, before
    // anything in this process has asked for the time zone.
    std::env::set_var("TZ", "Asia/Kathmandu");
    let core = ferrolight_core_new();
    let query = "9:30 am in UTC";

    // SAFETY: `query` outlives the call.
    let results = unsafe { ferrolight_core_search(core, query.as_ptr(), query.len(), 50) };
    // SAFETY: `results` is alive until freed below.
    assert_eq!(unsafe { ferrolight_results_count(results) }, 1);
    let mut result = FerrolightResult {
        name: ptr::null(),
        name_len: 0,
        locator: ptr::null(),
        locator_len: 0,
        kind: 0,
        tier: 0,
        copied: ptr::null(),
        copied_len: 0,
        note: ptr::null(),
        note_len: 0,
        lead: ptr::null(),
        lead_len: 0,
        words: ptr::null(),
        words_len: 0,
        fill: ptr::null(),
        fill_len: 0,
        entry_id: 0,
        copied_at_ms: 0,
        source_app: ptr::null(),
        source_app_len: 0,
        content_kind: 0,
        entry_type: 0,
        colour: 0,
        has_picture: false,
        pinned: false,
        forgettable: false,
        choosable: false,
        may_show_in_field: true,
    };
    // SAFETY: `results` is alive and `result` is a valid place to write one.
    assert!(unsafe { ferrolight_results_get(results, 0, &mut result) });
    // SAFETY: the name is valid for its length until the Results are freed.
    let shown = unsafe { std::slice::from_raw_parts(result.name, result.name_len) };

    // 9:30 in Kathmandu (UTC+5:45) is 3:45 in UTC, the same day.
    assert_eq!(result.kind, KIND_ANSWER);
    assert_eq!(std::str::from_utf8(shown), Ok("3:45 AM"));

    // SAFETY: each is freed once, and not used again.
    unsafe {
        ferrolight_results_free(results);
        ferrolight_core_free(core);
    }
}
