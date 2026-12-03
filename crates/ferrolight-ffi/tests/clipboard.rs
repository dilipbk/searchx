//! Clipboard history through the boundary, called with raw pointers and
//! lengths exactly as C would call them: opening the encrypted store with the
//! app's key, recording what was copied, listing it for the clipboard Scope,
//! fetching an entry whole, and managing the history.

mod support;

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, ptr};

use ferrolight_ffi::{
    ferrolight_core_close_clipboard, ferrolight_core_erase_clipboard, ferrolight_core_free,
    ferrolight_core_new, ferrolight_core_open_clipboard, ferrolight_core_record_clipboard,
    ferrolight_core_replace_items, ferrolight_core_search, ferrolight_results_count,
    ferrolight_results_free, ferrolight_results_get, FerrolightCopied, FerrolightCore,
    FerrolightItem, FerrolightResult, FerrolightText,
};

use crate::support::TempFolder;

const KIND_CLIPBOARD: u32 = 4;
const TIER_NONE: u32 = u32::MAX;
const CONTENT_NONE: u32 = 0;
const CONTENT_TEXT: u32 = 1;
const OPEN_CLIPBOARD_OPENED: u32 = 0;
const OPEN_CLIPBOARD_WRONG_KEY: u32 = 1;
const OPEN_CLIPBOARD_DAMAGED: u32 = 2;
const OPEN_CLIPBOARD_FAILED: u32 = 3;
const RECORD_CLIPBOARD_ADDED: u32 = 0;
const RECORD_CLIPBOARD_OFF: u32 = 8;

/// The key the app would keep in the keychain.
const KEY: [u8; 32] = [7; 32];

/// Milliseconds since 1970 by the system clock, as the app passes the time.
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

const MINUTE_MS: i64 = 60 * 1000;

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
    entry_id: i64,
    copied_at_ms: i64,
    source_app: String,
    content_kind: u32,
    pinned: bool,
}

/// Copies `len` bytes at `pointer` out as text.
fn text(pointer: *const u8, len: usize) -> String {
    if len == 0 {
        return String::new();
    }
    // SAFETY: the boundary promises each pointer is valid for its length until
    // what owns it is freed, which it is not yet.
    let bytes = unsafe { std::slice::from_raw_parts(pointer, len) };
    String::from_utf8(bytes.to_vec()).expect("text from the boundary is UTF-8")
}

/// A Result filled with values no Result has, to be written over.
fn unwritten_result() -> FerrolightResult {
    FerrolightResult {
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
        entry_id: -7,
        copied_at_ms: -7,
        source_app: ptr::null(),
        source_app_len: 0,
        content_kind: u32::MAX - 1,
        pinned: true,
    }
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
            let mut result = unwritten_result();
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
                entry_id: result.entry_id,
                copied_at_ms: result.copied_at_ms,
                source_app: text(result.source_app, result.source_app_len),
                content_kind: result.content_kind,
                pinned: result.pinned,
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

/// A clipboard entry as it should cross the boundary.
fn entry(name: &str, id: i64, content_kind: u32, source_app: &str, copied_at_ms: i64) -> Shown {
    Shown {
        name: name.to_string(),
        locator: String::new(),
        kind: KIND_CLIPBOARD,
        tier: TIER_NONE,
        copied: String::new(),
        note: String::new(),
        lead: String::new(),
        entry_id: id,
        copied_at_ms,
        source_app: source_app.to_string(),
        content_kind,
        pinned: false,
    }
}

/// Opens the clipboard history in `folder` with `key`, as C would call it.
fn open_clipboard(core: *mut FerrolightCore, folder: &Path, key: &[u8]) -> u32 {
    let folder = folder.to_str().unwrap();
    // SAFETY: `folder` and `key` outlive the call.
    unsafe {
        ferrolight_core_open_clipboard(core, folder.as_ptr(), folder.len(), key.as_ptr(), key.len())
    }
}

/// Something copied, owning every byte the boundary is handed.
#[derive(Default)]
struct Copy {
    content_kind: u32,
    text: Vec<u8>,
    html: Vec<u8>,
    rtf: Vec<u8>,
    image: Vec<u8>,
    image_format: u32,
    image_width: u32,
    image_height: u32,
    paths: Vec<Vec<u8>>,
    source_app_id: Vec<u8>,
    source_app_name: Vec<u8>,
    copied_at_ms: i64,
    concealed: bool,
    transient: bool,
}

impl Copy {
    /// Plain text, copied from `app` (its name; its identifier is made up from it).
    fn text(text: &str, app: &str, copied_at_ms: i64) -> Self {
        Copy {
            content_kind: CONTENT_TEXT,
            text: text.as_bytes().to_vec(),
            source_app_id: format!("com.example.{}", app.replace(' ', "")).into_bytes(),
            source_app_name: app.as_bytes().to_vec(),
            copied_at_ms,
            ..Copy::default()
        }
    }
}

/// Borrows `bytes` as the pointer and length C passes; null for none.
fn borrowed(bytes: &[u8]) -> (*const u8, usize) {
    if bytes.is_empty() {
        (ptr::null(), 0)
    } else {
        (bytes.as_ptr(), bytes.len())
    }
}

/// Records `copy` as C would call it; returns the code and the id written.
fn record(core: *mut FerrolightCore, copy: &Copy) -> (u32, i64) {
    let paths: Vec<FerrolightText> = copy
        .paths
        .iter()
        .map(|path| FerrolightText {
            text: path.as_ptr(),
            len: path.len(),
        })
        .collect();
    let (text, text_len) = borrowed(&copy.text);
    let (html, html_len) = borrowed(&copy.html);
    let (rtf, rtf_len) = borrowed(&copy.rtf);
    let (image, image_len) = borrowed(&copy.image);
    let (source_app_id, source_app_id_len) = borrowed(&copy.source_app_id);
    let (source_app_name, source_app_name_len) = borrowed(&copy.source_app_name);
    let copied = FerrolightCopied {
        content_kind: copy.content_kind,
        text,
        text_len,
        html,
        html_len,
        rtf,
        rtf_len,
        image,
        image_len,
        image_format: copy.image_format,
        image_width: copy.image_width,
        image_height: copy.image_height,
        paths: if paths.is_empty() {
            ptr::null()
        } else {
            paths.as_ptr()
        },
        path_count: paths.len(),
        source_app_id,
        source_app_id_len,
        source_app_name,
        source_app_name_len,
        copied_at_ms: copy.copied_at_ms,
        concealed: copy.concealed,
        transient: copy.transient,
    };
    let mut id = -7;
    // SAFETY: `copied`, every byte it points at and `id` outlive the call.
    let code = unsafe { ferrolight_core_record_clipboard(core, &copied, &mut id) };
    (code, id)
}

/// Records `copy` and returns the id of the entry it added.
fn added(core: *mut FerrolightCore, copy: &Copy) -> i64 {
    let (code, id) = record(core, copy);
    assert_eq!(
        code, RECORD_CLIPBOARD_ADDED,
        "recording should add an entry"
    );
    assert!(id > 0);
    id
}

fn free(core: *mut FerrolightCore) {
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_core_free(core) };
}

/// A core with the clipboard history open in `folder` with [`KEY`].
fn core_with_history(folder: &TempFolder) -> *mut FerrolightCore {
    let core = ferrolight_core_new();
    assert_eq!(
        open_clipboard(core, &folder.path, &KEY),
        OPEN_CLIPBOARD_OPENED
    );
    core
}

#[test]
fn a_copied_text_is_listed_by_the_clipboard_scope() {
    let folder = TempFolder::new("clip-listed");
    let core = core_with_history(&folder);
    let copied_at = now_ms() - 5 * MINUTE_MS;

    let id = added(
        core,
        &Copy::text("Meet at the north entrance", "Mail", copied_at),
    );

    assert_eq!(
        search(core, "/clipboard"),
        [entry(
            "Meet at the north entrance",
            id,
            CONTENT_TEXT,
            "Mail",
            copied_at
        )]
    );
    assert!(fs::read_dir(&folder.path).unwrap().next().is_some());
    free(core);
}

/// The names of the Results for `query`, with their Kind codes.
fn names(core: *const FerrolightCore, query: &str) -> Vec<(String, u32)> {
    search(core, query)
        .into_iter()
        .map(|shown| (shown.name, shown.kind))
        .collect()
}

#[test]
fn the_clipboard_scope_is_chosen_by_its_name_or_an_alias_in_any_case() {
    let folder = TempFolder::new("clip-names");
    let core = core_with_history(&folder);
    added(core, &Copy::text("tracking number", "Mail", now_ms()));
    let listed = vec![("tracking number".to_string(), KIND_CLIPBOARD)];

    for query in [
        "/clipboard",
        "/clip",
        "/cb",
        "/CLIP",
        "/Clipboard",
        "  /cb  ",
    ] {
        assert_eq!(names(core, query), listed, "{query:?}");
    }
    free(core);
}

#[test]
fn a_beginning_only_the_clipboard_scopes_names_start_with_chooses_it() {
    let folder = TempFolder::new("clip-prefix");
    let core = core_with_history(&folder);
    added(core, &Copy::text("tracking number", "Mail", now_ms()));
    let listed = vec![("tracking number".to_string(), KIND_CLIPBOARD)];

    for query in ["/c", "/cl", "/cli", "/clipb", "/clipboar", "/C", "/CL"] {
        assert_eq!(names(core, query), listed, "{query:?}");
    }
    free(core);
}

#[test]
fn letters_that_appear_in_order_in_the_clipboard_scopes_name_choose_it() {
    let folder = TempFolder::new("clip-loose");
    let core = core_with_history(&folder);
    added(core, &Copy::text("tracking number", "Mail", now_ms()));
    let listed = vec![("tracking number".to_string(), KIND_CLIPBOARD)];

    for query in ["/clpbrd", "/cpbd", "/CLPBRD", "/lbd"] {
        assert_eq!(names(core, query), listed, "{query:?}");
    }
    free(core);
}

#[test]
fn the_words_after_the_first_space_filter_within_the_clipboard_scope() {
    let folder = TempFolder::new("clip-words");
    let core = core_with_history(&folder);
    let now = now_ms();
    added(core, &Copy::text("invoice 2291 for March", "Mail", now - 3));
    added(core, &Copy::text("lunch at noon", "Messages", now - 2));
    added(core, &Copy::text("Invoice 2304, paid", "Safari", now - 1));

    assert_eq!(
        names(core, "/c invoice"),
        [
            ("Invoice 2304, paid".to_string(), KIND_CLIPBOARD),
            ("invoice 2291 for March".to_string(), KIND_CLIPBOARD),
        ]
    );
    assert_eq!(
        names(core, "/clipboard   invoice   march"),
        [("invoice 2291 for March".to_string(), KIND_CLIPBOARD)]
    );
    // The source app's name is searched too.
    assert_eq!(
        names(core, "/cb messages"),
        [("lunch at noon".to_string(), KIND_CLIPBOARD)]
    );
    assert_eq!(names(core, "/clpbrd zebra"), []);
    free(core);
}

/// Gives the core the apps named `names`, as the app does.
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
    // SAFETY: `items` and the names it points at outlive the call.
    assert!(unsafe { ferrolight_core_replace_items(core, 0, items.as_ptr(), items.len()) });
}

#[test]
fn a_slash_that_fits_no_scope_starts_an_ordinary_query() {
    let folder = TempFolder::new("clip-ordinary");
    let core = core_with_history(&folder);
    added(core, &Copy::text("usr local bin", "Terminal", now_ms()));
    let apps = ["Xcode", "Local Server", "Clipboard Viewer"];
    replace_apps(core, &apps);
    let without_history = ferrolight_core_new();
    replace_apps(without_history, &apps);

    for query in [
        "/x",
        "/usr/local",
        "/usr/local bin",
        "/",
        "/ clip",
        "/clipboards",
        "/clip/notes",
        "clip",
        "clipboard",
        "x /clip",
        "10/2",
    ] {
        let found = search(core, query);
        assert!(
            found.iter().all(|shown| shown.kind != KIND_CLIPBOARD),
            "{query:?} listed the clipboard history: {found:?}"
        );
        assert_eq!(found, search(without_history, query), "{query:?}");
    }
    assert_eq!(
        names(core, "clipboard"),
        [("Clipboard Viewer".to_string(), 0)]
    );
    free(core);
    free(without_history);
}

/// A notice the clipboard Scope shows instead of entries, as it should cross
/// the boundary: a clipboard Result with no entry, its hint as its note.
fn notice(name: &str, hint: &str) -> Shown {
    Shown {
        name: name.to_string(),
        locator: String::new(),
        kind: KIND_CLIPBOARD,
        tier: TIER_NONE,
        copied: String::new(),
        note: hint.to_string(),
        lead: String::new(),
        entry_id: 0,
        copied_at_ms: 0,
        source_app: String::new(),
        content_kind: CONTENT_NONE,
        pinned: false,
    }
}

fn history_is_off() -> Shown {
    notice(
        "Clipboard history is off",
        "Turn it on from the Ferrolight menu in the menu bar",
    )
}

fn nothing_copied_yet() -> Shown {
    notice(
        "Nothing copied yet",
        "What you copy in any app is listed here",
    )
}

#[test]
fn the_clipboard_scope_says_the_history_is_off_while_none_is_open() {
    let core = ferrolight_core_new();

    for query in ["/clipboard", "/c", "/clip invoice"] {
        assert_eq!(search(core, query), [history_is_off()], "{query:?}");
    }
    free(core);
}

#[test]
fn the_clipboard_scope_says_nothing_is_copied_yet_while_the_history_is_empty() {
    let folder = TempFolder::new("clip-empty");
    let core = core_with_history(&folder);

    for query in ["/clipboard", "/cb invoice"] {
        assert_eq!(search(core, query), [nothing_copied_yet()], "{query:?}");
    }
    added(core, &Copy::text("now there is one", "Notes", now_ms()));
    assert_eq!(search(core, "/cb invoice"), []);
    free(core);
}

fn erase_clipboard(core: *mut FerrolightCore, folder: &Path) -> bool {
    let folder = folder.to_str().unwrap();
    // SAFETY: `folder` outlives the call.
    unsafe { ferrolight_core_erase_clipboard(core, folder.as_ptr(), folder.len()) }
}

fn close_clipboard(core: *mut FerrolightCore) -> bool {
    // SAFETY: `core` is null or alive.
    unsafe { ferrolight_core_close_clipboard(core) }
}

/// The names of the clipboard entries `/clipboard` lists, without notices.
fn listed(core: *const FerrolightCore) -> Vec<String> {
    search(core, "/clipboard")
        .into_iter()
        .filter(|shown| shown.entry_id != 0)
        .map(|shown| shown.name)
        .collect()
}

#[test]
fn a_history_made_with_another_key_is_refused_and_left_alone_until_it_is_erased() {
    let folder = TempFolder::new("clip-other-key");
    let first = core_with_history(&folder);
    added(
        first,
        &Copy::text("kept with the first key", "Notes", now_ms()),
    );
    free(first);
    let core = ferrolight_core_new();

    assert_eq!(
        open_clipboard(core, &folder.path, &[9; 32]),
        OPEN_CLIPBOARD_WRONG_KEY
    );

    assert_eq!(search(core, "/clipboard"), [history_is_off()]);
    assert_eq!(
        record(core, &Copy::text("not kept", "Notes", now_ms())).0,
        RECORD_CLIPBOARD_OFF
    );
    assert_eq!(
        open_clipboard(core, &folder.path, &KEY),
        OPEN_CLIPBOARD_OPENED
    );
    assert_eq!(listed(core), ["kept with the first key"]);

    assert!(erase_clipboard(core, &folder.path));
    assert_eq!(search(core, "/clipboard"), [history_is_off()]);
    assert_eq!(
        open_clipboard(core, &folder.path, &[9; 32]),
        OPEN_CLIPBOARD_OPENED
    );
    assert_eq!(search(core, "/clipboard"), [nothing_copied_yet()]);
    free(core);
}

#[test]
fn a_damaged_history_is_reported_and_erasing_it_starts_over() {
    let folder = TempFolder::new("clip-damaged");
    let first = core_with_history(&folder);
    added(first, &Copy::text("soon damaged", "Notes", now_ms()));
    free(first);
    for file in fs::read_dir(&folder.path).unwrap() {
        fs::write(file.unwrap().path(), b"this is not a clipboard history").unwrap();
    }
    let core = ferrolight_core_new();

    assert_eq!(
        open_clipboard(core, &folder.path, &KEY),
        OPEN_CLIPBOARD_DAMAGED
    );

    assert!(erase_clipboard(core, &folder.path));
    assert_eq!(
        open_clipboard(core, &folder.path, &KEY),
        OPEN_CLIPBOARD_OPENED
    );
    assert_eq!(search(core, "/clipboard"), [nothing_copied_yet()]);
    free(core);
}

#[test]
fn opening_fails_without_a_32_byte_key_or_a_usable_data_directory() {
    let folder = TempFolder::new("clip-open-fails");
    let plain_file = folder.file("plain.txt");
    let mut not_utf8 = folder.text().as_bytes().to_vec();
    not_utf8.extend_from_slice(b"/\xFF");
    let core = ferrolight_core_new();

    for key in [&[7; 31][..], &[7; 33][..], &[][..]] {
        assert_eq!(
            open_clipboard(core, &folder.path, key),
            OPEN_CLIPBOARD_FAILED,
            "a key of {} bytes",
            key.len()
        );
    }
    let open_at = |directory: &[u8]| {
        // SAFETY: `directory` and the key outlive the call.
        unsafe {
            ferrolight_core_open_clipboard(
                core,
                directory.as_ptr(),
                directory.len(),
                KEY.as_ptr(),
                KEY.len(),
            )
        }
    };
    let inside_a_file = format!("{plain_file}/history");
    for directory in [
        &b""[..],
        &not_utf8,
        plain_file.as_bytes(),
        inside_a_file.as_bytes(),
    ] {
        assert_eq!(
            open_at(directory),
            OPEN_CLIPBOARD_FAILED,
            "{}",
            String::from_utf8_lossy(directory)
        );
    }
    // SAFETY: a null key and a null core are documented arguments.
    unsafe {
        let folder = folder.text();
        assert_eq!(
            ferrolight_core_open_clipboard(core, folder.as_ptr(), folder.len(), ptr::null(), 32),
            OPEN_CLIPBOARD_FAILED
        );
        assert_eq!(
            ferrolight_core_open_clipboard(
                ptr::null_mut(),
                folder.as_ptr(),
                folder.len(),
                KEY.as_ptr(),
                KEY.len()
            ),
            OPEN_CLIPBOARD_FAILED
        );
    }
    assert_eq!(search(core, "/clipboard"), [history_is_off()]);
    free(core);
}

#[test]
fn closing_the_history_turns_it_off_and_keeps_what_it_holds() {
    let folder = TempFolder::new("clip-closed");
    let core = core_with_history(&folder);
    added(core, &Copy::text("kept while off", "Notes", now_ms()));

    assert!(close_clipboard(core));

    assert_eq!(search(core, "/clipboard"), [history_is_off()]);
    assert_eq!(
        record(core, &Copy::text("not kept", "Notes", now_ms())).0,
        RECORD_CLIPBOARD_OFF
    );
    assert!(close_clipboard(core), "closing twice is harmless");
    assert_eq!(
        open_clipboard(core, &folder.path, &KEY),
        OPEN_CLIPBOARD_OPENED
    );
    assert_eq!(listed(core), ["kept while off"]);
    assert!(!close_clipboard(ptr::null_mut()));
    free(core);
}

#[test]
fn erasing_closes_the_history_and_leaves_other_files_in_the_folder_alone() {
    let folder = TempFolder::new("clip-erased");
    let settings = folder.file("settings.toml");
    fs::write(&settings, b"retention_days = 30\n").unwrap();
    let core = core_with_history(&folder);
    added(core, &Copy::text("before erasing", "Notes", now_ms()));

    assert!(erase_clipboard(core, &folder.path));

    assert_eq!(search(core, "/clipboard"), [history_is_off()]);
    let left: Vec<_> = fs::read_dir(&folder.path)
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    assert_eq!(left, [Path::new(&settings)]);
    assert!(erase_clipboard(core, &folder.path), "nothing left to erase");
    assert!(!erase_clipboard(ptr::null_mut(), &folder.path));
    // SAFETY: an empty data directory is a documented argument.
    assert!(!unsafe { ferrolight_core_erase_clipboard(core, ptr::null(), 0) });
    assert_eq!(
        open_clipboard(core, &folder.path, &KEY),
        OPEN_CLIPBOARD_OPENED
    );
    assert_eq!(search(core, "/clipboard"), [nothing_copied_yet()]);
    free(core);
}
