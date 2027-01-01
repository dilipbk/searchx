//! The boundary as a native interface sees it: the C header and the functions
//! behind it, called with raw pointers and lengths exactly as C would call them.

mod support;

use std::fs;
use std::{ptr, thread};

use ferrolight_ffi::{
    ferrolight_abi_version, ferrolight_core_forget, ferrolight_core_forget_learned,
    ferrolight_core_free, ferrolight_core_index_folder, ferrolight_core_index_status,
    ferrolight_core_new, ferrolight_core_record_pick, ferrolight_core_replace_items,
    ferrolight_core_save_index, ferrolight_core_search, ferrolight_results_count,
    ferrolight_results_free, ferrolight_results_get, FerrolightCore, FerrolightIndexStatus,
    FerrolightItem, FerrolightResult, FerrolightResults,
};

use crate::support::{eventually, TempFolder};

const KIND_APP: u32 = 0;
const KIND_FILE: u32 = 1;
const KIND_FOLDER: u32 = 2;
const KIND_WEB_SEARCH: u32 = 8;
const INDEX_FOLDER_STARTED: u32 = 0;
const INDEX_FOLDER_NOT_A_FOLDER: u32 = 1;
const INDEX_FOLDER_COULD_NOT_START: u32 = 2;
const INDEX_STATE_IDLE: u32 = 0;
const INDEX_STATE_SCANNING: u32 = 1;
const INDEX_STATE_WATCHING: u32 = 2;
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
        kind: u32::MAX,
        tier: u32::MAX,
        may_show_in_field: true,
        ..Default::default()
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

/// The Results found on this device: all but the offer to search the web,
/// which a Query that finds nothing here ends with.
fn found_here(core: *const FerrolightCore, query: &[u8]) -> Vec<Row> {
    ranked(core, query)
        .into_iter()
        .filter(|(_, _, kind, _)| *kind != KIND_WEB_SEARCH)
        .collect()
}

fn free(core: *mut FerrolightCore) {
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_core_free(core) };
}

/// Indexes the folder at `root`, saving in `data_dir` if given, as C would call it.
fn index_folder(core: *mut FerrolightCore, root: &[u8], data_dir: Option<&[u8]>) -> u32 {
    let (data_dir, data_dir_len) =
        data_dir.map_or((ptr::null(), 0), |dir| (dir.as_ptr(), dir.len()));
    // SAFETY: `root` and `data_dir` outlive the call.
    unsafe { ferrolight_core_index_folder(core, root.as_ptr(), root.len(), data_dir, data_dir_len) }
}

/// The index status, read into a place filled with values no status has.
fn status(core: *const FerrolightCore) -> Option<FerrolightIndexStatus> {
    let mut status = FerrolightIndexStatus {
        files: u64::MAX,
        folders: u64::MAX,
        unreadable_folders: u64::MAX,
        non_unicode_names: u64::MAX,
        state: u32::MAX,
        loaded_saved_index: true,
    };
    // SAFETY: `status` is a valid place to write one status.
    unsafe { ferrolight_core_index_status(core, &mut status) }.then_some(status)
}

#[test]
fn reports_the_abi_version() {
    assert_eq!(ferrolight_abi_version(), 30);
}

#[test]
fn a_new_core_finds_nothing() {
    let core = ferrolight_core_new();
    assert!(!core.is_null());

    assert_eq!(found_here(core, b"safari"), []);
    let offered = ranked(core, b"safari");
    assert_eq!(offered.len(), 1);
    assert_eq!(offered[0].2, KIND_WEB_SEARCH);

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
        ranked(core, b"evrthng shwn")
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

    assert_eq!(found_here(core, b"safari"), []);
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
    assert_eq!(found_here(core, b"notes"), []);
    free(core);
}

#[test]
fn files_and_folders_are_not_given_to_the_core_as_items() {
    let core = ferrolight_core_new();
    let replacement = items(&[(b"Notes", b"/b")]);

    for kind in [KIND_FILE, KIND_FOLDER] {
        // SAFETY: `replacement` outlives the call.
        let replaced = unsafe {
            ferrolight_core_replace_items(core, kind, replacement.as_ptr(), replacement.len())
        };
        assert!(!replaced, "Kind code {kind}");
    }
    assert_eq!(found_here(core, b"notes"), []);
    free(core);
}

/// A core shared between threads, as the header allows for every call but freeing.
struct SharedCore(*mut FerrolightCore);

// SAFETY: the boundary lets every call but ferrolight_core_free run on one core
// from any threads at the same time, and the test frees it only after they end.
unsafe impl Sync for SharedCore {}

impl SharedCore {
    fn get(&self) -> *mut FerrolightCore {
        self.0
    }
}

#[test]
fn every_call_but_freeing_may_run_on_one_core_at_the_same_time() {
    let tree = TempFolder::new("together");
    for n in 0..300 {
        tree.file(&format!("part {}/note {n:03}.txt", n % 10));
    }
    let data = TempFolder::new("together-data");
    let core = SharedCore(ferrolight_core_new());

    thread::scope(|threads| {
        threads.spawn(|| {
            assert_eq!(
                index_folder(
                    core.get(),
                    tree.text().as_bytes(),
                    Some(data.text().as_bytes())
                ),
                INDEX_FOLDER_STARTED
            );
        });
        threads.spawn(|| {
            for n in 0..100 {
                let name = format!("Note Taker {n}");
                assert!(replace_apps(core.get(), &[(name.as_bytes(), b"/a")]));
            }
        });
        for _ in 0..4 {
            threads.spawn(|| {
                for _ in 0..100 {
                    assert!(ranked(core.get(), b"note").len() <= 50);
                    assert!(status(core.get()).is_some());
                }
            });
        }
        threads.spawn(|| {
            for _ in 0..10 {
                // Fails until indexing has started; only its safety matters here.
                // SAFETY: the core is alive until every thread has ended.
                let _ = unsafe { ferrolight_core_save_index(core.get()) };
            }
        });
        threads.spawn(|| {
            let (query, locator) = (b"note", b"/a");
            for n in 0..100 {
                // SAFETY: the core is alive until every thread has ended, and
                // the text outlives each call.
                unsafe {
                    assert!(ferrolight_core_record_pick(
                        core.get(),
                        query.as_ptr(),
                        query.len(),
                        KIND_APP,
                        locator.as_ptr(),
                        locator.len()
                    ));
                    if n % 10 == 0 {
                        let _ = ferrolight_core_forget(
                            core.get(),
                            query.as_ptr(),
                            query.len(),
                            KIND_APP,
                            locator.as_ptr(),
                            locator.len(),
                        );
                    }
                    if n % 25 == 0 {
                        assert!(ferrolight_core_forget_learned(core.get()));
                    }
                }
            }
        });
    });

    eventually("the last note is found", || {
        ranked(core.get(), b"note 299")
            == [row(
                "note 299.txt",
                &tree.at("part 9/note 299.txt"),
                KIND_FILE,
                TIER_NAME_PREFIX,
            )]
    });
    assert_eq!(
        ranked(core.get(), b"note taker"),
        [row("Note Taker 99", "/a", KIND_APP, TIER_NAME_PREFIX)]
    );
    free(core.get());
}

#[test]
fn a_core_that_indexes_no_folder_reports_an_idle_empty_index() {
    let core = ferrolight_core_new();

    assert_eq!(
        status(core),
        Some(FerrolightIndexStatus {
            files: 0,
            folders: 0,
            unreadable_folders: 0,
            non_unicode_names: 0,
            state: INDEX_STATE_IDLE,
            loaded_saved_index: false,
        })
    );
    free(core);
}

#[test]
fn files_and_folders_of_an_indexed_folder_come_back_with_their_kind_codes_and_full_paths() {
    let tree = TempFolder::new("found");
    let receipt = tree.file("Documents/Taxes/receipt 2024.pdf");
    let core = ferrolight_core_new();

    assert_eq!(
        index_folder(core, tree.text().as_bytes(), None),
        INDEX_FOLDER_STARTED
    );

    eventually("the receipt is found", || {
        ranked(core, b"receipt")
            == [row(
                "receipt 2024.pdf",
                &receipt,
                KIND_FILE,
                TIER_NAME_PREFIX,
            )]
    });
    assert_eq!(
        ranked(core, b"taxes"),
        [row(
            "Taxes",
            &tree.at("Documents/Taxes"),
            KIND_FOLDER,
            TIER_EXACT_NAME
        )]
    );
    free(core);
}

#[test]
fn indexing_a_path_that_is_not_a_folder_is_refused_with_its_code() {
    let tree = TempFolder::new("notafolder");
    let plain = tree.file("plain.txt");
    let mut not_utf8 = tree.text().as_bytes().to_vec();
    not_utf8.extend_from_slice(b"/\xFF");
    let core = ferrolight_core_new();

    for root in [
        tree.at("missing").as_bytes(),
        plain.as_bytes(),
        b"",
        &not_utf8,
    ] {
        assert_eq!(
            index_folder(core, root, None),
            INDEX_FOLDER_NOT_A_FOLDER,
            "{}",
            String::from_utf8_lossy(root)
        );
    }
    // SAFETY: a null root of length zero is a documented argument.
    let null_root = unsafe { ferrolight_core_index_folder(core, ptr::null(), 0, ptr::null(), 0) };
    assert_eq!(null_root, INDEX_FOLDER_NOT_A_FOLDER);
    free(core);
}

#[test]
fn the_status_counts_the_indexed_files_and_folders_and_says_when_the_index_is_watching() {
    let tree = TempFolder::new("status");
    tree.file("a/one.txt");
    tree.file("a/b/two.txt");
    tree.file("three.txt");
    let core = ferrolight_core_new();

    assert_eq!(
        index_folder(core, tree.text().as_bytes(), None),
        INDEX_FOLDER_STARTED
    );
    let state = status(core).unwrap().state;
    assert!(
        state == INDEX_STATE_SCANNING || state == INDEX_STATE_WATCHING,
        "a folder being indexed is scanned, then watched: {state}"
    );

    eventually("the index is watching", || {
        status(core).unwrap().state == INDEX_STATE_WATCHING
    });
    assert_eq!(
        status(core),
        Some(FerrolightIndexStatus {
            files: 3,
            folders: 2,
            unreadable_folders: 0,
            non_unicode_names: 0,
            state: INDEX_STATE_WATCHING,
            loaded_saved_index: false,
        })
    );
    free(core);
}

#[test]
fn a_saved_index_is_written_to_the_data_directory_and_searched_at_once_by_the_next_core() {
    let tree = TempFolder::new("saved");
    let receipt = tree.file("receipt.pdf");
    let data = TempFolder::new("saved-data");
    let core = ferrolight_core_new();
    assert_eq!(
        index_folder(core, tree.text().as_bytes(), Some(data.text().as_bytes())),
        INDEX_FOLDER_STARTED
    );
    eventually("the index is watching", || {
        status(core).unwrap().state == INDEX_STATE_WATCHING
    });

    // SAFETY: `core` is alive.
    assert!(unsafe { ferrolight_core_save_index(core) });

    assert!(
        fs::read_dir(&data.path).unwrap().next().is_some(),
        "the data directory holds the saved index"
    );
    free(core);
    let core = ferrolight_core_new();
    assert_eq!(
        index_folder(core, tree.text().as_bytes(), Some(data.text().as_bytes())),
        INDEX_FOLDER_STARTED
    );
    assert!(status(core).unwrap().loaded_saved_index);
    assert_eq!(
        ranked(core, b"receipt"),
        [row("receipt.pdf", &receipt, KIND_FILE, TIER_NAME_PREFIX)]
    );
    free(core);
}

#[test]
fn saving_fails_when_no_folder_is_indexed_or_it_has_no_data_directory() {
    let tree = TempFolder::new("nosave");
    let core = ferrolight_core_new();

    // SAFETY: `core` is alive.
    assert!(!unsafe { ferrolight_core_save_index(core) });
    assert_eq!(
        index_folder(core, tree.text().as_bytes(), None),
        INDEX_FOLDER_STARTED
    );
    // SAFETY: `core` is alive.
    assert!(!unsafe { ferrolight_core_save_index(core) });

    free(core);
}

#[test]
fn a_data_directory_that_is_not_utf8_is_refused() {
    let tree = TempFolder::new("baddata");
    let mut data = tree.text().as_bytes().to_vec();
    data.extend_from_slice(b"/data\xFF");
    let core = ferrolight_core_new();

    assert_eq!(
        index_folder(core, tree.text().as_bytes(), Some(&data)),
        INDEX_FOLDER_COULD_NOT_START
    );
    assert_eq!(status(core).unwrap().state, INDEX_STATE_IDLE);

    free(core);
}

#[test]
fn reading_the_status_into_a_null_place_is_refused() {
    let core = ferrolight_core_new();

    // SAFETY: a null output place is a documented argument.
    assert!(!unsafe { ferrolight_core_index_status(core, ptr::null_mut()) });

    free(core);
}

#[test]
fn a_null_core_is_handled_by_every_call() {
    let query = b"saf";
    let replacement = items(&[(b"Safari", b"/a")]);
    let tree = TempFolder::new("nullcore");

    assert_eq!(
        index_folder(ptr::null_mut(), tree.text().as_bytes(), None),
        INDEX_FOLDER_COULD_NOT_START
    );
    assert_eq!(status(ptr::null()), None);

    // SAFETY: null is a documented argument for each of these calls.
    unsafe {
        assert!(!ferrolight_core_save_index(ptr::null_mut()));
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

    assert_eq!(found_here(core, b"safari"), []);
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
    assert_eq!(found_here(core, b"\xFF\xFE"), []);
    free(core);
}

#[test]
fn header_declares_every_exported_function_and_code() {
    // A checkout on Windows may end its lines with CR LF.
    let header = include_str!("../include/ferrolight.h").replace("\r\n", "\n");
    for declaration in [
        "uint32_t ferrolight_abi_version(void);",
        "FerrolightCore *ferrolight_core_new(void);",
        "void ferrolight_core_free(FerrolightCore *core);",
        "bool ferrolight_core_replace_items(FerrolightCore *core, uint32_t kind, const FerrolightItem *items, size_t count);",
        "FerrolightResults *ferrolight_core_search(const FerrolightCore *core, const uint8_t *query, size_t query_len, size_t limit);",
        "size_t ferrolight_results_count(const FerrolightResults *results);",
        "bool ferrolight_results_get(const FerrolightResults *results, size_t index, FerrolightResult *out);",
        "void ferrolight_results_free(FerrolightResults *results);",
        "uint32_t ferrolight_core_index_folder(FerrolightCore *core, const uint8_t *root, size_t root_len, const uint8_t *data_dir, size_t data_dir_len);",
        "uint32_t ferrolight_core_index_folders(FerrolightCore *core, const uint8_t *home, size_t home_len, const uint8_t *data_dir, size_t data_dir_len);",
        "bool ferrolight_core_set_own_folders(FerrolightCore *core, const FerrolightText *items, size_t count);",
        "bool ferrolight_core_set_drives(FerrolightCore *core, const FerrolightText *items, size_t count);",
        "bool ferrolight_core_index_status(const FerrolightCore *core, FerrolightIndexStatus *out);",
        "bool ferrolight_core_save_index(FerrolightCore *core);",
        "bool ferrolight_core_set_data_directory(FerrolightCore *core, const uint8_t *data_dir, size_t data_dir_len);",
        "bool ferrolight_core_set_region(FerrolightCore *core, const uint8_t *region, size_t region_len);",
        "const uint8_t *ferrolight_exchange_rates_url(size_t *len);",
        "bool ferrolight_core_exchange_rates_due(const FerrolightCore *core);",
        "bool ferrolight_core_accept_exchange_rates(FerrolightCore *core, const uint8_t *response, size_t response_len);",
        "bool ferrolight_core_record_calculation(FerrolightCore *core, const uint8_t *query, size_t query_len, const uint8_t *answer, size_t answer_len);",
        "bool ferrolight_core_clear_calculations(FerrolightCore *core);",
        "bool ferrolight_core_record_pick(FerrolightCore *core, const uint8_t *query, size_t query_len, uint32_t kind, const uint8_t *locator, size_t locator_len);",
        "bool ferrolight_core_forget(FerrolightCore *core, const uint8_t *query, size_t query_len, uint32_t kind, const uint8_t *locator, size_t locator_len);",
        "bool ferrolight_core_forget_learned(FerrolightCore *core);",
        "const uint8_t *ferrolight_results_completion(const FerrolightResults *results, size_t *len);",
        "const uint8_t *ferrolight_results_correction(const FerrolightResults *results, size_t *len);",
        "const uint8_t *ferrolight_results_scope(const FerrolightResults *results, size_t *len, size_t *words_start);",
        "size_t ferrolight_results_selected(const FerrolightResults *results);",
        "bool ferrolight_core_clear_query_history(FerrolightCore *core);",
        "bool ferrolight_core_set_query_history_paused(FerrolightCore *core, bool paused);",
        "bool ferrolight_core_query_history_paused(const FerrolightCore *core);",
        "#define FERROLIGHT_KIND_SETTINGS 5u",
        "#define FERROLIGHT_KIND_SUGGESTION 6u",
        "#define FERROLIGHT_KIND_COMMAND 7u",
        "#define FERROLIGHT_KIND_WEB_SEARCH 8u",
        "#define FERROLIGHT_KIND_QUICKLINK 10u",
        "size_t ferrolight_settings_quicklink_count(const FerrolightSettings *settings);",
        "bool ferrolight_settings_quicklink(const FerrolightSettings *settings, size_t index, FerrolightQuicklink *out);",
        "uint32_t ferrolight_core_change_quicklink(FerrolightCore *core, const uint8_t *address, size_t address_len, const FerrolightQuicklink *link);",
        "#define FERROLIGHT_KIND_SNIPPET 11u",
        "#define FERROLIGHT_KIND_WINDOW 12u",
        "#define FERROLIGHT_WINDOW_HERE 0u",
        "#define FERROLIGHT_WINDOW_MINIMIZED 1u",
        "#define FERROLIGHT_WINDOW_ON_ANOTHER_DESKTOP 2u",
        "bool ferrolight_core_set_windows(FerrolightCore *core, const FerrolightWindow *windows, size_t count, uint64_t current, bool across_desktops);",
        "void ferrolight_core_hide_windows(FerrolightCore *core);",
        "size_t ferrolight_settings_snippet_count(const FerrolightSettings *settings);",
        "bool ferrolight_settings_snippet(const FerrolightSettings *settings, size_t index, FerrolightSnippet *out);",
        "uint32_t ferrolight_core_change_snippet(FerrolightCore *core, const uint8_t *name, size_t name_len, const FerrolightSnippet *snippet);",
        "FerrolightSnippetText *ferrolight_core_fill_snippet(const FerrolightCore *core, const uint8_t *name, size_t name_len, const FerrolightFilling *filling);",
        "const uint8_t *ferrolight_snippet_text(const FerrolightSnippetText *filled, size_t *len);",
        "bool ferrolight_snippet_text_asks_for_clipboard(const FerrolightSnippetText *filled);",
        "void ferrolight_snippet_text_free(FerrolightSnippetText *filled);",
        "size_t ferrolight_settings_item_count(const FerrolightSettings *settings);",
        "bool ferrolight_settings_item(const FerrolightSettings *settings, size_t index, FerrolightItemKeys *out);",
        "uint32_t ferrolight_core_change_item(FerrolightCore *core, const FerrolightItemKeys *item);",
        "FerrolightResults *ferrolight_core_hotkey(const FerrolightCore *core, const uint8_t *hotkey, size_t hotkey_len);",
        "uint32_t ferrolight_core_open_clipboard(FerrolightCore *core, const uint8_t *data_dir, size_t data_dir_len, const uint8_t *key, size_t key_len);",
        "uint32_t ferrolight_core_record_clipboard(FerrolightCore *core, const FerrolightCopied *copied, int64_t *id);",
        "bool ferrolight_core_close_clipboard(FerrolightCore *core);",
        "FerrolightClipboardEntry *ferrolight_core_clipboard_entry(const FerrolightCore *core, int64_t id);",
        "bool ferrolight_clipboard_entry_read(const FerrolightClipboardEntry *entry, FerrolightCopied *out);",
        "void ferrolight_clipboard_entry_free(FerrolightClipboardEntry *entry);",
        "bool ferrolight_core_pin_clipboard_entry(FerrolightCore *core, int64_t id, bool pinned);",
        "bool ferrolight_core_delete_clipboard_entry(FerrolightCore *core, int64_t id);",
        "int64_t ferrolight_core_undo_delete_clipboard_entry(FerrolightCore *core);",
        "bool ferrolight_core_forget_deleted_clipboard_entries(FerrolightCore *core);",
        "bool ferrolight_core_clear_clipboard(FerrolightCore *core);",
        "bool ferrolight_core_clear_clipboard_everything(FerrolightCore *core);",
        "bool ferrolight_core_set_clipboard_paused(FerrolightCore *core, bool paused);",
        "bool ferrolight_core_clipboard_paused(const FerrolightCore *core);",
        "bool ferrolight_core_set_clipboard_retention(FerrolightCore *core, uint32_t days);",
        "bool ferrolight_core_erase_clipboard(FerrolightCore *core, const uint8_t *data_dir, size_t data_dir_len);",
        "#define FERROLIGHT_KIND_CLIPBOARD 4u",
        "const uint8_t *ferrolight_latest_release_url(size_t *len);",
        "const uint8_t *ferrolight_version(size_t *len);",
        "FerrolightReleaseCheck *ferrolight_read_latest_release(uint32_t status, const uint8_t *response, size_t response_len, const uint8_t *current, size_t current_len);",
        "bool ferrolight_release_check_outcome(const FerrolightReleaseCheck *check, FerrolightReleaseOutcome *out);",
        "void ferrolight_release_check_free(FerrolightReleaseCheck *check);",
        "FerrolightPreview *ferrolight_read_preview(const uint8_t *path, size_t path_len);",
        "bool ferrolight_preview_contents(const FerrolightPreview *preview, FerrolightPreviewContents *out);",
        "size_t ferrolight_write_colour(uint32_t colour, uint32_t notation, uint8_t *out, size_t capacity);",
        "void ferrolight_preview_free(FerrolightPreview *preview);",
        "bool ferrolight_core_show_preview(const FerrolightCore *core);",
        "bool ferrolight_core_set_show_preview(FerrolightCore *core, bool on);",
        "bool ferrolight_core_next_tip(FerrolightCore *core, FerrolightTip *out);",
        "#define FERROLIGHT_TIP_SIGN_NONE 0u",
        "#define FERROLIGHT_TIP_SIGN_SLASH 1u",
        "#define FERROLIGHT_TIP_SIGN_EQUALS 2u",
        "#define FERROLIGHT_TIP_SIGN_PERCENT 3u",
        "#define FERROLIGHT_TIP_SIGN_COIN 4u",
        "#define FERROLIGHT_TIP_SIGN_CLOCK 5u",
        "#define FERROLIGHT_TIP_SIGN_INITIALS 6u",
        "#define FERROLIGHT_TIP_SIGN_MENU 7u",
        "#define FERROLIGHT_TIP_SIGN_NUMBER 8u",
        "#define FERROLIGHT_TIP_SIGN_CLIPBOARD 9u",
        "#define FERROLIGHT_TIP_SIGN_STAR 10u",
        "#define FERROLIGHT_TIP_SIGN_TAB 11u",
        "#define FERROLIGHT_TIP_SIGN_EYE 12u",
        "#define FERROLIGHT_TIP_SIGN_KEYWORD 13u",
        "#define FERROLIGHT_TIP_SIGN_HOTKEY 14u",
        "#define FERROLIGHT_TIP_SIGN_SNIPPET 15u",
        "#define FERROLIGHT_TIP_SIGN_WINDOW 16u",
        "#define FERROLIGHT_PREVIEW_ICON 0u",
        "#define FERROLIGHT_PREVIEW_TEXT 1u",
        "#define FERROLIGHT_PREVIEW_PICTURE 2u",
        "#define FERROLIGHT_RELEASE_UP_TO_DATE 0u",
        "#define FERROLIGHT_RELEASE_NEWER 1u",
        "#define FERROLIGHT_RELEASE_NO_RELEASE_YET 2u",
        "#define FERROLIGHT_RELEASE_UNREACHABLE 3u",
        "#define FERROLIGHT_RELEASE_RATE_LIMITED 4u",
        "#define FERROLIGHT_RELEASE_REFUSED 5u",
        "#define FERROLIGHT_RELEASE_UNREADABLE 6u",
        "#define FERROLIGHT_OPEN_CLIPBOARD_OPENED 0u",
        "#define FERROLIGHT_OPEN_CLIPBOARD_WRONG_KEY 1u",
        "#define FERROLIGHT_OPEN_CLIPBOARD_DAMAGED 2u",
        "#define FERROLIGHT_OPEN_CLIPBOARD_FAILED 3u",
        "#define FERROLIGHT_RECORD_CLIPBOARD_ADDED 0u",
        "#define FERROLIGHT_RECORD_CLIPBOARD_MOVED_TO_TOP 1u",
        "#define FERROLIGHT_RECORD_CLIPBOARD_CONCEALED 2u",
        "#define FERROLIGHT_RECORD_CLIPBOARD_TRANSIENT 3u",
        "#define FERROLIGHT_RECORD_CLIPBOARD_PAUSED 4u",
        "#define FERROLIGHT_RECORD_CLIPBOARD_EMPTY 5u",
        "#define FERROLIGHT_RECORD_CLIPBOARD_TOO_LARGE 6u",
        "#define FERROLIGHT_RECORD_CLIPBOARD_FULL 7u",
        "#define FERROLIGHT_RECORD_CLIPBOARD_OFF 8u",
        "#define FERROLIGHT_RECORD_CLIPBOARD_FAILED 9u",
        "#define FERROLIGHT_CONTENT_NONE 0u",
        "#define FERROLIGHT_CONTENT_TEXT 1u",
        "#define FERROLIGHT_CONTENT_RICH_TEXT 2u",
        "#define FERROLIGHT_CONTENT_IMAGE 3u",
        "#define FERROLIGHT_CONTENT_FILES 4u",
        "#define FERROLIGHT_ENTRY_NONE 0u",
        "#define FERROLIGHT_ENTRY_TEXT 1u",
        "#define FERROLIGHT_ENTRY_LINK 2u",
        "#define FERROLIGHT_ENTRY_EMAIL 3u",
        "#define FERROLIGHT_ENTRY_COLOUR 4u",
        "#define FERROLIGHT_ENTRY_CODE 5u",
        "#define FERROLIGHT_ENTRY_IMAGE 6u",
        "#define FERROLIGHT_ENTRY_VIDEO 7u",
        "#define FERROLIGHT_ENTRY_AUDIO 8u",
        "#define FERROLIGHT_ENTRY_DOCUMENT 9u",
        "#define FERROLIGHT_ENTRY_FOLDER 10u",
        "#define FERROLIGHT_ENTRY_ARCHIVE 11u",
        "#define FERROLIGHT_ENTRY_APP 12u",
        "#define FERROLIGHT_ENTRY_FILE 13u",
        "#define FERROLIGHT_NOTATION_HEX 1u",
        "#define FERROLIGHT_NOTATION_RGB 2u",
        "#define FERROLIGHT_NOTATION_HSL 3u",
        "#define FERROLIGHT_NOTATION_OKLCH 4u",
        "#define FERROLIGHT_IMAGE_PNG 1u",
        "#define FERROLIGHT_IMAGE_TIFF 2u",
        "#define FERROLIGHT_IMAGE_JPEG 3u",
        "#define FERROLIGHT_IMAGE_GIF 4u",
        "#define FERROLIGHT_IMAGE_HEIC 5u",
        "#define FERROLIGHT_IMAGE_BMP 6u",
        // The fields in the order and of the sizes Rust lays them out in.
        "    uint64_t files;\n    uint64_t folders;\n    uint64_t unreadable_folders;\n    uint64_t non_unicode_names;\n    uint32_t state;\n    bool loaded_saved_index;\n} FerrolightIndexStatus;",
        "#define FERROLIGHT_INDEX_STATE_IDLE 0u",
        "#define FERROLIGHT_INDEX_STATE_SCANNING 1u",
        "#define FERROLIGHT_INDEX_STATE_WATCHING 2u",
        "#define FERROLIGHT_INDEX_STATE_NOT_WATCHING 3u",
        "#define FERROLIGHT_INDEX_FOLDER_STARTED 0u",
        "#define FERROLIGHT_INDEX_FOLDER_NOT_A_FOLDER 1u",
        "#define FERROLIGHT_INDEX_FOLDER_COULD_NOT_START 2u",
        "FerrolightSettings *ferrolight_core_settings(const FerrolightCore *core);",
        "void ferrolight_settings_free(FerrolightSettings *settings);",
        "bool ferrolight_settings_bool(const FerrolightSettings *settings, const uint8_t *key, size_t key_len, bool *out);",
        "bool ferrolight_settings_number(const FerrolightSettings *settings, const uint8_t *key, size_t key_len, uint32_t *out);",
        "const uint8_t *ferrolight_settings_text(const FerrolightSettings *settings, const uint8_t *key, size_t key_len, size_t *len);",
        "size_t ferrolight_settings_list_count(const FerrolightSettings *settings, const uint8_t *key, size_t key_len);",
        "const uint8_t *ferrolight_settings_list_item(const FerrolightSettings *settings, const uint8_t *key, size_t key_len, size_t index, size_t *len);",
        "size_t ferrolight_settings_problem_count(const FerrolightSettings *settings);",
        "bool ferrolight_settings_problem(const FerrolightSettings *settings, size_t index, FerrolightSettingsProblem *out);",
        "bool ferrolight_settings_damaged(const FerrolightSettings *settings);",
        "const uint8_t *ferrolight_settings_path(const FerrolightSettings *settings, size_t *len);",
        "const uint8_t *ferrolight_settings_refusal(const FerrolightSettings *settings, size_t *len);",
        "uint32_t ferrolight_core_set_setting_bool(FerrolightCore *core, const uint8_t *key, size_t key_len, bool value);",
        "uint32_t ferrolight_core_set_setting_number(FerrolightCore *core, const uint8_t *key, size_t key_len, uint32_t value);",
        "uint32_t ferrolight_core_set_setting_text(FerrolightCore *core, const uint8_t *key, size_t key_len, const uint8_t *value, size_t value_len);",
        "uint32_t ferrolight_core_set_setting_list(FerrolightCore *core, const uint8_t *key, size_t key_len, const FerrolightText *items, size_t count);",
        "bool ferrolight_core_reload_settings(FerrolightCore *core);",
        "bool ferrolight_core_reset_settings(FerrolightCore *core);",
        "bool ferrolight_core_setup_due(const FerrolightCore *core);",
        "bool ferrolight_core_finish_setup(FerrolightCore *core);",
        "bool ferrolight_core_move_offer_due(const FerrolightCore *core, const uint8_t *version, size_t version_len);",
        "bool ferrolight_core_decline_move_offer(FerrolightCore *core, const uint8_t *version, size_t version_len);",
        "#define FERROLIGHT_SET_SETTING_SAVED 0u",
        "#define FERROLIGHT_SET_SETTING_UNKNOWN_KEY 1u",
        "#define FERROLIGHT_SET_SETTING_WRONG_TYPE 2u",
        "#define FERROLIGHT_SET_SETTING_INVALID 3u",
        "#define FERROLIGHT_SET_SETTING_DAMAGED 4u",
        "#define FERROLIGHT_SET_SETTING_FAILED 5u",
        "#define FERROLIGHT_KIND_APP 0u",
        "#define FERROLIGHT_KIND_FILE 1u",
        "#define FERROLIGHT_KIND_FOLDER 2u",
        "#define FERROLIGHT_KIND_ANSWER 3u",
        "#define FERROLIGHT_KIND_SCOPE 9u",
        "#define FERROLIGHT_TIER_NONE 0xFFFFFFFFu",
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
    assert_eq!(exported, 100, "every exported function was checked");
}

/// The fields of a struct the header declares, in order, without its comments.
fn header_fields(header: &str, name: &str) -> Vec<String> {
    let start = header
        .find(&format!("typedef struct {name} {{"))
        .unwrap_or_else(|| panic!("the header declares {name}"));
    let end = start + header[start..].find(&format!("}} {name};")).unwrap();
    header[start..end]
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("/*") && !line.starts_with('*'))
        .map(str::to_string)
        .collect()
}

#[test]
fn header_declares_the_settings_problem_fields_in_the_order_and_sizes_rust_lays_them_out() {
    let header = include_str!("../include/ferrolight.h").replace("\r\n", "\n");

    assert_eq!(
        header_fields(&header, "FerrolightSettingsProblem"),
        [
            "const uint8_t *key;",
            "size_t key_len;",
            "const uint8_t *message;",
            "size_t message_len;",
            "uint32_t line;",
        ]
    );
}

#[test]
fn header_declares_the_quicklink_fields_in_the_order_and_sizes_rust_lays_them_out() {
    let header = include_str!("../include/ferrolight.h").replace("\r\n", "\n");

    assert_eq!(
        header_fields(&header, "FerrolightQuicklink"),
        [
            "const uint8_t *name;",
            "size_t name_len;",
            "const uint8_t *keyword;",
            "size_t keyword_len;",
            "const uint8_t *address;",
            "size_t address_len;",
            "const uint8_t *hotkey;",
            "size_t hotkey_len;",
        ]
    );
}

#[test]
fn header_declares_the_snippet_fields_in_the_order_and_sizes_rust_lays_them_out() {
    let header = include_str!("../include/ferrolight.h").replace("\r\n", "\n");

    assert_eq!(
        header_fields(&header, "FerrolightSnippet"),
        [
            "const uint8_t *name;",
            "size_t name_len;",
            "const uint8_t *text;",
            "size_t text_len;",
            "const uint8_t *keyword;",
            "size_t keyword_len;",
            "const uint8_t *hotkey;",
            "size_t hotkey_len;",
        ]
    );
    assert_eq!(
        header_fields(&header, "FerrolightFilling"),
        [
            "const uint8_t *date;",
            "size_t date_len;",
            "const uint8_t *time;",
            "size_t time_len;",
            "const uint8_t *iso_date;",
            "size_t iso_date_len;",
            "const uint8_t *clipboard;",
            "size_t clipboard_len;",
        ]
    );
}

#[test]
fn header_declares_the_item_keys_fields_in_the_order_and_sizes_rust_lays_them_out() {
    let header = include_str!("../include/ferrolight.h").replace("\r\n", "\n");

    assert_eq!(
        header_fields(&header, "FerrolightItemKeys"),
        [
            "const uint8_t *name;",
            "size_t name_len;",
            "const uint8_t *locator;",
            "size_t locator_len;",
            "const uint8_t *keyword;",
            "size_t keyword_len;",
            "const uint8_t *hotkey;",
            "size_t hotkey_len;",
            "uint32_t kind;",
            "bool gone;",
        ]
    );
}

#[test]
fn header_declares_the_release_outcome_fields_in_the_order_and_sizes_rust_lays_them_out() {
    let header = include_str!("../include/ferrolight.h").replace("\r\n", "\n");

    assert_eq!(
        header_fields(&header, "FerrolightReleaseOutcome"),
        [
            "const uint8_t *version;",
            "size_t version_len;",
            "const uint8_t *page;",
            "size_t page_len;",
            "const uint8_t *reason;",
            "size_t reason_len;",
            "uint32_t outcome;",
        ]
    );
}

#[test]
fn header_declares_the_tip_fields_in_the_order_and_sizes_rust_lays_them_out() {
    let header = include_str!("../include/ferrolight.h").replace("\r\n", "\n");

    assert_eq!(
        header_fields(&header, "FerrolightTip"),
        [
            "const uint8_t *title;",
            "size_t title_len;",
            "const uint8_t *text;",
            "size_t text_len;",
            "uint32_t sign;",
        ]
    );
}

#[test]
fn header_declares_the_result_fields_in_the_order_and_sizes_rust_lays_them_out() {
    let header = include_str!("../include/ferrolight.h").replace("\r\n", "\n");

    assert_eq!(
        header_fields(&header, "FerrolightResult"),
        [
            "const uint8_t *name;",
            "size_t name_len;",
            "const uint8_t *locator;",
            "size_t locator_len;",
            "uint32_t kind;",
            "uint32_t tier;",
            "const uint8_t *copied;",
            "size_t copied_len;",
            "const uint8_t *note;",
            "size_t note_len;",
            "const uint8_t *keyword;",
            "size_t keyword_len;",
            "const uint8_t *lead;",
            "size_t lead_len;",
            "const uint8_t *words;",
            "size_t words_len;",
            "const uint8_t *fill;",
            "size_t fill_len;",
            "const uint8_t *saved_address;",
            "size_t saved_address_len;",
            "int64_t entry_id;",
            "int64_t copied_at_ms;",
            "const uint8_t *source_app;",
            "size_t source_app_len;",
            "uint32_t content_kind;",
            "uint32_t entry_type;",
            "uint32_t colour;",
            "bool has_picture;",
            "bool pinned;",
            "bool forgettable;",
            "bool choosable;",
            "bool may_show_in_field;",
            "uint64_t window_id;",
        ]
    );
}

#[test]
fn header_declares_the_copied_fields_in_the_order_and_sizes_rust_lays_them_out() {
    let header = include_str!("../include/ferrolight.h").replace("\r\n", "\n");

    assert_eq!(
        header_fields(&header, "FerrolightText"),
        ["const uint8_t *text;", "size_t len;"]
    );
    assert_eq!(
        header_fields(&header, "FerrolightCopied"),
        [
            "uint32_t content_kind;",
            "const uint8_t *text;",
            "size_t text_len;",
            "const uint8_t *html;",
            "size_t html_len;",
            "const uint8_t *rtf;",
            "size_t rtf_len;",
            "const uint8_t *image;",
            "size_t image_len;",
            "uint32_t image_format;",
            "uint32_t image_width;",
            "uint32_t image_height;",
            "const FerrolightText *paths;",
            "size_t path_count;",
            "const uint8_t *source_app_id;",
            "size_t source_app_id_len;",
            "const uint8_t *source_app_name;",
            "size_t source_app_name_len;",
            "int64_t copied_at_ms;",
            "bool concealed;",
            "bool transient;",
        ]
    );
}

#[test]
fn module_map_exposes_the_header() {
    let module_map = include_str!("../include/module.modulemap");
    assert!(module_map.contains("module FerrolightCore"));
    assert!(module_map.contains("header \"ferrolight.h\""));
}
