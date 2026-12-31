//! Scopes, settings pages, Commands, Suggestions and Completion through the
//! boundary: a Query narrowed to a Scope, Scopes offered when several fit, past
//! Queries offered after the first Result, the Completion of a Query, and the
//! Query History calls.

mod support;

use std::ptr;

use ferrolight_ffi::{
    ferrolight_core_clear_query_history, ferrolight_core_forget, ferrolight_core_free,
    ferrolight_core_index_folder, ferrolight_core_new, ferrolight_core_query_history_paused,
    ferrolight_core_record_calculation, ferrolight_core_record_pick, ferrolight_core_replace_items,
    ferrolight_core_search, ferrolight_core_set_data_directory,
    ferrolight_core_set_query_history_paused, ferrolight_results_completion,
    ferrolight_results_correction, ferrolight_results_count, ferrolight_results_free,
    ferrolight_results_get, ferrolight_results_scope, ferrolight_results_selected, FerrolightCore,
    FerrolightItem, FerrolightResult,
};

use crate::support::{eventually, TempFolder};

const KIND_APP: u32 = 0;
const KIND_FILE: u32 = 1;
const KIND_FOLDER: u32 = 2;
const KIND_ANSWER: u32 = 3;
const KIND_SETTINGS: u32 = 5;
const KIND_SUGGESTION: u32 = 6;
const KIND_COMMAND: u32 = 7;
const KIND_WEB_SEARCH: u32 = 8;
const KIND_SCOPE: u32 = 9;
const TIER_NONE: u32 = u32::MAX;
const INDEX_FOLDER_STARTED: u32 = 0;

/// A Result read back: Kind code, name, locator, note, Tier code, forgettable.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shown {
    kind: u32,
    name: String,
    locator: String,
    note: String,
    tier: u32,
    forgettable: bool,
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

/// Searches with `limit`, reading every Result and the Completion.
fn search_limited(core: *const FerrolightCore, query: &str, limit: usize) -> (Vec<Shown>, String) {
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
                tier: result.tier,
                forgettable: result.forgettable,
            }
        })
        .collect();
    let mut len = usize::MAX;
    // SAFETY: `results` is alive and `len` is a valid place to write.
    let completion = unsafe { ferrolight_results_completion(results, &mut len) };
    let completion = text(completion, len);
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_results_free(results) };
    (shown, completion)
}

fn search(core: *const FerrolightCore, query: &str) -> Vec<Shown> {
    search_limited(core, query, 50).0
}

fn names(core: *const FerrolightCore, query: &str) -> Vec<String> {
    search(core, query)
        .into_iter()
        .map(|shown| shown.name)
        .collect()
}

fn completion(core: *const FerrolightCore, query: &str) -> String {
    search_limited(core, query, 50).1
}

fn replace(core: *mut FerrolightCore, kind: u32, names: &[&str]) -> bool {
    let locators: Vec<String> = names.iter().map(|name| locator(kind, name)).collect();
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
    unsafe { ferrolight_core_replace_items(core, kind, items.as_ptr(), items.len()) }
}

fn locator(kind: u32, name: &str) -> String {
    match kind {
        KIND_SETTINGS => format!("x-apple.systempreferences:{name}"),
        KIND_COMMAND => name.to_lowercase().replace(' ', "-"),
        _ => format!("/Applications/{name}.app"),
    }
}

/// A core with a few apps and settings pages.
fn sample_core() -> *mut FerrolightCore {
    let core = ferrolight_core_new();
    assert!(replace(
        core,
        KIND_APP,
        &[
            "Safari",
            "Safari Technology Preview",
            "Notes",
            "Sound Studio"
        ]
    ));
    assert!(replace(
        core,
        KIND_SETTINGS,
        &["Displays", "Sound", "Wi-Fi"]
    ));
    core
}

fn record(core: *mut FerrolightCore, query: &str, kind: u32, locator: &str) {
    // SAFETY: `query` and `locator` outlive the call.
    assert!(unsafe {
        ferrolight_core_record_pick(
            core,
            query.as_ptr(),
            query.len(),
            kind,
            locator.as_ptr(),
            locator.len(),
        )
    });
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

fn free(core: *mut FerrolightCore) {
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_core_free(core) };
}

// Settings pages.

#[test]
fn settings_pages_are_given_to_the_core_and_come_back_with_their_own_kind() {
    let core = sample_core();

    let shown = search(core, "wi");

    assert_eq!(shown[0].kind, KIND_SETTINGS);
    assert_eq!(shown[0].name, "Wi-Fi");
    assert_eq!(shown[0].locator, "x-apple.systempreferences:Wi-Fi");
    free(core);
}

#[test]
fn replacing_the_settings_pages_keeps_the_apps() {
    let core = sample_core();

    assert!(replace(core, KIND_SETTINGS, &["Battery"]));

    assert_eq!(names(core, "/settings "), ["Battery"]);
    assert_eq!(names(core, "saf"), ["Safari", "Safari Technology Preview"]);
    free(core);
}

// Commands.

#[test]
fn commands_are_given_to_the_core_and_come_back_with_their_own_kind() {
    let core = sample_core();
    assert!(replace(core, KIND_COMMAND, &["Lock Screen", "Empty Trash"]));

    let shown = search(core, "empty");

    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].kind, KIND_COMMAND);
    assert_eq!(shown[0].name, "Empty Trash");
    assert_eq!(shown[0].locator, "empty-trash");
    free(core);
}

#[test]
fn replacing_the_commands_keeps_the_apps_and_settings_pages() {
    let core = sample_core();
    assert!(replace(core, KIND_COMMAND, &["Lock Screen", "Sleep"]));

    assert!(replace(core, KIND_COMMAND, &["Restart"]));

    assert_eq!(names(core, "restart"), ["Restart"]);
    assert!(search(core, "sleep")
        .iter()
        .all(|shown| shown.kind != KIND_COMMAND));
    assert_eq!(names(core, "/settings "), ["Displays", "Sound", "Wi-Fi"]);
    assert_eq!(names(core, "saf"), ["Safari", "Safari Technology Preview"]);
    free(core);
}

#[test]
fn a_command_chosen_for_a_query_is_first_for_it_next_time_and_forgettable() {
    let core = sample_core();
    assert!(replace(core, KIND_COMMAND, &["Sleep"]));
    let sleep = locator(KIND_COMMAND, "Sleep");

    record(core, "s", KIND_COMMAND, &sleep);

    let first = &search(core, "s")[0];
    assert_eq!((first.kind, first.name.as_str()), (KIND_COMMAND, "Sleep"));
    assert!(first.forgettable);
    assert!(forget(core, "s", KIND_COMMAND, &sleep));
    // The Frecency the Pick added stays, so it still leads the settings page
    // that matches as well, but nothing is left to forget. Apps that match as
    // well come first, as they would for any Command.
    let shown = search(core, "s");
    let at = shown
        .iter()
        .position(|shown| shown.kind == KIND_COMMAND)
        .unwrap();
    assert!(shown[..at].iter().all(|shown| shown.kind == KIND_APP));
    assert_eq!(shown[at].name, "Sleep");
    assert!(!shown[at].forgettable);
    assert_eq!(
        (shown[at + 1].kind, shown[at + 1].name.as_str()),
        (KIND_SETTINGS, "Sound")
    );
    free(core);
}

#[test]
fn no_scope_lists_the_commands() {
    let core = sample_core();
    assert!(replace(core, KIND_COMMAND, &["Sleep", "Sound Off"]));

    for query in [
        "/app s",
        "/settings s",
        "/app ",
        "/settings ",
        "/file s",
        "/folder s",
    ] {
        let shown = search(core, query);
        assert!(
            shown.iter().all(|shown| shown.kind != KIND_COMMAND),
            "{query:?}: {shown:?}"
        );
    }
    assert_eq!(names(core, "/settings s"), ["Sound", "Displays"]);
    free(core);
}

// Scopes.

#[test]
fn a_scope_narrows_the_query_to_its_items_without_answers() {
    let core = sample_core();

    assert_eq!(names(core, "/app sound"), ["Sound Studio"]);
    assert_eq!(names(core, "/settings sound"), ["Sound"]);
    assert_eq!(names(core, "/prefs s"), ["Sound", "Displays"]);
    assert!(search(core, "/app 1+1").is_empty());
    free(core);
}

#[test]
fn a_scope_with_nothing_after_it_lists_its_items() {
    let core = sample_core();

    assert_eq!(names(core, "/settings "), ["Displays", "Sound", "Wi-Fi"]);
    assert_eq!(names(core, "/se "), ["Displays", "Sound", "Wi-Fi"]);
    assert!(search(core, "/se ")
        .iter()
        .all(|shown| shown.kind == KIND_SETTINGS && shown.tier == TIER_NONE));
    free(core);
}

#[test]
fn in_a_scope_listed_with_nothing_typed_only_what_was_opened_is_forgettable() {
    let core = sample_core();
    assert!(search(core, "/settings ")
        .iter()
        .all(|shown| !shown.forgettable));

    record(core, "", KIND_SETTINGS, &locator(KIND_SETTINGS, "Wi-Fi"));

    let shown = search(core, "/settings ");
    assert_eq!(shown[0].name, "Wi-Fi");
    assert_eq!(
        shown
            .iter()
            .map(|shown| shown.forgettable)
            .collect::<Vec<_>>(),
        [true, false, false]
    );
    // Forgetting it there forgets it, as with nothing typed at all.
    assert!(forget(
        core,
        "/settings ",
        KIND_SETTINGS,
        &locator(KIND_SETTINGS, "Wi-Fi")
    ));
    assert_eq!(names(core, "/settings "), ["Displays", "Sound", "Wi-Fi"]);
    assert!(search(core, "").is_empty());
    free(core);
}

#[test]
fn file_type_scopes_and_the_folder_scope_go_by_the_index() {
    let tree = TempFolder::new("scopes");
    tree.file("Docs/plan.pdf");
    tree.file("Pictures/plan.PNG");
    tree.file("Plan/readme.txt");
    let core = sample_core();
    let root = tree.text();
    // SAFETY: `root` outlives the call.
    let started =
        unsafe { ferrolight_core_index_folder(core, root.as_ptr(), root.len(), ptr::null(), 0) };
    assert_eq!(started, INDEX_FOLDER_STARTED);
    eventually("the tree is indexed", || {
        names(core, "readme") == ["readme.txt"]
    });

    let found = |query| -> Vec<(u32, String)> {
        search(core, query)
            .into_iter()
            .map(|shown| (shown.kind, shown.name))
            .collect()
    };
    assert_eq!(found("/doc plan"), [(KIND_FILE, "plan.pdf".to_string())]);
    assert_eq!(found("/image plan"), [(KIND_FILE, "plan.PNG".to_string())]);
    assert_eq!(found("/folder plan"), [(KIND_FOLDER, "Plan".to_string())]);
    assert_eq!(found("/file plan").len(), 2);
    free(core);
}

/// The labels of the Scopes offered for `query`, which come before its Results.
fn offered(core: *const FerrolightCore, query: &str) -> Vec<String> {
    let shown = search(core, query);
    let scopes: Vec<String> = shown
        .iter()
        .take_while(|shown| shown.kind == KIND_SCOPE)
        .map(|shown| shown.name.clone())
        .collect();
    assert!(
        shown[scopes.len()..]
            .iter()
            .all(|shown| shown.kind != KIND_SCOPE),
        "{query:?}: {shown:?}"
    );
    scopes
}

/// The Result selected first for `query`.
fn selected(core: *const FerrolightCore, query: &str) -> String {
    // SAFETY: `query` outlives the call, and the Results are freed once.
    let at = unsafe {
        let results = ferrolight_core_search(core, query.as_ptr(), query.len(), 50);
        let at = ferrolight_results_selected(results);
        ferrolight_results_free(results);
        at
    };
    search(core, query)[at].name.clone()
}

#[test]
fn scopes_that_fit_what_follows_a_slash_are_offered_and_nothing_is_narrowed_yet() {
    let core = sample_core();

    let shown = search(core, "/f");

    let offered: Vec<(&str, &str, u32, bool)> = shown
        .iter()
        .map(|shown| {
            (
                shown.name.as_str(),
                shown.locator.as_str(),
                shown.kind,
                shown.forgettable,
            )
        })
        .collect();
    // Searched as typed, "/f" finds nothing more: no name holds a slash.
    assert_eq!(
        offered,
        [
            ("Files", "/file ", KIND_SCOPE, false),
            ("Folders", "/folder ", KIND_SCOPE, false),
        ]
    );
    assert_eq!(selected(core, "/f"), "Files");
    free(core);
}

#[test]
fn a_plain_word_offers_the_scope_above_every_result_from_its_third_letter() {
    let core = sample_core();
    assert!(replace(core, KIND_APP, &["Clip Studio", "Notes"]));

    assert_eq!(offered(core, "cl"), Vec::<String>::new());
    for query in ["cli", "clip", " CLIP "] {
        assert_eq!(offered(core, query), ["Clipboard history"], "{query:?}");
        assert_eq!(names(core, query)[1], "Clip Studio", "{query:?}");
    }
    assert_eq!(search(core, "clip")[0].locator, "/clipboard ");
    // Ignored, it goes away as soon as what is typed fits it no more.
    assert_eq!(offered(core, "clip s"), Vec::<String>::new());
    free(core);
}

#[test]
fn return_still_opens_what_a_plain_word_finds() {
    let core = sample_core();
    assert!(replace(
        core,
        KIND_APP,
        &["Photos", "Music", "Climate Panel"]
    ));

    assert_eq!(names(core, "photos")[..2], ["Images", "Photos"]);
    assert_eq!(selected(core, "photos"), "Photos");
    assert_eq!(selected(core, "mus"), "Music");
    // A loose match is a guess, and does not take the Scope's place.
    assert_eq!(names(core, "clip")[1], "Climate Panel");
    assert_eq!(selected(core, "clip"), "Clipboard history");
    // Until it was picked for this Query.
    record(core, "clip", KIND_APP, &locator(KIND_APP, "Climate Panel"));
    assert_eq!(selected(core, "clip"), "Climate Panel");
    free(core);
}

#[test]
fn with_nothing_else_found_the_scope_is_selected_and_the_web_is_still_offered() {
    let core = sample_core();

    let kinds: Vec<u32> = search(core, "clipb")
        .iter()
        .map(|shown| shown.kind)
        .collect();
    assert_eq!(kinds, [KIND_SCOPE, KIND_WEB_SEARCH]);
    assert_eq!(selected(core, "clipb"), "Clipboard history");
    free(core);
}

#[test]
fn a_guess_after_a_space_keeps_the_words_when_it_is_entered() {
    let core = sample_core();

    assert_eq!(offered(core, "/stgs dis"), ["Settings pages"]);
    assert_eq!(search(core, "/stgs dis")[0].locator, "/settings dis");
    assert_eq!(chip(core, "/stgs dis"), None);
    free(core);
}

#[test]
fn offered_scopes_count_toward_the_limit() {
    let core = sample_core();
    assert!(replace(core, KIND_APP, &["Photos", "Photos Helper"]));

    assert_eq!(search_limited(core, "photos", 0).0, []);
    let kinds = |limit| -> Vec<u32> {
        search_limited(core, "photos", limit)
            .0
            .iter()
            .map(|shown| shown.kind)
            .collect()
    };
    assert_eq!(kinds(1), [KIND_SCOPE]);
    assert_eq!(kinds(2), [KIND_SCOPE, KIND_APP]);
    free(core);
}

#[test]
fn an_offered_scopes_name_is_completed() {
    let core = sample_core();

    assert_eq!(completion(core, "clip"), "board");
    assert_eq!(completion(core, "/clip"), "board");
    assert_eq!(completion(core, "pho"), "tos");
    for query in ["clipboard", "clip ", "/", "/f", "/stgs"] {
        assert_eq!(completion(core, query), "", "{query:?}");
    }
    free(core);
}

#[test]
fn a_slash_alone_offers_every_scope_in_order() {
    let core = sample_core();

    for query in ["/", "  / "] {
        assert_eq!(
            offered(core, query),
            [
                "Apps",
                "Files",
                "Folders",
                "Documents",
                "Images",
                "Videos",
                "Audio",
                "Settings pages",
                "Quicklinks",
                "Clipboard history"
            ],
            "{query:?}"
        );
    }
    // A slash and then words is an ordinary Query.
    assert!(offered(core, "/ notes").is_empty());
    free(core);
}

#[test]
fn a_path_is_searched_as_typed_with_no_scope_offered() {
    let core = sample_core();

    assert!(offered(core, "/usr/local").is_empty());
    free(core);
}

// Suggestions from the Query History.

#[test]
fn past_queries_are_offered_right_after_the_first_result() {
    let core = sample_core();
    record(
        core,
        "safari tech",
        KIND_APP,
        &locator(KIND_APP, "Safari Technology Preview"),
    );
    record(
        core,
        "safari tech",
        KIND_APP,
        &locator(KIND_APP, "Safari Technology Preview"),
    );
    record(core, "sail", KIND_APP, &locator(KIND_APP, "Safari"));
    record(core, "safe", KIND_APP, &locator(KIND_APP, "Safari"));

    let shown = search(core, "sa");

    let kinds_and_names: Vec<(u32, &str)> = shown
        .iter()
        .take(4)
        .map(|shown| (shown.kind, shown.name.as_str()))
        .collect();
    assert_eq!(
        kinds_and_names[1..3],
        [(KIND_SUGGESTION, "safari tech"), (KIND_SUGGESTION, "safe")]
    );
    assert_eq!(kinds_and_names[0].0, KIND_APP);
    assert!(shown[1].forgettable && shown[2].forgettable);
    assert_eq!(shown[1].locator, "safari tech");
    assert_eq!(shown[1].tier, TIER_NONE);
    free(core);
}

#[test]
fn suggestions_count_toward_the_limit_and_never_push_out_the_first_result() {
    let core = sample_core();
    record(
        core,
        "safari tech",
        KIND_APP,
        &locator(KIND_APP, "Safari Technology Preview"),
    );
    record(core, "safe", KIND_APP, &locator(KIND_APP, "Safari"));

    let (shown, _) = search_limited(core, "sa", 2);
    assert_eq!(shown.len(), 2);
    assert_eq!(shown[0].kind, KIND_APP);
    assert_eq!(shown[1].kind, KIND_SUGGESTION);

    let (one, _) = search_limited(core, "sa", 1);
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].kind, KIND_APP);
    free(core);
}

#[test]
fn with_nothing_else_found_the_suggestions_come_before_the_web_search() {
    let core = sample_core();
    record(core, "zebra stripes", KIND_APP, &locator(KIND_APP, "Notes"));

    assert_eq!(
        search(core, "zeb")
            .iter()
            .map(|shown| (shown.kind, shown.name.as_str()))
            .collect::<Vec<_>>(),
        [(KIND_SUGGESTION, "zebra stripes"), (KIND_WEB_SEARCH, "zeb")]
    );
    free(core);
}

#[test]
fn a_copied_answer_records_its_query() {
    let data = TempFolder::new("scopes-calc");
    let core = sample_core();
    let path = data.text();
    // SAFETY: `path` outlives the call.
    assert!(unsafe { ferrolight_core_set_data_directory(core, path.as_ptr(), path.len()) });
    let (query, answer) = ("120 + 15%", "138");

    // SAFETY: `query` and `answer` outlive the call.
    assert!(unsafe {
        ferrolight_core_record_calculation(
            core,
            query.as_ptr(),
            query.len(),
            answer.as_ptr(),
            answer.len(),
        )
    });

    // "120 + 1" is a calculation of its own, and starts the one copied.
    let shown = search(core, "120 + 1");
    assert_eq!(shown[0].kind, KIND_ANSWER);
    assert_eq!(shown[1].kind, KIND_SUGGESTION);
    assert_eq!(shown[1].name, "120 + 15%");
    assert!(data.path.join("queries.txt").is_file());
    free(core);
}

#[test]
fn a_suggestion_can_be_forgotten_and_the_history_cleared_and_paused() {
    let core = sample_core();
    record(
        core,
        "safari tech",
        KIND_APP,
        &locator(KIND_APP, "Safari Technology Preview"),
    );
    record(core, "safe", KIND_APP, &locator(KIND_APP, "Safari"));

    assert!(forget(core, "sa", KIND_SUGGESTION, "safari tech"));
    assert!(!forget(core, "sa", KIND_SUGGESTION, "safari tech"));
    assert_eq!(
        search(core, "sa")
            .iter()
            .filter(|shown| shown.kind == KIND_SUGGESTION)
            .count(),
        1
    );

    // SAFETY: `core` is live.
    unsafe {
        assert!(!ferrolight_core_query_history_paused(core));
        assert!(ferrolight_core_set_query_history_paused(core, true));
        assert!(ferrolight_core_query_history_paused(core));
    }
    record(core, "sail", KIND_APP, &locator(KIND_APP, "Safari"));
    assert!(search(core, "sai")
        .iter()
        .all(|shown| shown.kind != KIND_SUGGESTION));

    // SAFETY: `core` is live.
    assert!(unsafe { ferrolight_core_clear_query_history(core) });
    assert!(search(core, "sa")
        .iter()
        .all(|shown| shown.kind != KIND_SUGGESTION));
    free(core);
}

// Completion.

#[test]
fn a_query_is_completed_as_the_name_of_a_first_result_chosen_before() {
    let core = sample_core();
    assert_eq!(completion(core, "saf"), "");

    record(core, "", KIND_APP, &locator(KIND_APP, "Safari"));

    assert_eq!(completion(core, "saf"), "ari");
    assert_eq!(completion(core, "SAF"), "ari");
    assert_eq!(completion(core, "/app saf"), "ari");
    assert_eq!(completion(core, "saf "), "");
    // Notes was never chosen.
    assert_eq!(completion(core, "no"), "");
    free(core);
}

#[test]
fn there_is_no_completion_after_an_answer_or_for_a_name_the_query_does_not_start() {
    let core = sample_core();
    record(core, "", KIND_APP, &locator(KIND_APP, "Safari"));
    record(core, "fari", KIND_APP, &locator(KIND_APP, "Safari"));

    assert_eq!(completion(core, "fari"), "");
    assert_eq!(completion(core, "1+1"), "");

    let mut len = usize::MAX;
    // SAFETY: null is a documented argument, and `len` a valid place to write.
    assert!(unsafe { ferrolight_results_completion(ptr::null(), &mut len) }.is_null());
    assert_eq!(len, 0);
    free(core);
}

// The Scope a Query is narrowed to, for the interface to show as a chip.

/// The label of the Scope the Results of `query` name, and the byte offset in
/// `query` where the words after it start; nil when they name none.
fn chip(core: *const FerrolightCore, query: &str) -> Option<(String, usize)> {
    // SAFETY: `query` outlives the call.
    let results = unsafe { ferrolight_core_search(core, query.as_ptr(), query.len(), 50) };
    assert!(!results.is_null());
    let mut len = usize::MAX;
    let mut words_start = usize::MAX;
    // SAFETY: `results` is alive, and `len` and `words_start` are valid places to write.
    let label = unsafe { ferrolight_results_scope(results, &mut len, &mut words_start) };
    let named = if label.is_null() {
        assert_eq!((len, words_start), (0, 0));
        None
    } else {
        Some((text(label, len), words_start))
    };
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_results_free(results) };
    named
}

#[test]
fn a_scope_ended_by_a_space_is_named_with_where_its_words_start() {
    let core = sample_core();
    assert_eq!(chip(core, "/file report"), Some(("Files".to_string(), 6)));
    assert_eq!(chip(core, "/file "), Some(("Files".to_string(), 6)));
    // An alias, any case, or a beginning; the first of several that share it.
    assert_eq!(chip(core, "/DIR taxes"), Some(("Folders".to_string(), 5)));
    assert_eq!(chip(core, "/fo taxes"), Some(("Folders".to_string(), 4)));
    assert_eq!(chip(core, "/f taxes"), Some(("Files".to_string(), 3)));
    assert_eq!(
        chip(core, "/c invoice"),
        Some(("Clipboard history".to_string(), 3))
    );
    // Spaces before the Scope and between it and its words are its own.
    assert_eq!(chip(core, "  /app  saf"), Some(("Apps".to_string(), 8)));
    // The words start after the spaces even when nothing follows them.
    assert_eq!(chip(core, "/doc   "), Some(("Documents".to_string(), 7)));
    free(core);
}

#[test]
fn no_scope_is_named_while_its_letters_are_still_being_typed() {
    let core = sample_core();
    for query in ["/fi", "/file", " /ap", "/c", "clip", "clipboard"] {
        assert_eq!(chip(core, query), None, "{query:?}");
    }
    free(core);
}

#[test]
fn an_ordinary_query_or_a_path_names_none() {
    let core = sample_core();
    for query in [
        "",
        "   ",
        "safari",
        "/",
        "/ ",
        "/ notes",
        "/us",
        "/usr/local",
        "/usr local",
    ] {
        assert_eq!(chip(core, query), None, "{query:?}");
    }

    let mut len = usize::MAX;
    let mut words_start = usize::MAX;
    // SAFETY: null is a documented argument, and both out-pointers valid places to write.
    assert!(unsafe { ferrolight_results_scope(ptr::null(), &mut len, &mut words_start) }.is_null());
    assert_eq!((len, words_start), (0, 0));
    // SAFETY: null is a documented argument.
    assert_eq!(unsafe { ferrolight_results_selected(ptr::null()) }, 0);
    // SAFETY: null out-pointers are documented arguments.
    assert!(
        unsafe { ferrolight_results_scope(ptr::null(), ptr::null_mut(), ptr::null_mut()) }
            .is_null()
    );
    free(core);
}

#[test]
fn a_null_core_is_refused_by_the_query_history_calls() {
    // SAFETY: null is a documented argument for each of these calls.
    unsafe {
        assert!(!ferrolight_core_clear_query_history(ptr::null_mut()));
        assert!(!ferrolight_core_set_query_history_paused(
            ptr::null_mut(),
            true
        ));
        assert!(!ferrolight_core_query_history_paused(ptr::null()));
    }
}

// Correction: a Query that finds nothing solid is searched for as corrected,
// and the corrected Query comes back for the interface to show (ADR 0009).

/// The Correction `query` was searched for as, empty for none, and the names
/// of the Results.
fn corrected(core: *const FerrolightCore, query: &str) -> (String, Vec<String>) {
    // SAFETY: `query` outlives the call.
    let results = unsafe { ferrolight_core_search(core, query.as_ptr(), query.len(), 50) };
    assert!(!results.is_null());
    let mut len = usize::MAX;
    // SAFETY: `results` is alive and `len` is a valid place to write.
    let correction = text(
        unsafe { ferrolight_results_correction(results, &mut len) },
        len,
    );
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_results_free(results) };
    (correction, names(core, query))
}

#[test]
fn a_typo_is_searched_for_as_corrected_and_the_correction_comes_back() {
    let core = sample_core();
    let (correction, names) = corrected(core, "noets");
    assert_eq!(correction, "notes");
    assert_eq!(names, ["Notes"], "no offer to search the web for the typo");
    assert_eq!(corrected(core, "notes").0, "");
    free(core);
}

#[test]
fn a_typo_after_a_scope_is_corrected_within_it() {
    let core = sample_core();
    assert_eq!(corrected(core, "/app noets").0, "notes");
    assert_eq!(corrected(core, "/settings noets").0, "");
    free(core);
}

#[test]
fn answers_and_the_clipboard_are_never_corrected() {
    let core = sample_core();
    assert_eq!(corrected(core, "12 + 3").0, "");
    assert_eq!(corrected(core, "/clip noets").0, "");
    let mut len = usize::MAX;
    // SAFETY: null is a documented argument, and `len` a valid place to write.
    assert!(unsafe { ferrolight_results_correction(ptr::null(), &mut len) }.is_null());
    assert_eq!(len, 0);
    free(core);
}
