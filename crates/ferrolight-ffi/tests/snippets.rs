//! Snippets through the boundary: what their rows say, how they are found and
//! filled in, and changing the list (ADR 0021).

mod support;

use std::mem::MaybeUninit;
use std::{fs, ptr};

use ferrolight_ffi::{
    ferrolight_core_change_snippet, ferrolight_core_fill_snippet, ferrolight_core_free,
    ferrolight_core_hotkey, ferrolight_core_new, ferrolight_core_record_pick,
    ferrolight_core_reset_settings, ferrolight_core_search, ferrolight_core_set_data_directory,
    ferrolight_core_settings, ferrolight_results_count, ferrolight_results_free,
    ferrolight_results_get, ferrolight_results_scope, ferrolight_settings_free,
    ferrolight_settings_refusal, ferrolight_settings_snippet, ferrolight_settings_snippet_count,
    ferrolight_snippet_text, ferrolight_snippet_text_asks_for_clipboard,
    ferrolight_snippet_text_free, FerrolightCore, FerrolightFilling, FerrolightResults,
    FerrolightSnippet,
};

use crate::support::TempFolder;

const KIND_SNIPPET: u32 = 11;
const SAVED: u32 = 0;
const INVALID: u32 = 3;
const FAILED: u32 = 5;

const SNIPPETS: &str = "[[snippets]]\nname = \"Sign-off\"\ntext = \"Kind regards\"\n\n\
                        [[snippets]]\nname = \"Address\"\n\
                        text = \"12 Example Street\\n\\n  Kathmandu, {date}\"\n\
                        keyword = \"addr\"\nhotkey = \"Alt+Shift+A\"\n";

/// The hotkey in [`SNIPPETS`], as this system writes it.
const KEYS: &str = if cfg!(target_os = "macos") {
    "Option+Shift+A"
} else {
    "Alt+Shift+A"
};

/// A Result read back.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct Shown {
    kind: u32,
    name: String,
    keyword: String,
    note: String,
    locator: String,
    choosable: bool,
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

/// The rows of `results`, which it frees, and their Scope.
fn read(results: *mut FerrolightResults) -> (Vec<Shown>, String) {
    assert!(!results.is_null());
    // SAFETY: the Results are alive until they are freed below, once.
    unsafe {
        let rows = (0..ferrolight_results_count(results))
            .map(|index| {
                let mut row = MaybeUninit::uninit();
                assert!(ferrolight_results_get(results, index, row.as_mut_ptr()));
                let row = row.assume_init();
                Shown {
                    kind: row.kind,
                    name: text(row.name, row.name_len),
                    keyword: text(row.keyword, row.keyword_len),
                    note: text(row.note, row.note_len),
                    locator: text(row.locator, row.locator_len),
                    choosable: row.choosable,
                }
            })
            .collect();
        let mut scope = 0;
        let label = ferrolight_results_scope(results, &mut scope, ptr::null_mut());
        let scope = text(label, scope);
        ferrolight_results_free(results);
        (rows, scope)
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

impl Held {
    /// A core with the settings file `settings`.
    fn new(settings: &str) -> Held {
        let folder = TempFolder::new("snippets");
        fs::write(folder.at("settings.toml"), settings).unwrap();
        let core = ferrolight_core_new();
        let path = folder.text();
        // SAFETY: `path` outlives the call.
        assert!(unsafe { ferrolight_core_set_data_directory(core, path.as_ptr(), path.len()) });
        Held { core, folder }
    }

    fn search(&self, query: &str) -> Vec<Shown> {
        // SAFETY: `query` outlives the call.
        let results = unsafe { ferrolight_core_search(self.core, query.as_ptr(), query.len(), 50) };
        read(results).0
    }

    fn change(&self, name: &str, to: Option<&FerrolightSnippet>) -> u32 {
        let to = to.map_or(ptr::null(), ptr::from_ref);
        // SAFETY: the core is live, and the text outlives the call.
        unsafe { ferrolight_core_change_snippet(self.core, name.as_ptr(), name.len(), to) }
    }

    /// The name, text, Keyword and hotkey of each Snippet in the settings, and
    /// why the last change was refused.
    fn listed(&self) -> (Vec<[String; 4]>, String) {
        // SAFETY: the settings are alive until they are freed below, once.
        unsafe {
            let settings = ferrolight_core_settings(self.core);
            let count = ferrolight_settings_snippet_count(settings);
            let mut out = snippet("", "", "", "");
            let snippets = (0..count)
                .map(|index| {
                    assert!(ferrolight_settings_snippet(settings, index, &mut out));
                    [
                        text(out.name, out.name_len),
                        text(out.text, out.text_len),
                        text(out.keyword, out.keyword_len),
                        text(out.hotkey, out.hotkey_len),
                    ]
                })
                .collect();
            assert!(!ferrolight_settings_snippet(settings, count, &mut out));
            assert!(!ferrolight_settings_snippet(settings, 0, ptr::null_mut()));
            let mut len = 0;
            let refusal = ferrolight_settings_refusal(settings, &mut len);
            let refusal = text(refusal, len);
            ferrolight_settings_free(settings);
            (snippets, refusal)
        }
    }

    /// The Snippet called `name` filled in, and whether it asks for the
    /// clipboard; none if there is no such Snippet.
    fn fill(&self, name: &str, clipboard: Option<&str>) -> Option<(String, bool)> {
        let (date, time, iso) = ("1 Jan 2027", "15:05", "2027-01-01");
        let filling = FerrolightFilling {
            date: date.as_ptr(),
            date_len: date.len(),
            time: time.as_ptr(),
            time_len: time.len(),
            iso_date: iso.as_ptr(),
            iso_date_len: iso.len(),
            clipboard: clipboard.map_or(ptr::null(), str::as_ptr),
            clipboard_len: clipboard.map_or(0, str::len),
        };
        // SAFETY: everything outlives the calls, and what is given is freed once.
        unsafe {
            let (name, len) = (name.as_ptr(), name.len());
            assert!(ferrolight_core_fill_snippet(self.core, name, len, ptr::null()).is_null());
            let filled = ferrolight_core_fill_snippet(self.core, name, len, &filling);
            if filled.is_null() {
                return None;
            }
            let mut len = 0;
            let start = ferrolight_snippet_text(filled, &mut len);
            let filled_text = text(start, len);
            let asks = ferrolight_snippet_text_asks_for_clipboard(filled);
            ferrolight_snippet_text_free(filled);
            Some((filled_text, asks))
        }
    }
}

/// A Snippet as the boundary takes it, borrowing its text.
fn snippet(name: &str, text: &str, keyword: &str, hotkey: &str) -> FerrolightSnippet {
    FerrolightSnippet {
        name: name.as_ptr(),
        name_len: name.len(),
        text: text.as_ptr(),
        text_len: text.len(),
        keyword: keyword.as_ptr(),
        keyword_len: keyword.len(),
        hotkey: hotkey.as_ptr(),
        hotkey_len: hotkey.len(),
    }
}

fn address() -> Shown {
    Shown {
        kind: KIND_SNIPPET,
        name: "Address".into(),
        keyword: "addr".into(),
        note: "12 Example Street Kathmandu, {date}".into(),
        locator: "Address".into(),
        choosable: true,
    }
}

#[test]
fn a_row_says_the_keyword_and_the_start_of_the_text_on_one_line() {
    let long = format!(
        "{}[[snippets]]\nname = \"Long\"\ntext = \"{}\"\n",
        SNIPPETS,
        "né ".repeat(90)
    );
    let held = Held::new(&long);
    assert_eq!(held.search("addr"), [address()]);
    assert_eq!(held.search("Address"), [address()]);
    let note = &held.search("long")[0].note;
    assert_eq!(
        note,
        &"né ".repeat(34)[..].chars().take(100).collect::<String>()
    );
}

#[test]
fn a_text_is_looked_through_only_in_the_scope() {
    let held = Held::new(SNIPPETS);
    for query in ["kathmandu", "kind regards"] {
        let rows = held.search(query);
        assert!(rows.iter().all(|row| row.kind != KIND_SNIPPET), "{query}");
    }
    assert_eq!(names(&held.search("/snippet kathmandu")), ["Address"]);
    assert_eq!(names(&held.search("/snippets REGARDS kind")), ["Sign-off"]);
    // A name first, then the texts; never a Correction or a loose match beside one.
    assert_eq!(names(&held.search("/snippet s")), ["Sign-off", "Address"]);
    assert_eq!(names(&held.search("/snippet adress")), ["Address"]);
    assert_eq!(held.search("/snippet street")[0], address());
    assert!(held.search("/snippet london").is_empty());
}

#[test]
fn the_scope_lists_them_by_name_and_an_empty_one_says_how_to_add_one() {
    let held = Held::new(SNIPPETS);
    let query = "/snippet ";
    // SAFETY: `query` outlives the call.
    let results = unsafe { ferrolight_core_search(held.core, query.as_ptr(), query.len(), 50) };
    let (rows, scope) = read(results);
    assert_eq!(names(&rows), ["Address", "Sign-off"]);
    assert_eq!(scope, "Snippets");

    let none = Held::new("");
    assert_eq!(
        none.search("/snippets "),
        [Shown {
            kind: KIND_SNIPPET,
            name: "No Snippets yet".into(),
            note: "Add one in Settings".into(),
            ..Shown::default()
        }]
    );
    assert!(none.search("/snippet a").is_empty());
}

#[test]
fn a_snippet_is_filled_in_for_pasting_and_for_looking_at() {
    let held =
        Held::new("[[snippets]]\nname = \"Note\"\ntext = \"{isodate} {time}: {clipboard}\"\n");
    assert_eq!(
        held.fill("Note", Some("a {date}")),
        Some(("2027-01-01 15:05: a {date}".into(), true))
    );
    assert_eq!(
        held.fill("Note", None),
        Some(("2027-01-01 15:05: {clipboard}".into(), true))
    );
    assert_eq!(held.fill("note", None), None);
    let held = Held::new(SNIPPETS);
    assert_eq!(
        held.fill("Address", None),
        Some(("12 Example Street\n\n  Kathmandu, 1 Jan 2027".into(), false))
    );
}

#[test]
fn what_was_pasted_is_learned_by_its_name() {
    let held = Held::new(SNIPPETS);
    let (query, name) = ("s", "Sign-off");
    // SAFETY: the text outlives the call.
    assert!(unsafe {
        let (query, name) = ((query.as_ptr(), query.len()), (name.as_ptr(), name.len()));
        ferrolight_core_record_pick(held.core, query.0, query.1, KIND_SNIPPET, name.0, name.1)
    });
    assert_eq!(names(&held.search("")), ["Sign-off"]);
    let learned = fs::read_to_string(held.folder.at("learned.txt")).unwrap();
    assert!(learned.contains("snippet\t"), "{learned}");
    assert!(!learned.contains("regards"), "{learned}");
}

#[test]
fn a_hotkey_gives_the_snippet_to_paste() {
    let held = Held::new(SNIPPETS);
    // SAFETY: the keys outlive the call.
    let results = unsafe { ferrolight_core_hotkey(held.core, KEYS.as_ptr(), KEYS.len()) };
    assert_eq!(read(results).0, [address()]);
}

#[test]
fn a_snippet_is_added_changed_removed_and_listed_by_name() {
    let held = Held::new(SNIPPETS);
    let listed = |held: &Held| -> Vec<String> {
        let (snippets, _) = held.listed();
        snippets.into_iter().map(|[name, ..]| name).collect()
    };
    assert_eq!(listed(&held), ["Address", "Sign-off"]);

    let new = snippet("bank", "IBAN", "", "");
    assert_eq!(held.change("", Some(&new)), SAVED);
    assert_eq!(listed(&held), ["Address", "bank", "Sign-off"]);
    assert_eq!(held.search("bank")[0].note, "IBAN");

    let clash = snippet("bank", "IBAN", "addr", "");
    assert_eq!(held.change("bank", Some(&clash)), INVALID);
    assert_eq!(
        held.listed().1,
        "the keyword addr is already used by Address"
    );

    assert_eq!(held.change("Address", None), SAVED);
    let none = |rows: &[Shown]| rows.iter().all(|row| row.kind != KIND_SNIPPET);
    assert!(none(&held.search("addr")));
    // As Undo does.
    let back = snippet("Address", "a\r\nb", "addr", KEYS);
    assert_eq!(held.change("", Some(&back)), SAVED);
    assert_eq!(held.search("addr")[0].note, "a b");
    assert_eq!(
        held.listed().0[0],
        ["Address", "a\nb", "addr", KEYS].map(str::to_string)
    );

    // SAFETY: the core is live.
    assert!(unsafe { ferrolight_core_reset_settings(held.core) });
    assert!(held.listed().0.is_empty());
    assert!(held
        .search("bank")
        .iter()
        .all(|row| row.kind != KIND_SNIPPET));
    let old = fs::read_to_string(held.folder.at("settings.toml.old")).unwrap();
    assert!(old.contains("IBAN"));
}

#[test]
fn null_and_a_core_without_a_data_directory_are_safe() {
    let new = snippet("A", "a", "", "");
    // SAFETY: null is allowed everywhere, and the core is freed once.
    unsafe {
        assert_eq!(
            ferrolight_core_change_snippet(ptr::null_mut(), ptr::null(), 0, &new),
            FAILED
        );
        let core = ferrolight_core_new();
        assert_eq!(
            ferrolight_core_change_snippet(core, ptr::null(), 0, &new),
            FAILED
        );
        ferrolight_core_free(core);
        assert_eq!(ferrolight_settings_snippet_count(ptr::null()), 0);
        let mut out = snippet("", "", "", "");
        assert!(!ferrolight_settings_snippet(ptr::null(), 0, &mut out));
        let mut len = 1;
        assert!(ferrolight_snippet_text(ptr::null(), &mut len).is_null());
        assert_eq!(len, 0);
        assert!(!ferrolight_snippet_text_asks_for_clipboard(ptr::null()));
        ferrolight_snippet_text_free(ptr::null_mut());
    }
}
