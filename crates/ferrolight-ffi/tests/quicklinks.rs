//! Quicklinks through the boundary: what their rows say and open, what is
//! remembered of them, and changing the list (ADR 0019).

mod support;

use std::mem::MaybeUninit;
use std::{fs, ptr};

use ferrolight_ffi::{
    ferrolight_core_change_quicklink, ferrolight_core_forget, ferrolight_core_free,
    ferrolight_core_new, ferrolight_core_record_pick, ferrolight_core_reload_settings,
    ferrolight_core_replace_items, ferrolight_core_search, ferrolight_core_set_data_directory,
    ferrolight_core_settings, ferrolight_results_correction, ferrolight_results_count,
    ferrolight_results_free, ferrolight_results_get, ferrolight_results_scope,
    ferrolight_results_selected, ferrolight_settings_free, ferrolight_settings_quicklink,
    ferrolight_settings_quicklink_count, ferrolight_settings_refusal, FerrolightCore,
    FerrolightItem, FerrolightQuicklink,
};

use crate::support::TempFolder;

const KIND_APP: u32 = 0;
const KIND_ANSWER: u32 = 3;
const KIND_SUGGESTION: u32 = 6;
const KIND_SCOPE: u32 = 9;
const KIND_QUICKLINK: u32 = 10;
const TIER_EXACT_NAME: u32 = 0;
const TIER_NONE: u32 = u32::MAX;
const SAVED: u32 = 0;
const INVALID: u32 = 3;
const FAILED: u32 = 5;

/// A Result read back.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Shown {
    kind: u32,
    tier: u32,
    name: String,
    words: String,
    note: String,
    locator: String,
    fill: String,
    saved_address: String,
    forgettable: bool,
    choosable: bool,
}

/// What a search returned.
struct Found {
    rows: Vec<Shown>,
    correction: String,
    scope: String,
    selected: usize,
}

fn text(pointer: *const u8, len: usize) -> String {
    if pointer.is_null() {
        assert_eq!(len, 0);
        return String::new();
    }
    // SAFETY: the boundary promises each pointer is valid for its length until
    // what it came from is freed, which it is not yet.
    let bytes = unsafe { std::slice::from_raw_parts(pointer, len) };
    String::from_utf8(bytes.to_vec()).expect("text from the boundary is UTF-8")
}

fn search(core: *const FerrolightCore, query: &str) -> Found {
    // SAFETY: `query` outlives the call, and the Results are alive until they
    // are freed below, once.
    unsafe {
        let results = ferrolight_core_search(core, query.as_ptr(), query.len(), 50);
        assert!(!results.is_null());
        let rows = (0..ferrolight_results_count(results))
            .map(|index| {
                let mut row = MaybeUninit::uninit();
                assert!(ferrolight_results_get(results, index, row.as_mut_ptr()));
                let row = row.assume_init();
                Shown {
                    kind: row.kind,
                    tier: row.tier,
                    name: text(row.name, row.name_len),
                    words: text(row.words, row.words_len),
                    note: text(row.note, row.note_len),
                    locator: text(row.locator, row.locator_len),
                    fill: text(row.fill, row.fill_len),
                    saved_address: text(row.saved_address, row.saved_address_len),
                    forgettable: row.forgettable,
                    choosable: row.choosable,
                }
            })
            .collect();
        let (mut correction, mut scope) = (0, 0);
        let start = ferrolight_results_correction(results, &mut correction);
        let label = ferrolight_results_scope(results, &mut scope, ptr::null_mut());
        let found = Found {
            rows,
            correction: text(start, correction),
            scope: text(label, scope),
            selected: ferrolight_results_selected(results),
        };
        ferrolight_results_free(results);
        found
    }
}

fn names(rows: &[Shown]) -> Vec<&str> {
    rows.iter().map(|row| row.name.as_str()).collect()
}

/// A core, and the data folder it keeps things in.
struct Held {
    core: *mut FerrolightCore,
    folder: TempFolder,
}

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: freed once, and not used again.
        unsafe { ferrolight_core_free(self.core) };
    }
}

fn open(folder: &TempFolder) -> *mut FerrolightCore {
    let core = ferrolight_core_new();
    let path = folder.text();
    // SAFETY: `path` outlives the call.
    assert!(unsafe { ferrolight_core_set_data_directory(core, path.as_ptr(), path.len()) });
    core
}

/// A core with the settings file `settings`, or a new one for none.
fn held(settings: Option<&str>) -> Held {
    let folder = TempFolder::new("quicklinks");
    if let Some(settings) = settings {
        fs::write(folder.at("settings.toml"), settings).unwrap();
    }
    Held {
        core: open(&folder),
        folder,
    }
}

fn replace_apps(core: *mut FerrolightCore, names: &[&str]) {
    let items: Vec<FerrolightItem> = names
        .iter()
        .map(|name| FerrolightItem {
            name: name.as_ptr(),
            name_len: name.len(),
            locator: name.as_ptr(),
            locator_len: name.len(),
        })
        .collect();
    // SAFETY: `items` and the text it points at outlive the call.
    assert!(unsafe { ferrolight_core_replace_items(core, KIND_APP, items.as_ptr(), items.len()) });
}

fn record(core: *mut FerrolightCore, query: &str, kind: u32, locator: &str) -> bool {
    let (q, l) = (query.as_ptr(), locator.as_ptr());
    // SAFETY: `query` and `locator` outlive the call.
    unsafe { ferrolight_core_record_pick(core, q, query.len(), kind, l, locator.len()) }
}

/// A Quicklink as the boundary takes it, borrowing its text.
fn link(name: &str, keyword: &str, address: &str) -> FerrolightQuicklink {
    FerrolightQuicklink {
        name: name.as_ptr(),
        name_len: name.len(),
        keyword: keyword.as_ptr(),
        keyword_len: keyword.len(),
        address: address.as_ptr(),
        address_len: address.len(),
        hotkey: ptr::null(),
        hotkey_len: 0,
    }
}

/// Changes the Quicklink that opens `address` to `link`, removes it, or adds
/// `link` for no address.
fn change(core: *mut FerrolightCore, address: &str, link: Option<&FerrolightQuicklink>) -> u32 {
    let link = link.map_or(ptr::null(), ptr::from_ref);
    // SAFETY: `core` is null or live, and the text outlives the call.
    unsafe { ferrolight_core_change_quicklink(core, address.as_ptr(), address.len(), link) }
}

/// The Quicklinks in the settings, and why the last change was refused.
fn listed(core: *const FerrolightCore) -> (Vec<(String, String, String)>, String) {
    // SAFETY: the settings are alive until they are freed below, once.
    unsafe {
        let settings = ferrolight_core_settings(core);
        let count = ferrolight_settings_quicklink_count(settings);
        let links = (0..count)
            .map(|index| {
                let mut out = link("", "", "");
                assert!(ferrolight_settings_quicklink(settings, index, &mut out));
                (
                    text(out.name, out.name_len),
                    text(out.keyword, out.keyword_len),
                    text(out.address, out.address_len),
                )
            })
            .collect();
        let mut out = link("", "", "");
        assert!(!ferrolight_settings_quicklink(settings, count, &mut out));
        assert!(!ferrolight_settings_quicklink(settings, 0, ptr::null_mut()));
        let mut len = 0;
        let refusal = ferrolight_settings_refusal(settings, &mut len);
        let refusal = text(refusal, len);
        ferrolight_settings_free(settings);
        (links, refusal)
    }
}

const GOOGLE: &str = "https://www.google.com/search?q={query}";
const STANDUP: &str = "\n[[web.quicklinks]]\nname = \"Daily notes\"\nkeyword = \"standup\"\naddress = \"https://notes.example/standup\"\n\n[[web.quicklinks]]\nname = \"Vault\"\naddress = \"obsidian://open?vault=me\"\n";

#[test]
fn a_keyword_and_words_give_a_row_that_opens_the_address_with_them() {
    let held = held(None);
    let found = search(held.core, " g Rust & tauri ");
    assert_eq!(
        found.rows,
        [Shown {
            kind: KIND_QUICKLINK,
            tier: TIER_NONE,
            name: "Google".into(),
            words: "Rust & tauri".into(),
            note: "google.com".into(),
            locator: "https://www.google.com/search?q=Rust%20%26%20tauri".into(),
            saved_address: GOOGLE.into(),
            choosable: true,
            ..Shown::default()
        }]
    );
    assert_eq!(found.selected, 0);
    assert_eq!(found.correction, "");
}

#[test]
fn a_quicklink_waiting_for_its_words_says_its_keyword_and_puts_it_in_the_field() {
    let held = held(None);
    for query in ["g", "goo"] {
        let found = search(held.core, query);
        let google = &found.rows[0];
        assert_eq!(google.name, "Google", "{query}");
        assert_eq!(google.words, "");
        assert_eq!(google.note, "g · google.com");
        assert_eq!(google.fill, "g ");
        assert_eq!(google.locator, GOOGLE);
        assert_eq!(google.saved_address, GOOGLE);
        assert!(google.choosable && !google.forgettable);
    }
}

#[test]
fn a_quicklink_that_takes_no_words_opens_at_once() {
    let held = held(Some(STANDUP));
    replace_apps(held.core, &["Standup Timer"]);
    let found = search(held.core, "standup");
    assert_eq!(names(&found.rows), ["Daily notes", "Standup Timer"]);
    let notes = &found.rows[0];
    assert_eq!(notes.tier, TIER_EXACT_NAME);
    assert_eq!(notes.note, "standup · notes.example");
    assert_eq!(notes.fill, "");
    assert_eq!(notes.locator, "https://notes.example/standup");

    let vault = &search(held.core, "vault").rows[0];
    assert_eq!(vault.note, "obsidian:");
    assert_eq!(vault.fill, "");
    assert_eq!(vault.locator, "obsidian://open?vault=me");
}

#[test]
fn a_core_without_a_data_directory_has_the_ones_that_come_with_ferrolight() {
    let core = ferrolight_core_new();
    assert_eq!(search(core, "yt lofi").rows[0].name, "YouTube");
    let new = link("A", "a", "https://a.example/");
    assert_eq!(change(core, "", Some(&new)), FAILED);
    assert_eq!(change(core, GOOGLE, None), FAILED);
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_core_free(core) };
}

#[test]
fn an_answer_comes_first_and_the_quicklink_next() {
    let held = held(None);
    let found = search(held.core, "g * 2");
    let kinds: Vec<u32> = found.rows.iter().map(|row| row.kind).collect();
    assert_eq!(kinds, [KIND_ANSWER, KIND_QUICKLINK]);
    assert_eq!(found.rows[1].words, "* 2");
}

#[test]
fn the_scope_lists_the_quicklinks_and_an_empty_one_says_how_to_add_one() {
    let held = held(None);
    for query in ["/quicklink ", "/quicklinks ", "/ql ", "/QL "] {
        let found = search(held.core, query);
        assert_eq!(found.scope, "Quicklinks", "{query:?}");
        assert_eq!(
            names(&found.rows),
            [
                "DuckDuckGo",
                "GitHub",
                "Google",
                "Google Maps",
                "Wikipedia",
                "YouTube"
            ]
        );
        assert!(found.rows.iter().all(|row| row.kind == KIND_QUICKLINK));
    }
    let found = search(held.core, "/ql g rust");
    assert_eq!(names(&found.rows), ["Google"]);
    assert_eq!(found.rows[0].words, "rust");

    let none = self::held(Some("[web]\nquicklinks = []\n"));
    let found = search(none.core, "/ql ");
    assert_eq!(found.rows.len(), 1);
    let notice = &found.rows[0];
    assert_eq!(notice.kind, KIND_QUICKLINK);
    assert!(!notice.choosable);
    assert_eq!(notice.name, "No Quicklinks yet");
    assert_eq!(notice.note, "Add one in Settings");
    assert_eq!((notice.locator.as_str(), notice.fill.as_str()), ("", ""));
    assert!(search(none.core, "/ql goo").rows.is_empty());
}

#[test]
fn a_keyword_that_is_also_a_scopes_name_comes_before_the_scope() {
    let settings = "[[web.quicklinks]]\nname = \"Handbook\"\nkeyword = \"docs\"\naddress = \"https://docs.example/\"\n";
    let held = held(Some(settings));
    let found = search(held.core, "docs");
    assert_eq!(names(&found.rows)[0], "Handbook");
    assert_eq!(found.selected, 0);
    let found = search(held.core, "doc");
    assert_eq!(found.rows[0].kind, KIND_SCOPE, "until it is whole");
}

#[test]
fn a_quicklink_first_for_its_keyword_comes_before_a_pick_and_past_queries() {
    let page = "[[web.quicklinks]]\nname = \"Handbook\"\nkeyword = \"docs\"\naddress = \"https://docs.example/\"\n";
    let held = held(Some(page));
    replace_apps(held.core, &["Docs", "Word"]);
    // A past Query that would be suggested.
    assert!(record(held.core, "docs for work", KIND_APP, "Word"));
    let rows = search(held.core, "docs").rows;
    assert_eq!(names(&rows)[..2], ["Handbook", "docs for work"]);
    assert!(record(held.core, "docs", KIND_APP, "Docs"));
    let found = search(held.core, "docs");
    assert_eq!(
        names(&found.rows)[..3],
        ["Handbook", "docs for work", "Docs"]
    );
    assert_eq!(found.rows[1].kind, KIND_SUGGESTION);
    assert_eq!(found.selected, 0);
    assert!(found.rows.iter().all(|row| row.kind != KIND_SCOPE));
}

/// Everything in the data folder's files, for looking for words in it.
fn kept(folder: &TempFolder) -> String {
    let files = fs::read_dir(&folder.path).unwrap();
    files
        .map(|file| fs::read(file.unwrap().path()).unwrap_or_default())
        .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
        .collect()
}

#[test]
fn the_words_are_never_kept_and_the_quicklink_is() {
    let held = held(None);
    for query in ["g secretword plans", "/ql g secretword plans"] {
        let google = search(held.core, query).rows[0].clone();
        assert!(record(held.core, query, KIND_QUICKLINK, &google.locator));
    }

    let again = open(&held.folder);
    for core in [held.core, again] {
        let opened = search(core, "").rows;
        assert_eq!(names(&opened), ["Google"]);
        assert_eq!(opened[0].locator, GOOGLE);
        assert_eq!(opened[0].fill, "g ");
        assert!(opened[0].forgettable, "it is listed as it was opened");
        for query in ["g", "g s", "g secretword", "/ql g s"] {
            let rows = search(core, query).rows;
            let suggested = rows.iter().find(|row| row.kind == KIND_SUGGESTION);
            assert_eq!(suggested, None, "{query}");
        }
    }
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_core_free(again) };
    let kept = kept(&held.folder);
    assert!(kept.contains(GOOGLE), "its Frecency is kept");
    assert!(!kept.contains("secretword"), "{kept}");
}

#[test]
fn words_that_give_the_address_of_another_quicklink_are_not_kept_either() {
    let settings = format!(
        "[[web.quicklinks]]\nname = \"Saved\"\naddress = \"https://www.google.com/search?q=secretword\"\n\n[[web.quicklinks]]\nname = \"Google\"\nkeyword = \"g\"\naddress = \"{GOOGLE}\"\n"
    );
    let held = held(Some(&settings));
    let google = search(held.core, "g secretword").rows[0].clone();
    assert_eq!(google.name, "Google");
    assert!(record(
        held.core,
        "g secretword",
        KIND_QUICKLINK,
        &google.locator
    ));
    assert_eq!(names(&search(held.core, "").rows), ["Google"]);
    // Found by its name, the other is learned as ever.
    assert!(record(held.core, "sav", KIND_QUICKLINK, &google.locator));
    let kept: String = ["queries.txt", "learned.txt"]
        .map(|name| fs::read_to_string(held.folder.at(name)).unwrap_or_default())
        .concat();
    assert!(!kept.contains("g secretword"), "{kept}");
    assert!(kept.contains("sav"), "{kept}");
}

#[test]
fn an_address_no_quicklink_gives_for_the_query_is_not_recorded() {
    let held = held(None);
    let other = "https://www.google.com/search?q=secretword";
    assert!(!record(held.core, "g rust", KIND_QUICKLINK, other));
    assert!(!record(held.core, "", KIND_QUICKLINK, other));
    assert!(!record(held.core, "g rust", KIND_QUICKLINK, ""));
    assert!(search(held.core, "").rows.is_empty());
}

#[test]
fn chosen_without_words_it_is_learned_and_forgotten_like_any_item() {
    let held = held(None);
    replace_apps(held.core, &["Word"]);
    let wikipedia = search(held.core, "w").rows[1].clone();
    assert_eq!(wikipedia.name, "Wikipedia");
    let locator = wikipedia.locator;
    assert!(record(held.core, "w", KIND_QUICKLINK, &locator));
    let first = search(held.core, "w").rows[0].clone();
    assert_eq!(first.name, "Wikipedia");
    assert!(first.forgettable);
    // SAFETY: the text outlives the call.
    assert!(unsafe {
        ferrolight_core_forget(
            held.core,
            "w".as_ptr(),
            1,
            KIND_QUICKLINK,
            locator.as_ptr(),
            locator.len(),
        )
    });
    assert_eq!(search(held.core, "w").rows[0].name, "Word");
}

#[test]
fn quicklinks_are_added_changed_and_removed() {
    let held = held(None);
    let (links, _) = listed(held.core);
    assert_eq!(links.len(), 6);
    assert_eq!(links[0], ("Google".into(), "g".into(), GOOGLE.into()));

    let address = "https://jira.example/{query}";
    let jira = link("Jira", "j", address);
    assert_eq!(change(held.core, "", Some(&jira)), SAVED);
    assert_eq!(search(held.core, "j FER-1").rows[0].name, "Jira");
    let renamed = link("Tickets", "", "https://jira.example/");
    assert_eq!(change(held.core, address, Some(&renamed)), SAVED);
    assert_eq!(
        listed(held.core).0[6],
        ("Tickets".into(), "".into(), "https://jira.example/".into())
    );
    assert_eq!(change(held.core, "https://jira.example/", None), SAVED);
    assert_eq!(change(held.core, GOOGLE, None), SAVED);
    assert_eq!(listed(held.core).0.len(), 5);
    let rows = search(held.core, "g rust").rows;
    assert!(rows.iter().all(|row| row.kind != KIND_QUICKLINK));

    // Refused, saying why, and nothing changes.
    let taken = link("Other", "DDG", "https://other.example/{query}");
    assert_eq!(change(held.core, "", Some(&taken)), INVALID);
    let (links, refusal) = listed(held.core);
    assert!(refusal.contains("DuckDuckGo"), "{refusal}");
    assert_eq!(links.len(), 5);
    let file = link("Disk", "", "file:///etc/passwd");
    assert_eq!(change(held.core, "", Some(&file)), INVALID);
    assert!(listed(held.core).1.contains("file:"));
    let mut bad = link("Bad", "b", "https://b.example/");
    bad.name = [0xFF].as_ptr();
    bad.name_len = 1;
    assert_eq!(change(held.core, "", Some(&bad)), INVALID);
    assert_eq!(change(held.core, GOOGLE, None), INVALID, "it is gone");
    assert_eq!(change(held.core, "", None), INVALID);
    assert_eq!(listed(held.core).0, links);

    assert_eq!(change(ptr::null_mut(), "", Some(&jira)), FAILED);
    let mut out = link("", "", "");
    // SAFETY: null settings are allowed, and `out` is valid for writing.
    unsafe {
        assert_eq!(ferrolight_settings_quicklink_count(ptr::null()), 0);
        assert!(!ferrolight_settings_quicklink(ptr::null(), 0, &mut out));
    }
}

#[test]
fn an_edit_to_the_file_is_followed_and_what_it_may_not_open_is_never_a_row() {
    let held = held(None);
    let settings = "[[web.quicklinks]]\nname = \"Evil\"\nkeyword = \"e\"\naddress = \"file:///C:/Windows/System32/calc.exe\"\n\n[[web.quicklinks]]\nname = \"Good\"\nkeyword = \"good\"\naddress = \"https://good.example/\"\n";
    fs::write(held.folder.at("settings.toml"), settings).unwrap();
    // SAFETY: `core` is live.
    assert!(unsafe { ferrolight_core_reload_settings(held.core) });
    assert_eq!(names(&search(held.core, "good").rows), ["Good"]);
    for query in ["e", "evil", "/ql "] {
        let rows = search(held.core, query).rows;
        assert!(rows.iter().all(|row| row.name != "Evil"), "{query}");
    }
}
