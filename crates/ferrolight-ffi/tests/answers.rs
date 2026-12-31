//! Instant Answers through the boundary, called with raw pointers and lengths
//! exactly as C would call them: the answer as the first Result, the exchange
//! rates the app downloads, and the calculation history.

mod support;

use std::{ptr, thread};

use ferrolight_ffi::{
    ferrolight_core_accept_exchange_rates, ferrolight_core_clear_calculations,
    ferrolight_core_exchange_rates_due, ferrolight_core_free, ferrolight_core_index_folder,
    ferrolight_core_new, ferrolight_core_record_calculation, ferrolight_core_replace_items,
    ferrolight_core_search, ferrolight_core_set_data_directory, ferrolight_core_set_region,
    ferrolight_exchange_rates_url, ferrolight_results_count, ferrolight_results_free,
    ferrolight_results_get, FerrolightCore, FerrolightItem, FerrolightResult,
};

use crate::support::{eventually, TempFolder};

/// A response saved from the exchange-rate source on 3 December 2026: every
/// currency's rate against the euro, with 1.0885 US dollars and 161.64 Nepalese
/// rupees to the euro, both published that day.
const RATES_RESPONSE: &[u8] =
    include_bytes!("../../ferrolight-answers/tests/fixtures/frankfurter-eur-2026-12-03.json");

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
    lead: String,
    choosable: bool,
    may_show_in_field: bool,
}

/// An Instant Answer as it should cross the boundary: shown as `name`, copied
/// as `copied`, with the Query it answers as its locator; it can be chosen, and
/// may be drawn in the search field after the Query.
fn answer(name: &str, query: &str, copied: &str, note: &str) -> Shown {
    Shown {
        name: name.to_string(),
        locator: query.to_string(),
        kind: KIND_ANSWER,
        tier: TIER_NONE,
        copied: copied.to_string(),
        note: note.to_string(),
        lead: String::new(),
        choosable: true,
        may_show_in_field: true,
    }
}

/// An app, file or folder as it should cross the boundary: it can be chosen,
/// and is always a row.
fn item(name: &str, locator: &str, kind: u32, tier: u32) -> Shown {
    Shown {
        name: name.to_string(),
        locator: locator.to_string(),
        kind,
        tier,
        copied: String::new(),
        note: String::new(),
        lead: String::new(),
        choosable: true,
        may_show_in_field: false,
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
            assert!(unsafe { ferrolight_results_get(results, index, &mut result) });
            Shown {
                name: text(result.name, result.name_len),
                locator: text(result.locator, result.locator_len),
                kind: result.kind,
                tier: result.tier,
                copied: text(result.copied, result.copied_len),
                note: text(result.note, result.note_len),
                lead: text(result.lead, result.lead_len),
                choosable: result.choosable,
                may_show_in_field: result.may_show_in_field,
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

/// The Instant Answers among the Results for `query`.
fn answers(core: *const FerrolightCore, query: &str) -> Vec<Shown> {
    search(core, query)
        .into_iter()
        .filter(|shown| shown.kind == KIND_ANSWER)
        .collect()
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

/// Keeps the core's exchange rates and calculation history in `directory`.
fn set_data_directory(core: *mut FerrolightCore, directory: &str) -> bool {
    // SAFETY: `directory` outlives the call.
    unsafe { ferrolight_core_set_data_directory(core, directory.as_ptr(), directory.len()) }
}

/// Hands the core the bytes of a response from the exchange-rate source.
fn accept_exchange_rates(core: *mut FerrolightCore, response: &[u8]) -> bool {
    // SAFETY: `response` outlives the call.
    unsafe { ferrolight_core_accept_exchange_rates(core, response.as_ptr(), response.len()) }
}

fn exchange_rates_due(core: *const FerrolightCore) -> bool {
    // SAFETY: the core is alive, or null, which is allowed.
    unsafe { ferrolight_core_exchange_rates_due(core) }
}

#[test]
fn the_url_to_download_the_exchange_rates_from_is_the_central_banks_rates_on_frankfurter() {
    let mut len = usize::MAX;

    // SAFETY: `len` is a valid place to write the length.
    let url = unsafe { ferrolight_exchange_rates_url(&mut len) };

    assert_eq!(
        text(url, len),
        "https://api.frankfurter.dev/v2/rates?base=EUR"
    );
    // The length may also be left unread.
    // SAFETY: a null length place is allowed.
    assert_eq!(
        unsafe { ferrolight_exchange_rates_url(ptr::null_mut()) },
        url
    );
}

#[test]
fn exchange_rates_are_due_once_a_data_directory_to_keep_them_in_is_set() {
    let data = TempFolder::new("rates-due");
    let core = ferrolight_core_new();
    assert!(!exchange_rates_due(core));

    assert!(set_data_directory(core, data.text()));

    assert!(exchange_rates_due(core));
    free(core);
}

#[test]
fn exchange_rates_handed_to_the_core_convert_currencies_and_are_not_due_again_that_day() {
    let data = TempFolder::new("rates-accepted");
    let core = ferrolight_core_new();
    assert!(set_data_directory(core, data.text()));
    assert_eq!(answers(core, "100 usd to eur"), []);

    assert!(accept_exchange_rates(core, RATES_RESPONSE));

    // 100 / 1.0885 = 91.8695...
    assert_eq!(
        search(core, "100 usd to eur"),
        [answer(
            "91.87 EUR",
            "100 usd to eur",
            "91.87 EUR",
            "Exchange rates from 3 Dec 2026 · Frankfurter"
        )]
    );
    // 100 / 1.0885 × 161.64 = 14,849.79...
    assert_eq!(
        search(core, "100 usd to npr"),
        [answer(
            "14,849.79 NPR",
            "100 usd to npr",
            "14849.79 NPR",
            "Exchange rates from 3 Dec 2026 · Frankfurter"
        )]
    );
    assert!(!exchange_rates_due(core));
    free(core);
}

#[test]
fn an_answer_converting_at_an_old_exchange_rate_is_a_row_where_its_note_is_read_in_full() {
    let data = TempFolder::new("rates-old");
    let core = ferrolight_core_new();
    assert!(set_data_directory(core, data.text()));
    // The rupee's rate is eight days older than the dollar's.
    assert!(accept_exchange_rates(
        core,
        br#"[
            {"date":"2026-12-03","base":"EUR","quote":"USD","rate":1.0885},
            {"date":"2026-11-25","base":"EUR","quote":"NPR","rate":160.0}
        ]"#
    ));

    // 100 / 1.0885 × 160 = 14,699.13...
    assert_eq!(
        search(core, "100 usd to npr"),
        [Shown {
            may_show_in_field: false,
            ..answer(
                "14,699.13 NPR",
                "100 usd to npr",
                "14699.13 NPR",
                "Rate for NPR from 25 Nov 2026, older than the others · Frankfurter"
            )
        }]
    );
    // Converting with the dollar's rate alone uses no old rate.
    assert_eq!(
        search(core, "100 eur to usd")
            .first()
            .map(|shown| shown.may_show_in_field),
        Some(true)
    );
    free(core);
}

#[test]
fn exchange_rates_kept_by_one_core_are_used_by_the_next_with_the_same_data_directory() {
    let data = TempFolder::new("rates-kept");
    let first = ferrolight_core_new();
    assert!(set_data_directory(first, data.text()));
    assert!(accept_exchange_rates(first, RATES_RESPONSE));
    free(first);

    let next = ferrolight_core_new();
    assert!(set_data_directory(next, data.text()));

    assert!(!exchange_rates_due(next));
    assert_eq!(
        search(next, "100 usd to eur")
            .first()
            .map(|shown| shown.note.as_str()),
        Some("Exchange rates from 3 Dec 2026 · Frankfurter")
    );
    free(next);
}

#[test]
fn a_response_that_is_not_exchange_rates_is_refused_and_the_rates_before_are_kept() {
    let data = TempFolder::new("rates-refused");
    let core = ferrolight_core_new();
    assert!(set_data_directory(core, data.text()));
    assert!(accept_exchange_rates(core, RATES_RESPONSE));

    assert!(!accept_exchange_rates(
        core,
        b"<html>502 Bad Gateway</html>"
    ));
    assert!(!accept_exchange_rates(core, &RATES_RESPONSE[..100]));
    assert!(!accept_exchange_rates(core, b""));

    assert_eq!(
        search(core, "100 usd to eur")
            .first()
            .map(|shown| shown.name.as_str()),
        Some("91.87 EUR")
    );
    free(core);
}

#[test]
fn exchange_rates_are_refused_without_a_data_directory_to_keep_them_in() {
    let core = ferrolight_core_new();

    assert!(!accept_exchange_rates(core, RATES_RESPONSE));

    assert_eq!(answers(core, "100 usd to eur"), []);
    free(core);
}

#[test]
fn a_data_directory_that_is_empty_or_not_utf8_is_refused() {
    let data = TempFolder::new("bad-data-dir");
    let mut not_utf8 = data.text().as_bytes().to_vec();
    not_utf8.extend_from_slice(b"/\xFF");
    let core = ferrolight_core_new();

    assert!(!set_data_directory(core, ""));
    // SAFETY: `not_utf8` outlives the call.
    assert!(!unsafe {
        ferrolight_core_set_data_directory(core, not_utf8.as_ptr(), not_utf8.len())
    });
    // SAFETY: a null directory of length zero is allowed.
    assert!(!unsafe { ferrolight_core_set_data_directory(core, ptr::null(), 0) });

    assert!(!exchange_rates_due(core));
    free(core);
}

/// Tells the core the region the computer is set to.
fn set_region(core: *mut FerrolightCore, region: &str) -> bool {
    // SAFETY: `region` outlives the call.
    unsafe { ferrolight_core_set_region(core, region.as_ptr(), region.len()) }
}

/// What "100 rs to usd" is answered, converting with the saved rates.
fn rupees_in_dollars(core: *const FerrolightCore) -> Option<String> {
    search(core, "100 rs to usd")
        .into_iter()
        .find(|shown| shown.kind == KIND_ANSWER)
        .map(|shown| shown.name)
}

#[test]
fn the_region_set_on_the_core_chooses_which_rupee_rs_means() {
    let data = TempFolder::new("region");
    let core = ferrolight_core_new();
    assert!(set_data_directory(core, data.text()));
    assert!(accept_exchange_rates(core, RATES_RESPONSE));
    // Without a region, the Indian rupee: 100 / 100.8 × 1.0885 = 1.0798…
    assert_eq!(rupees_in_dollars(core).as_deref(), Some("1.08 USD"));

    assert!(set_region(core, "NP"));

    // In Nepal, the Nepalese rupee: 100 / 161.64 × 1.0885 = 0.6734…
    assert_eq!(rupees_in_dollars(core).as_deref(), Some("0.67 USD"));
    // In any case.
    assert!(set_region(core, "in"));
    assert_eq!(rupees_in_dollars(core).as_deref(), Some("1.08 USD"));
    free(core);
}

#[test]
fn a_region_that_is_not_two_letters_is_refused_and_an_empty_one_clears_it() {
    let data = TempFolder::new("region-refused");
    let core = ferrolight_core_new();
    assert!(set_data_directory(core, data.text()));
    assert!(accept_exchange_rates(core, RATES_RESPONSE));
    assert!(set_region(core, "NP"));

    for refused in ["419", "Nepal", "N", "NP ", "ÑP"] {
        assert!(!set_region(core, refused), "{refused:?} is not a region");
    }
    assert_eq!(rupees_in_dollars(core).as_deref(), Some("0.67 USD"));
    assert!(!set_region(ptr::null_mut(), "NP"));

    assert!(set_region(core, ""));
    assert_eq!(rupees_in_dollars(core).as_deref(), Some("1.08 USD"));
    free(core);
}

#[test]
fn a_null_core_is_refused_by_every_answer_call() {
    let data = TempFolder::new("null-core");

    assert!(!set_data_directory(ptr::null_mut(), data.text()));
    assert!(!exchange_rates_due(ptr::null()));
    assert!(!accept_exchange_rates(ptr::null_mut(), RATES_RESPONSE));
    assert!(!set_region(ptr::null_mut(), "NP"));
}

/// Records that `answer` was copied for the calculation `query`.
fn record(core: *mut FerrolightCore, query: &str, answer: &str) -> bool {
    // SAFETY: `query` and `answer` outlive the call.
    unsafe {
        ferrolight_core_record_calculation(
            core,
            query.as_ptr(),
            query.len(),
            answer.as_ptr(),
            answer.len(),
        )
    }
}

/// A recalled calculation as it should cross the boundary: the answer as its
/// name, led by its Query and an equals sign, shown more quietly. It can be
/// chosen, and is always a row, where its Query is read before it.
fn recalled(query: &str, answer: &str) -> Shown {
    Shown {
        lead: format!("{query} ="),
        may_show_in_field: false,
        ..self::answer(answer, query, answer, "")
    }
}

/// What the Query `=` shows while no calculation is kept: a notice, an answer
/// Result with nothing to copy that cannot be chosen, saying in `hint` how the
/// history fills up.
fn empty_history(hint: &str) -> Shown {
    Shown {
        note: hint.to_string(),
        choosable: false,
        may_show_in_field: false,
        ..self::answer("No calculations yet", "=", "", "")
    }
}

/// The notice `=` shows while no calculation is kept, naming the key as a Mac's
/// keyboard does.
#[cfg(target_os = "macos")]
fn no_calculations() -> Shown {
    empty_history("Press Return on an answer to keep it here")
}

/// The notice `=` shows while no calculation is kept, naming the key as the
/// keyboards of Windows and Linux do.
#[cfg(not(target_os = "macos"))]
fn no_calculations() -> Shown {
    empty_history("Press Enter on an answer to keep it here")
}

#[cfg(target_os = "macos")]
#[test]
fn on_a_mac_the_empty_history_says_to_press_return() {
    let core = ferrolight_core_new();

    let shown = search(core, "=");

    assert_eq!(shown[0].note, "Press Return on an answer to keep it here");
    free(core);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn elsewhere_than_on_a_mac_the_empty_history_says_to_press_enter() {
    let core = ferrolight_core_new();

    let shown = search(core, "=");

    assert_eq!(shown[0].note, "Press Enter on an answer to keep it here");
    free(core);
}

#[test]
fn the_query_made_of_an_equals_sign_says_how_the_history_fills_up_while_it_is_empty() {
    let data = TempFolder::new("recall-empty");
    let core = ferrolight_core_new();
    assert_eq!(search(core, "="), [no_calculations()]);
    assert!(set_data_directory(core, data.text()));

    assert_eq!(search(core, " = "), [no_calculations()]);

    assert!(record(core, "1 + 1", "2"));
    assert_eq!(search(core, "="), [recalled("1 + 1", "2")]);
    free(core);
}

#[test]
fn a_recorded_calculation_is_recalled_by_the_query_made_of_an_equals_sign() {
    let data = TempFolder::new("recall");
    let core = ferrolight_core_new();
    assert!(set_data_directory(core, data.text()));

    assert!(record(core, "120 + 15%", "138"));

    assert_eq!(search(core, "="), [recalled("120 + 15%", "138")]);
    free(core);
}

#[test]
fn calculations_are_recalled_newest_first_and_one_copied_again_moves_to_the_top() {
    let data = TempFolder::new("recall-order");
    let core = ferrolight_core_new();
    assert!(set_data_directory(core, data.text()));

    assert!(record(core, "120 + 15%", "138"));
    assert!(record(core, "15% of 80", "12"));
    assert!(record(core, "100 usd to eur", "92.11 EUR"));
    assert!(record(core, "120 + 15%", "138"));
    // The same Query with another answer is another calculation.
    assert!(record(core, "100 usd to eur", "91.50 EUR"));

    assert_eq!(
        search(core, "="),
        [
            recalled("100 usd to eur", "91.50 EUR"),
            recalled("120 + 15%", "138"),
            recalled("100 usd to eur", "92.11 EUR"),
            recalled("15% of 80", "12"),
        ]
    );
    free(core);
}

#[test]
fn at_most_a_hundred_calculations_are_kept_and_the_oldest_are_forgotten() {
    let data = TempFolder::new("recall-limit");
    let core = ferrolight_core_new();
    assert!(set_data_directory(core, data.text()));

    for n in 1..=105 {
        assert!(record(core, &format!("{n} + 1"), &(n + 1).to_string()));
    }

    let kept = search_limited(core, "=", 500);
    assert_eq!(kept.len(), 100);
    assert_eq!(kept[0], recalled("105 + 1", "106"));
    assert_eq!(kept[99], recalled("6 + 1", "7"));
    free(core);
}

#[test]
fn the_history_is_kept_in_the_data_directory_for_the_next_core() {
    let data = TempFolder::new("recall-kept");
    let first = ferrolight_core_new();
    assert!(set_data_directory(first, data.text()));
    assert!(record(first, "  2^10 ", "1024"));
    // Tabs, line breaks and backslashes survive the file.
    assert!(record(first, "a\tb\\c", "x\ny\rz"));
    free(first);

    let next = ferrolight_core_new();
    assert!(set_data_directory(next, data.text()));

    assert_eq!(
        search(next, "="),
        [recalled("a\tb\\c", "x\ny\rz"), recalled("2^10", "1024")]
    );
    free(next);
}

#[test]
fn recalling_finds_no_items_even_with_an_equals_sign_in_their_names() {
    let data = TempFolder::new("recall-only");
    let core = ferrolight_core_new();
    replace_apps(core, &[("x = y", "/Applications/Equals.app")]);
    assert!(set_data_directory(core, data.text()));
    assert_eq!(search(core, "="), [no_calculations()]);

    assert!(record(core, "1 + 1", "2"));

    assert_eq!(search(core, " = "), [recalled("1 + 1", "2")]);
    assert_eq!(
        search(core, "x =").first().map(|shown| shown.kind),
        Some(KIND_APP)
    );
    free(core);
}

#[test]
fn a_calculation_is_not_recorded_without_a_data_directory_or_with_a_blank_query_or_answer() {
    let data = TempFolder::new("recall-refused");
    let core = ferrolight_core_new();
    assert!(!record(core, "1 + 1", "2"));
    assert!(set_data_directory(core, data.text()));

    assert!(!record(core, "  ", "2"));
    assert!(!record(core, "1 + 1", ""));
    assert!(!record(core, &"1".repeat(5000), "2"));
    assert!(!record(ptr::null_mut(), "1 + 1", "2"));

    assert_eq!(search(core, "="), [no_calculations()]);
    free(core);
}

fn clear_calculations(core: *mut FerrolightCore) -> bool {
    // SAFETY: the core is alive, or null, which is allowed.
    unsafe { ferrolight_core_clear_calculations(core) }
}

#[test]
fn clearing_the_history_forgets_every_calculation_for_this_core_and_the_next() {
    let data = TempFolder::new("recall-cleared");
    let core = ferrolight_core_new();
    assert!(set_data_directory(core, data.text()));
    assert!(record(core, "1 + 1", "2"));
    assert!(record(core, "2 + 2", "4"));

    assert!(clear_calculations(core));

    assert_eq!(search(core, "="), [no_calculations()]);
    free(core);
    let next = ferrolight_core_new();
    assert!(set_data_directory(next, data.text()));
    assert_eq!(search(next, "="), [no_calculations()]);
    // Recording starts again from nothing.
    assert!(record(next, "3 + 3", "6"));
    assert_eq!(search(next, "="), [recalled("3 + 3", "6")]);
    free(next);
}

#[test]
fn clearing_succeeds_with_nothing_to_clear_and_is_refused_for_a_null_core() {
    let core = ferrolight_core_new();

    assert!(clear_calculations(core));
    assert!(!clear_calculations(ptr::null_mut()));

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
fn every_answer_call_may_run_on_one_core_at_the_same_time_as_searches() {
    let data = TempFolder::new("answers-together");
    let core = SharedCore(ferrolight_core_new());
    assert!(set_data_directory(core.get(), data.text()));

    thread::scope(|threads| {
        threads.spawn(|| {
            for _ in 0..20 {
                assert!(accept_exchange_rates(core.get(), RATES_RESPONSE));
                exchange_rates_due(core.get());
            }
        });
        threads.spawn(|| {
            for n in 0..50 {
                assert!(record(
                    core.get(),
                    &format!("{n} * 2"),
                    &(n * 2).to_string()
                ));
                if n % 10 == 9 {
                    assert!(clear_calculations(core.get()));
                }
            }
        });
        threads.spawn(|| {
            for _ in 0..10 {
                assert!(set_data_directory(core.get(), data.text()));
            }
        });
        threads.spawn(|| {
            for region in ["NP", "IN", "", "US"].repeat(10) {
                assert!(set_region(core.get(), region));
            }
        });
        for _ in 0..3 {
            threads.spawn(|| {
                for _ in 0..50 {
                    assert_eq!(search(core.get(), "120 + 15%")[0].name, "138");
                    assert!(search(core.get(), "=").len() <= 50);
                    search(core.get(), "100 usd to eur");
                }
            });
        }
    });

    assert_eq!(search(core.get(), "100 usd to eur")[0].name, "91.87 EUR");
    free(core.get());
}
