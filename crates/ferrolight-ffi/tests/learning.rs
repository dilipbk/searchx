//! Learning from what is chosen, through the boundary: recording a Pick, the
//! `forgettable` flag of each Result, what is listed with nothing typed,
//! forgetting, and keeping what is learned in the data directory.

mod support;

use std::ptr;

use ferrolight_ffi::{
    ferrolight_core_forget, ferrolight_core_forget_learned, ferrolight_core_free,
    ferrolight_core_new, ferrolight_core_record_pick, ferrolight_core_replace_items,
    ferrolight_core_search, ferrolight_core_set_data_directory, ferrolight_results_count,
    ferrolight_results_free, ferrolight_results_get, FerrolightCore, FerrolightItem,
    FerrolightResult,
};

use crate::support::TempFolder;

const KIND_APP: u32 = 0;
const KIND_FILE: u32 = 1;
const KIND_ANSWER: u32 = 3;
const KIND_CLIPBOARD: u32 = 4;
const TIER_EXACT_NAME: u32 = 0;
const TIER_NAME_PREFIX: u32 = 1;
const TIER_NONE: u32 = u32::MAX;

/// A Result read back: name, locator, Kind code, Tier code, forgettable.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    name: String,
    locator: String,
    kind: u32,
    tier: u32,
    forgettable: bool,
}

const APPS: [&str; 3] = ["Tex", "TextEdit", "Tex Studio"];

fn locator(name: &str) -> String {
    format!("/Applications/{name}.app")
}

/// A core holding the sample apps.
fn core_with_apps() -> *mut FerrolightCore {
    let core = ferrolight_core_new();
    let locators: Vec<String> = APPS.iter().map(|name| locator(name)).collect();
    let items: Vec<FerrolightItem> = APPS
        .iter()
        .zip(&locators)
        .map(|(name, locator)| FerrolightItem {
            name: name.as_ptr(),
            name_len: name.len(),
            locator: locator.as_ptr(),
            locator_len: locator.len(),
        })
        .collect();
    // SAFETY: `core` is live, and `items` and the text it points at outlive the call.
    assert!(unsafe { ferrolight_core_replace_items(core, KIND_APP, items.as_ptr(), items.len()) });
    core
}

fn text(pointer: *const u8, len: usize) -> String {
    if pointer.is_null() {
        assert_eq!(len, 0);
        return String::new();
    }
    // SAFETY: the boundary promises each pointer is valid for its length until
    // the Results are freed, which they are not yet.
    let bytes = unsafe { std::slice::from_raw_parts(pointer, len) };
    String::from_utf8(bytes.to_vec()).expect("Result text is UTF-8")
}

fn search(core: *const FerrolightCore, query: &str) -> Vec<Shown> {
    // SAFETY: `query` outlives the call.
    let results = unsafe { ferrolight_core_search(core, query.as_ptr(), query.len(), 50) };
    assert!(!results.is_null());
    // SAFETY: `results` is alive until freed below.
    let count = unsafe { ferrolight_results_count(results) };
    let shown = (0..count)
        .map(|index| {
            let mut result = FerrolightResult {
                name: ptr::null(),
                name_len: 0,
                locator: ptr::null(),
                locator_len: 0,
                kind: u32::MAX - 1,
                tier: u32::MAX - 1,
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
                forgettable: true,
                choosable: false,
                may_show_in_field: true,
            };
            // SAFETY: `results` is alive and `result` is a valid place to write.
            assert!(unsafe { ferrolight_results_get(results, index, &mut result) });
            Shown {
                name: text(result.name, result.name_len),
                locator: text(result.locator, result.locator_len),
                kind: result.kind,
                tier: result.tier,
                forgettable: result.forgettable,
            }
        })
        .collect();
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_results_free(results) };
    shown
}

fn names(core: *const FerrolightCore, query: &str) -> Vec<String> {
    search(core, query)
        .into_iter()
        .map(|shown| shown.name)
        .collect()
}

fn record(core: *mut FerrolightCore, query: &str, kind: u32, locator: &str) -> bool {
    // SAFETY: `query` and `locator` outlive the call.
    unsafe {
        ferrolight_core_record_pick(
            core,
            query.as_ptr(),
            query.len(),
            kind,
            locator.as_ptr(),
            locator.len(),
        )
    }
}

fn forget(core: *mut FerrolightCore, query: &str, kind: u32, locator: &str) -> bool {
    // SAFETY: `query` and `locator` outlive the call.
    unsafe {
        ferrolight_core_forget(
            core,
            query.as_ptr(),
            query.len(),
            kind,
            locator.as_ptr(),
            locator.len(),
        )
    }
}

fn set_data_directory(core: *mut FerrolightCore, data: &TempFolder) -> bool {
    let path = data.text();
    // SAFETY: `path` outlives the call.
    unsafe { ferrolight_core_set_data_directory(core, path.as_ptr(), path.len()) }
}

fn free(core: *mut FerrolightCore) {
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_core_free(core) };
}

#[test]
fn nothing_is_forgettable_until_something_is_chosen() {
    let core = core_with_apps();

    assert_eq!(
        search(core, "tex"),
        [
            Shown {
                name: "Tex".to_string(),
                locator: locator("Tex"),
                kind: KIND_APP,
                tier: TIER_EXACT_NAME,
                forgettable: false,
            },
            Shown {
                name: "TextEdit".to_string(),
                locator: locator("TextEdit"),
                kind: KIND_APP,
                tier: TIER_NAME_PREFIX,
                forgettable: false,
            },
            Shown {
                name: "Tex Studio".to_string(),
                locator: locator("Tex Studio"),
                kind: KIND_APP,
                tier: TIER_NAME_PREFIX,
                forgettable: false,
            },
        ]
    );
    free(core);
}

#[test]
fn a_result_chosen_for_a_query_is_first_for_it_next_time_and_forgettable() {
    let core = core_with_apps();

    assert!(record(core, "tex", KIND_APP, &locator("Tex Studio")));

    let shown = search(core, "tex");
    assert_eq!(shown[0].name, "Tex Studio");
    assert!(shown[0].forgettable);
    assert!(!shown[1].forgettable);
    assert!(!shown[2].forgettable);
    free(core);
}

#[test]
fn with_nothing_typed_the_items_opened_most_are_listed_without_a_tier() {
    let core = core_with_apps();
    assert!(search(core, "").is_empty());

    assert!(record(core, "", KIND_APP, &locator("TextEdit")));
    assert!(record(core, "tex", KIND_APP, &locator("Tex Studio")));
    assert!(record(core, "tex", KIND_APP, &locator("Tex Studio")));

    let shown = search(core, "");
    assert_eq!(names(core, ""), ["Tex Studio", "TextEdit"]);
    assert!(shown
        .iter()
        .all(|shown| shown.tier == TIER_NONE && shown.forgettable));
    assert_eq!(search(core, "  ").len(), 2);
    free(core);
}

#[test]
fn a_forgotten_pick_no_longer_lifts_its_result() {
    let core = core_with_apps();
    assert!(record(core, "tex", KIND_APP, &locator("Tex Studio")));

    assert!(forget(core, "tex", KIND_APP, &locator("Tex Studio")));

    assert_eq!(names(core, "tex"), ["Tex", "Tex Studio", "TextEdit"]);
    assert!(search(core, "tex").iter().all(|shown| !shown.forgettable));
    assert!(!forget(core, "tex", KIND_APP, &locator("Tex Studio")));
    free(core);
}

#[test]
fn forgetting_with_nothing_typed_takes_an_item_off_the_list_with_its_picks() {
    let core = core_with_apps();
    assert!(record(core, "", KIND_APP, &locator("TextEdit")));
    assert!(record(core, "tex", KIND_APP, &locator("Tex Studio")));

    assert!(forget(core, "", KIND_APP, &locator("Tex Studio")));

    assert_eq!(names(core, ""), ["TextEdit"]);
    assert_eq!(names(core, "tex"), ["Tex", "TextEdit", "Tex Studio"]);
    assert!(!forget(core, "  ", KIND_APP, &locator("Tex Studio")));
    free(core);
}

#[test]
fn forgetting_everything_learned_brings_back_the_first_day_order() {
    let core = core_with_apps();
    assert!(record(core, "tex", KIND_APP, &locator("Tex Studio")));

    // SAFETY: `core` is live.
    assert!(unsafe { ferrolight_core_forget_learned(core) });

    assert_eq!(names(core, "tex"), ["Tex", "TextEdit", "Tex Studio"]);
    assert!(search(core, "").is_empty());
    free(core);
}

#[test]
fn what_is_learned_is_kept_in_the_data_directory_for_the_next_core() {
    let data = TempFolder::new("learned");
    let before = core_with_apps();
    assert!(set_data_directory(before, &data));
    assert!(record(before, "tex", KIND_APP, &locator("Tex Studio")));
    free(before);
    assert!(data.path.join("learned.txt").is_file());

    let after = core_with_apps();
    assert_eq!(names(after, "tex"), ["Tex", "TextEdit", "Tex Studio"]);
    assert!(set_data_directory(after, &data));
    assert_eq!(names(after, "tex")[0], "Tex Studio");
    free(after);
}

#[test]
fn only_apps_files_and_folders_with_a_locator_can_be_chosen() {
    let core = core_with_apps();

    for kind in [KIND_ANSWER, KIND_CLIPBOARD, 99] {
        assert!(!record(core, "tex", kind, &locator("Tex Studio")), "{kind}");
        assert!(!forget(core, "tex", kind, &locator("Tex Studio")), "{kind}");
    }
    assert!(!record(core, "tex", KIND_APP, ""));
    assert_eq!(names(core, "tex"), ["Tex", "TextEdit", "Tex Studio"]);

    // A file not in any index can be recorded; it is listed once it is found.
    assert!(record(core, "notes", KIND_FILE, "/nowhere/notes.txt"));
    assert!(search(core, "").is_empty());
    free(core);
}

#[test]
fn answers_are_never_forgettable() {
    let core = core_with_apps();

    let shown = search(core, "1 + 1");
    assert_eq!(shown[0].kind, KIND_ANSWER);
    assert!(!shown[0].forgettable);
    free(core);
}

#[test]
fn a_null_core_is_refused_by_the_learning_calls() {
    let query = "tex";
    let locator = locator("Tex");
    // SAFETY: null is a documented argument for each of these calls.
    unsafe {
        assert!(!ferrolight_core_record_pick(
            ptr::null_mut(),
            query.as_ptr(),
            query.len(),
            KIND_APP,
            locator.as_ptr(),
            locator.len()
        ));
        assert!(!ferrolight_core_forget(
            ptr::null_mut(),
            query.as_ptr(),
            query.len(),
            KIND_APP,
            locator.as_ptr(),
            locator.len()
        ));
        assert!(!ferrolight_core_forget_learned(ptr::null_mut()));
    }
}
