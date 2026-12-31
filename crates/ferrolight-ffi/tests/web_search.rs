//! The row that offers to search the web for a Query that finds nothing on
//! this device, through the boundary. It only carries the address to open:
//! nothing is sent until the person chooses it.

use std::ptr;

use ferrolight_ffi::{
    ferrolight_core_free, ferrolight_core_new, ferrolight_core_record_pick,
    ferrolight_core_replace_items, ferrolight_core_search, ferrolight_results_count,
    ferrolight_results_free, ferrolight_results_get, FerrolightCore, FerrolightItem,
    FerrolightResult,
};

const KIND_APP: u32 = 0;
const KIND_SUGGESTION: u32 = 6;
const KIND_WEB_SEARCH: u32 = 8;
const TIER_NONE: u32 = u32::MAX;

/// A Result read back.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    kind: u32,
    name: String,
    locator: String,
    note: String,
    lead: String,
    tier: u32,
    forgettable: bool,
    choosable: bool,
    may_show_in_field: bool,
}

fn text(pointer: *const u8, len: usize) -> String {
    if pointer.is_null() {
        assert_eq!(len, 0);
        return String::new();
    }
    // SAFETY: the boundary promises each pointer is valid for its length until
    // the Results are freed, which they are not yet.
    let bytes = unsafe { std::slice::from_raw_parts(pointer, len) };
    String::from_utf8(bytes.to_vec()).expect("text from the boundary is UTF-8")
}

fn search_limited(core: *const FerrolightCore, query: &str, limit: usize) -> Vec<Shown> {
    // SAFETY: `query` outlives the call.
    let results = unsafe { ferrolight_core_search(core, query.as_ptr(), query.len(), limit) };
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
                forgettable: false,
                choosable: false,
                may_show_in_field: true,
            };
            // SAFETY: `results` is alive and `result` is a valid place to write.
            assert!(unsafe { ferrolight_results_get(results, index, &mut result) });
            Shown {
                kind: result.kind,
                name: text(result.name, result.name_len),
                locator: text(result.locator, result.locator_len),
                note: text(result.note, result.note_len),
                lead: text(result.lead, result.lead_len),
                tier: result.tier,
                forgettable: result.forgettable,
                choosable: result.choosable,
                may_show_in_field: result.may_show_in_field,
            }
        })
        .collect();
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_results_free(results) };
    shown
}

fn search(core: *const FerrolightCore, query: &str) -> Vec<Shown> {
    search_limited(core, query, 50)
}

fn web_rows(core: *const FerrolightCore, query: &str) -> Vec<Shown> {
    search(core, query)
        .into_iter()
        .filter(|shown| shown.kind == KIND_WEB_SEARCH)
        .collect()
}

fn replace_apps(core: *mut FerrolightCore, names: &[&str]) {
    let locators: Vec<String> = names
        .iter()
        .map(|name| format!("/Applications/{name}.app"))
        .collect();
    let items: Vec<FerrolightItem> = names
        .iter()
        .zip(&locators)
        .map(|(name, locator)| FerrolightItem {
            name: name.as_ptr(),
            name_len: name.len(),
            locator: locator.as_ptr(),
            locator_len: locator.len(),
        })
        .collect();
    // SAFETY: `items` and the text it points at outlive the call.
    assert!(unsafe { ferrolight_core_replace_items(core, KIND_APP, items.as_ptr(), items.len()) });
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

fn sample_core() -> *mut FerrolightCore {
    let core = ferrolight_core_new();
    replace_apps(core, &["Safari", "Notes"]);
    core
}

fn free(core: *mut FerrolightCore) {
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_core_free(core) };
}

#[test]
fn a_query_that_finds_nothing_offers_to_search_the_web_for_it_with_google() {
    let core = sample_core();

    let shown = search(core, "rust tauri");

    assert_eq!(
        shown,
        [Shown {
            kind: KIND_WEB_SEARCH,
            name: "rust tauri".to_string(),
            locator: "https://www.google.com/search?q=rust+tauri".to_string(),
            note: "Google".to_string(),
            lead: "Search the web for".to_string(),
            tier: TIER_NONE,
            forgettable: false,
            choosable: true,
            may_show_in_field: false,
        }]
    );
    free(core);
}

#[test]
fn the_query_is_searched_as_typed_with_its_ends_trimmed_and_every_reserved_character_encoded() {
    let core = sample_core();

    let shown = web_rows(core, "  c++ & \"rust\"/tauri?#=100% café ");

    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].name, "c++ & \"rust\"/tauri?#=100% café");
    assert_eq!(
        shown[0].locator,
        "https://www.google.com/search?q=c%2B%2B+%26+%22rust%22%2Ftauri%3F%23%3D100%25+caf%C3%A9"
    );
    free(core);
}

#[test]
fn no_web_row_is_offered_when_an_item_or_an_answer_is_found() {
    let core = sample_core();

    for query in ["saf", "notes", "sfr", "1 + 1", "100 f to c", "="] {
        assert!(!search(core, query).is_empty(), "{query:?} finds something");
        assert_eq!(web_rows(core, query), [], "{query:?}");
    }
    free(core);
}

#[test]
fn nothing_typed_offers_no_web_row() {
    let core = sample_core();

    for query in ["", "   ", "\t"] {
        assert_eq!(web_rows(core, query), [], "{query:?}");
    }
    free(core);
}

#[test]
fn a_scope_asks_only_for_what_is_on_this_device_so_it_offers_no_web_row() {
    let core = sample_core();

    for query in [
        "/file rust",
        "/app rust",
        "/folder rust",
        "/settings rust",
        "/clipboard rust",
    ] {
        assert_eq!(web_rows(core, query), [], "{query:?}");
    }
    free(core);
}

#[test]
fn a_path_that_names_no_scope_is_an_ordinary_query_and_can_be_searched_on_the_web() {
    let core = sample_core();

    assert_eq!(web_rows(core, "/usr/local/zqx").len(), 1);
    free(core);
}

#[test]
fn past_queries_suggested_do_not_stop_the_web_row_which_comes_last() {
    let core = ferrolight_core_new();
    replace_apps(core, &["Zettlr"]);
    assert!(record(core, "zettlr", KIND_APP, "/Applications/Zettlr.app"));
    // The app is gone; the Query it was chosen for is still in the history.
    replace_apps(core, &["Safari"]);

    let shown = search(core, "zet");

    assert_eq!(
        shown.iter().map(|shown| shown.kind).collect::<Vec<_>>(),
        [KIND_SUGGESTION, KIND_WEB_SEARCH]
    );
    assert_eq!(shown[0].name, "zettlr");
    assert_eq!(shown[1].name, "zet");
    // A past Query can be chosen, to type it again; it is a row.
    assert!(shown[0].choosable);
    assert!(!shown[0].may_show_in_field);
    free(core);
}

#[test]
fn the_web_row_counts_toward_the_limit() {
    let core = sample_core();

    assert_eq!(search_limited(core, "rust", 1).len(), 1);
    assert_eq!(search_limited(core, "rust", 0), []);
    free(core);
}

#[test]
fn a_web_search_is_not_an_item_and_cannot_be_recorded_as_chosen() {
    let core = sample_core();
    let locator = web_rows(core, "rust")[0].locator.clone();

    assert!(!record(core, "rust", KIND_WEB_SEARCH, &locator));
    free(core);
}
