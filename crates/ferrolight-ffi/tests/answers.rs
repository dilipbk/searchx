//! Instant Answers through the boundary, called with raw pointers and lengths
//! exactly as C would call them: the answer as the first Result, the exchange
//! rates the app downloads, and the calculation history.

mod support;

use std::ptr;

use ferrolight_ffi::{
    ferrolight_core_free, ferrolight_core_index_folder, ferrolight_core_new,
    ferrolight_core_replace_items, ferrolight_core_search, ferrolight_results_count,
    ferrolight_results_free, ferrolight_results_get, FerrolightCore, FerrolightItem,
    FerrolightResult,
};

use crate::support::{eventually, TempFolder};

const KIND_APP: u32 = 0;
const KIND_FILE: u32 = 1;
const KIND_ANSWER: u32 = 3;
const TIER_EXACT_NAME: u32 = 0;
const TIER_NAME_PREFIX: u32 = 1;
const TIER_SUBSTRING: u32 = 4;
const TIER_NONE: u32 = u32::MAX;
const INDEX_FOLDER_STARTED: u32 = 0;

/// One Result as read back across the boundary, every field copied out.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    name: String,
    locator: String,
    kind: u32,
    tier: u32,
    copied: String,
    note: String,
}

/// An Instant Answer as it should cross the boundary: shown as `name`, copied
/// as `copied`, with the Query it answers as its locator.
fn answer(name: &str, query: &str, copied: &str, note: &str) -> Shown {
    Shown {
        name: name.to_string(),
        locator: query.to_string(),
        kind: KIND_ANSWER,
        tier: TIER_NONE,
        copied: copied.to_string(),
        note: note.to_string(),
    }
}

/// An app, file or folder as it should cross the boundary.
fn item(name: &str, locator: &str, kind: u32, tier: u32) -> Shown {
    Shown {
        name: name.to_string(),
        locator: locator.to_string(),
        kind,
        tier,
        copied: String::new(),
        note: String::new(),
    }
}

/// Copies `len` bytes at `pointer` out as text.
fn text(pointer: *const u8, len: usize) -> String {
    if len == 0 {
        return String::new();
    }
    // SAFETY: the boundary promises each pointer is valid for its length until
    // the Results are freed, which they are not yet.
    let bytes = unsafe { std::slice::from_raw_parts(pointer, len) };
    String::from_utf8(bytes.to_vec()).expect("Result text is UTF-8")
}

/// Searches with a limit of `limit`, reads every Result and frees them.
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
            };
            // SAFETY: `results` is alive and `result` is a valid place to write one.
            assert!(unsafe { ferrolight_results_get(results, index, &mut result) });
            Shown {
                name: text(result.name, result.name_len),
                locator: text(result.locator, result.locator_len),
                kind: result.kind,
                tier: result.tier,
                copied: text(result.copied, result.copied_len),
                note: text(result.note, result.note_len),
            }
        })
        .collect();
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_results_free(results) };
    shown
}

/// The Results for `query`, at most 50.
fn search(core: *const FerrolightCore, query: &str) -> Vec<Shown> {
    search_limited(core, query, 50)
}

fn replace_apps(core: *mut FerrolightCore, apps: &[(&str, &str)]) {
    let items: Vec<FerrolightItem> = apps
        .iter()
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

/// Indexes `tree` without a data directory and waits until `path` is found by `query`.
fn index(core: *mut FerrolightCore, tree: &TempFolder, query: &str, path: &str) {
    let root = tree.text();
    // SAFETY: `root` outlives the call; a null data directory of length zero is allowed.
    let started =
        unsafe { ferrolight_core_index_folder(core, root.as_ptr(), root.len(), ptr::null(), 0) };
    assert_eq!(started, INDEX_FOLDER_STARTED);
    eventually("the indexed file is found", || {
        search(core, query)
            .iter()
            .any(|shown| shown.locator == path)
    });
}

fn free(core: *mut FerrolightCore) {
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_core_free(core) };
}

#[test]
fn a_calculable_query_has_its_instant_answer_first_ahead_of_every_app_file_and_folder() {
    let tree = TempFolder::new("answer-first");
    let receipt = tree.file("120 + 15% receipt.pdf");
    let core = ferrolight_core_new();
    replace_apps(core, &[("Budget 120 + 15%", "/Applications/Budget.app")]);
    index(core, &tree, "receipt", &receipt);

    assert_eq!(
        search(core, "120 + 15%"),
        [
            answer("138", "120 + 15%", "138", ""),
            item(
                "120 + 15% receipt.pdf",
                &receipt,
                KIND_FILE,
                TIER_NAME_PREFIX
            ),
            item(
                "Budget 120 + 15%",
                "/Applications/Budget.app",
                KIND_APP,
                TIER_SUBSTRING
            ),
        ]
    );
    free(core);
}

#[test]
fn a_query_that_is_not_a_calculation_has_only_its_items() {
    let core = ferrolight_core_new();
    replace_apps(
        core,
        &[
            ("Safari", "/Applications/Safari.app"),
            ("1Password", "/Applications/1Password.app"),
        ],
    );

    assert_eq!(
        search(core, "saf"),
        [item(
            "Safari",
            "/Applications/Safari.app",
            KIND_APP,
            TIER_NAME_PREFIX
        )]
    );
    assert_eq!(
        search(core, "1password"),
        [item(
            "1Password",
            "/Applications/1Password.app",
            KIND_APP,
            TIER_EXACT_NAME
        )]
    );
    free(core);
}

#[test]
fn the_answer_counts_toward_the_limit() {
    let core = ferrolight_core_new();
    replace_apps(core, &[("Budget 120 + 15%", "/Applications/Budget.app")]);

    assert_eq!(
        search_limited(core, "120 + 15%", 1),
        [answer("138", "120 + 15%", "138", "")]
    );
    assert_eq!(search_limited(core, "120 + 15%", 0), []);
    assert_eq!(search_limited(core, "120 + 15%", 2).len(), 2);
    free(core);
}
