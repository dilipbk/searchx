//! The boundary as a native interface sees it: the C header and the functions
//! behind it, called with raw pointers and lengths exactly as C would call them.

use std::ptr;

use ferrolight_ffi::{
    ferrolight_abi_version, ferrolight_core_free, ferrolight_core_new,
    ferrolight_core_replace_items, ferrolight_core_search, ferrolight_results_count,
    ferrolight_results_free, ferrolight_results_get, FerrolightCore, FerrolightItem,
    FerrolightResult, FerrolightResults,
};

const KIND_APP: u32 = 0;
const TIER_EXACT_NAME: u32 = 0;
const TIER_NAME_PREFIX: u32 = 1;
const TIER_WORD_PREFIX: u32 = 2;
const TIER_INITIALS: u32 = 3;
const TIER_SUBSTRING: u32 = 4;
const TIER_LOOSE: u32 = 5;

/// One Result as read back across the boundary: name, locator, Kind code, Tier code.
type Row = (String, String, u32, u32);

fn row(name: &str, locator: &str, kind: u32, tier: u32) -> Row {
    (name.to_string(), locator.to_string(), kind, tier)
}

/// Borrows `(name, locator)` byte strings as the pointer-and-length pairs C passes.
fn items(pairs: &[(&[u8], &[u8])]) -> Vec<FerrolightItem> {
    pairs
        .iter()
        .map(|(name, locator)| FerrolightItem {
            name: name.as_ptr(),
            name_len: name.len(),
            locator: locator.as_ptr(),
            locator_len: locator.len(),
        })
        .collect()
}

fn replace_apps(core: *mut FerrolightCore, pairs: &[(&[u8], &[u8])]) -> bool {
    let items = items(pairs);
    // SAFETY: `items` and the bytes it points at outlive the call.
    unsafe { ferrolight_core_replace_items(core, KIND_APP, items.as_ptr(), items.len()) }
}

fn search(core: *const FerrolightCore, query: &[u8]) -> *mut FerrolightResults {
    // SAFETY: `query` outlives the call.
    unsafe { ferrolight_core_search(core, query.as_ptr(), query.len(), 50) }
}

/// Reads every Result, copying its text out while the Results are alive.
fn rows(results: *const FerrolightResults) -> Vec<Row> {
    // SAFETY: `results` came from `ferrolight_core_search` and has not been freed.
    let count = unsafe { ferrolight_results_count(results) };
    (0..count)
        .map(|index| {
            let result = get(results, index).expect("every index below the count has a Result");
            // SAFETY: the boundary promises each pointer is valid for its length
            // until the Results are freed, which they are not yet.
            let text = |pointer: *const u8, len: usize| unsafe {
                String::from_utf8(std::slice::from_raw_parts(pointer, len).to_vec())
                    .expect("Result text is UTF-8")
            };
            (
                text(result.name, result.name_len),
                text(result.locator, result.locator_len),
                result.kind,
                result.tier,
            )
        })
        .collect()
}

fn get(results: *const FerrolightResults, index: usize) -> Option<FerrolightResult> {
    let mut result = FerrolightResult {
        name: ptr::null(),
        name_len: 0,
        locator: ptr::null(),
        locator_len: 0,
        kind: u32::MAX,
        tier: u32::MAX,
    };
    // SAFETY: `result` is a valid place to write one Result.
    unsafe { ferrolight_results_get(results, index, &mut result) }.then_some(result)
}

/// Searches, reads every Result and frees them.
fn ranked(core: *const FerrolightCore, query: &[u8]) -> Vec<Row> {
    let results = search(core, query);
    let rows = rows(results);
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_results_free(results) };
    rows
}

fn free(core: *mut FerrolightCore) {
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_core_free(core) };
}

#[test]
fn reports_abi_version_three() {
    assert_eq!(ferrolight_abi_version(), 3);
}

#[test]
fn a_new_core_finds_nothing() {
    let core = ferrolight_core_new();
    assert!(!core.is_null());

    assert_eq!(ranked(core, b"safari"), []);

    free(core);
}

#[test]
fn apps_given_to_the_core_come_back_as_results_with_name_locator_kind_and_tier() {
    let core = ferrolight_core_new();
    assert!(replace_apps(
        core,
        &[
            (b"Safari", b"/Applications/Safari.app"),
            (b"Notes", b"/System/Applications/Notes.app"),
        ],
    ));

    assert_eq!(
        ranked(core, b"saf"),
        [row(
            "Safari",
            "/Applications/Safari.app",
            KIND_APP,
            TIER_NAME_PREFIX
        )]
    );

    free(core);
}

#[test]
fn each_tier_crosses_the_boundary_as_its_documented_code() {
    let core = ferrolight_core_new();
    assert!(replace_apps(
        core,
        &[
            (b"Notes", b"/a"),
            (b"Notes Helper", b"/b"),
            (b"My Notes", b"/c"),
            (b"Nightly Old Tool Easy Set", b"/d"),
            (b"Banknotes", b"/e"),
            (b"Not Everything Shown", b"/f"),
        ],
    ));

    let tiers: Vec<(String, u32)> = ranked(core, b"notes")
        .into_iter()
        .map(|(name, _, _, tier)| (name, tier))
        .collect();

    assert_eq!(
        tiers,
        [
            ("Notes".to_string(), TIER_EXACT_NAME),
            ("Notes Helper".to_string(), TIER_NAME_PREFIX),
            ("My Notes".to_string(), TIER_WORD_PREFIX),
            ("Nightly Old Tool Easy Set".to_string(), TIER_INITIALS),
            ("Banknotes".to_string(), TIER_SUBSTRING),
        ]
    );
    // A Loose match is shown only when nothing better matched, so it needs a
    // Query of its own.
    assert_eq!(
        ranked(core, b"nvrthng")
            .into_iter()
            .map(|(name, _, _, tier)| (name, tier))
            .collect::<Vec<_>>(),
        [("Not Everything Shown".to_string(), TIER_LOOSE)]
    );

    free(core);
}

#[test]
fn non_ascii_names_and_queries_cross_intact() {
    let core = ferrolight_core_new();
    assert!(replace_apps(
        core,
        &[(
            "Café Ünïcode 東京".as_bytes(),
            "/Applications/Café Ünïcode 東京.app".as_bytes()
        )],
    ));

    assert_eq!(
        ranked(core, "café".as_bytes()),
        [row(
            "Café Ünïcode 東京",
            "/Applications/Café Ünïcode 東京.app",
            KIND_APP,
            TIER_NAME_PREFIX
        )]
    );

    free(core);
}

#[test]
fn replacing_the_apps_forgets_the_old_ones() {
    let core = ferrolight_core_new();
    assert!(replace_apps(
        core,
        &[(b"Safari", b"/Applications/Safari.app")]
    ));

    assert!(replace_apps(
        core,
        &[(b"Notes", b"/Applications/Notes.app")]
    ));

    assert_eq!(ranked(core, b"safari"), []);
    assert_eq!(
        ranked(core, b"notes"),
        [row(
            "Notes",
            "/Applications/Notes.app",
            KIND_APP,
            TIER_EXACT_NAME
        )]
    );

    free(core);
}

#[test]
fn results_stay_valid_after_the_apps_are_replaced_and_the_core_is_freed() {
    let core = ferrolight_core_new();
    assert!(replace_apps(
        core,
        &[(b"Safari", b"/Applications/Safari.app")]
    ));
    let results = search(core, b"safari");

    assert!(replace_apps(
        core,
        &[(b"Notes", b"/Applications/Notes.app")]
    ));
    free(core);

    assert_eq!(
        rows(results),
        [row(
            "Safari",
            "/Applications/Safari.app",
            KIND_APP,
            TIER_EXACT_NAME
        )]
    );
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_results_free(results) };
}

#[test]
fn the_limit_caps_the_number_of_results() {
    let core = ferrolight_core_new();
    assert!(replace_apps(
        core,
        &[
            (b"Notes", b"/a"),
            (b"Notes Two", b"/b"),
            (b"Notes Three", b"/c")
        ],
    ));

    let query = b"notes";
    // SAFETY: `query` outlives the call.
    let results = unsafe { ferrolight_core_search(core, query.as_ptr(), query.len(), 2) };

    // SAFETY: `results` is alive.
    assert_eq!(unsafe { ferrolight_results_count(results) }, 2);
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_results_free(results) };
    free(core);
}

#[test]
fn an_unknown_kind_code_is_refused_and_changes_nothing() {
    let core = ferrolight_core_new();
    assert!(replace_apps(core, &[(b"Safari", b"/a")]));
    let replacement = items(&[(b"Notes", b"/b")]);

    // SAFETY: `replacement` outlives the call.
    let replaced =
        unsafe { ferrolight_core_replace_items(core, 99, replacement.as_ptr(), replacement.len()) };

    assert!(!replaced);
    assert_eq!(ranked(core, b"safari").len(), 1);
    assert_eq!(ranked(core, b"notes"), []);
    free(core);
}

#[test]
fn a_null_core_is_handled_by_every_call() {
    let query = b"saf";
    let replacement = items(&[(b"Safari", b"/a")]);

    // SAFETY: null is a documented argument for each of these calls.
    unsafe {
        assert!(!ferrolight_core_replace_items(
            ptr::null_mut(),
            KIND_APP,
            replacement.as_ptr(),
            replacement.len()
        ));
        assert!(ferrolight_core_search(ptr::null(), query.as_ptr(), query.len(), 50).is_null());
        ferrolight_core_free(ptr::null_mut());
    }
}

#[test]
fn null_results_count_as_none() {
    // SAFETY: null is a documented argument for each of these calls.
    unsafe {
        assert_eq!(ferrolight_results_count(ptr::null()), 0);
        ferrolight_results_free(ptr::null_mut());
    }
    assert!(get(ptr::null(), 0).is_none());
}

#[test]
fn a_null_output_place_is_refused() {
    let core = ferrolight_core_new();
    assert!(replace_apps(core, &[(b"Safari", b"/a")]));
    let results = search(core, b"saf");

    // SAFETY: a null output place is a documented argument.
    assert!(!unsafe { ferrolight_results_get(results, 0, ptr::null_mut()) });

    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_results_free(results) };
    free(core);
}

#[test]
fn an_index_past_the_last_result_is_refused() {
    let core = ferrolight_core_new();
    assert!(replace_apps(core, &[(b"Safari", b"/a")]));
    let results = search(core, b"saf");

    assert!(get(results, 0).is_some());
    assert!(get(results, 1).is_none());
    assert!(get(results, usize::MAX).is_none());

    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_results_free(results) };
    free(core);
}

#[test]
fn a_null_pointer_with_zero_length_reads_as_empty_text() {
    let core = ferrolight_core_new();
    let empty_locator = [FerrolightItem {
        name: b"Safari".as_ptr(),
        name_len: 6,
        locator: ptr::null(),
        locator_len: 0,
    }];
    // SAFETY: `empty_locator` outlives the call; its null locator has length zero.
    assert!(unsafe { ferrolight_core_replace_items(core, KIND_APP, empty_locator.as_ptr(), 1) });

    assert_eq!(
        ranked(core, b"safari"),
        [row("Safari", "", KIND_APP, TIER_EXACT_NAME)]
    );
    // SAFETY: a null Query of length zero is a documented argument.
    let results = unsafe { ferrolight_core_search(core, ptr::null(), 0, 50) };
    assert_eq!(rows(results), []);
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_results_free(results) };
    free(core);
}

#[test]
fn a_null_list_of_zero_items_replaces_the_apps_with_none() {
    let core = ferrolight_core_new();
    assert!(replace_apps(core, &[(b"Safari", b"/a")]));

    // SAFETY: a null list of length zero is a documented argument.
    assert!(unsafe { ferrolight_core_replace_items(core, KIND_APP, ptr::null(), 0) });

    assert_eq!(ranked(core, b"safari"), []);
    free(core);
}

#[test]
fn invalid_utf8_in_names_and_queries_is_read_with_replacement_characters() {
    let core = ferrolight_core_new();
    assert!(replace_apps(
        core,
        &[(b"Bad\xFFName", b"/Applications/\xC3.app")]
    ));

    assert_eq!(
        ranked(core, b"bad\xFFname"),
        [row(
            "Bad\u{FFFD}Name",
            "/Applications/\u{FFFD}.app",
            KIND_APP,
            TIER_EXACT_NAME
        )]
    );
    assert_eq!(ranked(core, b"\xFF\xFE").len(), 0);
    free(core);
}

#[test]
fn header_declares_every_exported_function_and_code() {
    let header = include_str!("../include/ferrolight.h");
    for declaration in [
        "uint32_t ferrolight_abi_version(void);",
        "FerrolightCore *ferrolight_core_new(void);",
        "void ferrolight_core_free(FerrolightCore *core);",
        "bool ferrolight_core_replace_items(FerrolightCore *core, uint32_t kind, const FerrolightItem *items, size_t count);",
        "FerrolightResults *ferrolight_core_search(const FerrolightCore *core, const uint8_t *query, size_t query_len, size_t limit);",
        "size_t ferrolight_results_count(const FerrolightResults *results);",
        "bool ferrolight_results_get(const FerrolightResults *results, size_t index, FerrolightResult *out);",
        "void ferrolight_results_free(FerrolightResults *results);",
        "#define FERROLIGHT_KIND_APP 0u",
        "#define FERROLIGHT_KIND_FILE 1u",
        "#define FERROLIGHT_KIND_FOLDER 2u",
        "#define FERROLIGHT_TIER_EXACT_NAME 0u",
        "#define FERROLIGHT_TIER_NAME_PREFIX 1u",
        "#define FERROLIGHT_TIER_WORD_PREFIX 2u",
        "#define FERROLIGHT_TIER_INITIALS 3u",
        "#define FERROLIGHT_TIER_SUBSTRING 4u",
        "#define FERROLIGHT_TIER_LOOSE 5u",
    ] {
        assert!(
            header.contains(declaration),
            "include/ferrolight.h must contain `{declaration}` exactly"
        );
    }
}

#[test]
fn every_exported_function_catches_panics_so_none_crosses_the_boundary() {
    // A panic cannot be provoked through the boundary from outside, so this reads
    // the source: each exported function must run its body inside `guard`.
    let source = include_str!("../src/lib.rs");
    let mut exported = 0;
    for function in source.split("extern \"C\" fn ").skip(1) {
        exported += 1;
        let name = function.split('(').next().unwrap();
        let body = function
            .split_once('{')
            .map(|(_, body)| body.trim_start())
            .unwrap();
        assert!(
            body.starts_with("guard("),
            "{name} must run its body inside guard(...)"
        );
    }
    assert_eq!(exported, 8, "every exported function was checked");
}

#[test]
fn module_map_exposes_the_header() {
    let module_map = include_str!("../include/module.modulemap");
    assert!(module_map.contains("module FerrolightCore"));
    assert!(module_map.contains("header \"ferrolight.h\""));
}
