//! Clipboard history through the boundary, called with raw pointers and
//! lengths exactly as C would call them: opening the encrypted store with the
//! app's key, recording what was copied, listing it for the clipboard Scope,
//! fetching an entry whole, and managing the history.

mod support;

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use std::{fs, ptr, thread};

use ferrolight_ffi::{
    ferrolight_clipboard_entry_free, ferrolight_clipboard_entry_read,
    ferrolight_core_clear_clipboard, ferrolight_core_clear_clipboard_everything,
    ferrolight_core_clipboard_entry, ferrolight_core_clipboard_paused,
    ferrolight_core_close_clipboard, ferrolight_core_delete_clipboard_entry,
    ferrolight_core_erase_clipboard, ferrolight_core_forget_deleted_clipboard_entries,
    ferrolight_core_free, ferrolight_core_new, ferrolight_core_open_clipboard,
    ferrolight_core_pin_clipboard_entry, ferrolight_core_record_clipboard,
    ferrolight_core_replace_items, ferrolight_core_search, ferrolight_core_set_clipboard_paused,
    ferrolight_core_set_clipboard_retention, ferrolight_core_undo_delete_clipboard_entry,
    ferrolight_results_count, ferrolight_results_free, ferrolight_results_get, FerrolightCopied,
    FerrolightCore, FerrolightItem, FerrolightResult, FerrolightText,
};

use crate::support::TempFolder;

const KIND_CLIPBOARD: u32 = 4;
const KIND_SCOPE: u32 = 9;
const TIER_NONE: u32 = u32::MAX;
const CONTENT_NONE: u32 = 0;
const CONTENT_TEXT: u32 = 1;
const CONTENT_RICH_TEXT: u32 = 2;
const CONTENT_IMAGE: u32 = 3;
const CONTENT_FILES: u32 = 4;

const ENTRY_NONE: u32 = 0;
const ENTRY_TEXT: u32 = 1;
const ENTRY_LINK: u32 = 2;
const ENTRY_EMAIL: u32 = 3;
const ENTRY_COLOUR: u32 = 4;
const ENTRY_CODE: u32 = 5;
const ENTRY_IMAGE: u32 = 6;
const ENTRY_VIDEO: u32 = 7;
const ENTRY_FILE: u32 = 13;
const IMAGE_PNG: u32 = 1;
const OPEN_CLIPBOARD_OPENED: u32 = 0;
const OPEN_CLIPBOARD_WRONG_KEY: u32 = 1;
const OPEN_CLIPBOARD_DAMAGED: u32 = 2;
const OPEN_CLIPBOARD_FAILED: u32 = 3;
const RECORD_CLIPBOARD_ADDED: u32 = 0;
const RECORD_CLIPBOARD_MOVED_TO_TOP: u32 = 1;
const RECORD_CLIPBOARD_CONCEALED: u32 = 2;
const RECORD_CLIPBOARD_TRANSIENT: u32 = 3;
const RECORD_CLIPBOARD_PAUSED: u32 = 4;
const RECORD_CLIPBOARD_EMPTY: u32 = 5;
const RECORD_CLIPBOARD_TOO_LARGE: u32 = 6;
const RECORD_CLIPBOARD_OFF: u32 = 8;
const RECORD_CLIPBOARD_FAILED: u32 = 9;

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
    entry_type: u32,
    colour: u32,
    has_picture: bool,
    pinned: bool,
    choosable: bool,
    may_show_in_field: bool,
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
        words: ptr::null(),
        words_len: 0,
        fill: ptr::null(),
        fill_len: 0,
        entry_id: -7,
        copied_at_ms: -7,
        source_app: ptr::null(),
        source_app_len: 0,
        content_kind: u32::MAX - 1,
        entry_type: u32::MAX - 1,
        colour: u32::MAX - 1,
        has_picture: true,
        pinned: true,
        forgettable: true,
        choosable: false,
        may_show_in_field: true,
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
                entry_type: result.entry_type,
                colour: result.colour,
                has_picture: result.has_picture,
                pinned: result.pinned,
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

/// A clipboard entry as it should cross the boundary: plain words, an image, or
/// files of several types.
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
        entry_type: match content_kind {
            CONTENT_IMAGE => ENTRY_IMAGE,
            CONTENT_FILES => ENTRY_FILE,
            _ => ENTRY_TEXT,
        },
        colour: 0,
        has_picture: content_kind == CONTENT_IMAGE,
        pinned: false,
        choosable: true,
        may_show_in_field: false,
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
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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
    /// Nothing yet, copied from `app` (its name; its identifier is made up from it).
    fn from_app(app: &str, copied_at_ms: i64) -> Self {
        Copy {
            source_app_id: format!("com.example.{}", app.replace(' ', "")).into_bytes(),
            source_app_name: app.as_bytes().to_vec(),
            copied_at_ms,
            ..Copy::default()
        }
    }

    /// Plain text, copied from `app`.
    fn text(text: &str, app: &str, copied_at_ms: i64) -> Self {
        Copy {
            content_kind: CONTENT_TEXT,
            text: text.as_bytes().to_vec(),
            ..Copy::from_app(app, copied_at_ms)
        }
    }

    /// Rich text with its plain, HTML and RTF forms, copied from `app`.
    fn rich_text(plain: &str, html: &str, rtf: &str, app: &str, copied_at_ms: i64) -> Self {
        Copy {
            content_kind: CONTENT_RICH_TEXT,
            text: plain.as_bytes().to_vec(),
            html: html.as_bytes().to_vec(),
            rtf: rtf.as_bytes().to_vec(),
            ..Copy::from_app(app, copied_at_ms)
        }
    }

    /// A PNG image of `width` by `height` pixels, copied from `app`.
    fn image(bytes: &[u8], width: u32, height: u32, app: &str, copied_at_ms: i64) -> Self {
        Copy {
            content_kind: CONTENT_IMAGE,
            image: bytes.to_vec(),
            image_format: IMAGE_PNG,
            image_width: width,
            image_height: height,
            ..Copy::from_app(app, copied_at_ms)
        }
    }

    /// Files and folders by their paths, copied from `app`.
    fn files(paths: &[&str], app: &str, copied_at_ms: i64) -> Self {
        Copy {
            content_kind: CONTENT_FILES,
            paths: paths.iter().map(|path| path.as_bytes().to_vec()).collect(),
            ..Copy::from_app(app, copied_at_ms)
        }
    }

    /// The same, marked as concealed.
    fn concealed(self) -> Self {
        Copy {
            concealed: true,
            ..self
        }
    }

    /// The same, marked as transient.
    fn transient(self) -> Self {
        Copy {
            transient: true,
            ..self
        }
    }
}

/// Copies `len` bytes at `pointer` out; empty for null.
fn copied_bytes(pointer: *const u8, len: usize) -> Vec<u8> {
    if pointer.is_null() || len == 0 {
        return Vec::new();
    }
    // SAFETY: the boundary promises each pointer is valid for its length until
    // the entry is freed, which it is not yet.
    unsafe { std::slice::from_raw_parts(pointer, len) }.to_vec()
}

/// Entry `id` as the boundary gives it back whole, copied out; `None` if it
/// gives nothing back.
fn entry_content(core: *const FerrolightCore, id: i64) -> Option<Copy> {
    // SAFETY: `core` is null or alive.
    let entry = unsafe { ferrolight_core_clipboard_entry(core, id) };
    if entry.is_null() {
        return None;
    }
    let mut read = FerrolightCopied {
        content_kind: u32::MAX,
        text: ptr::null(),
        text_len: 0,
        html: ptr::null(),
        html_len: 0,
        rtf: ptr::null(),
        rtf_len: 0,
        image: ptr::null(),
        image_len: 0,
        image_format: u32::MAX,
        image_width: u32::MAX,
        image_height: u32::MAX,
        paths: ptr::null(),
        path_count: usize::MAX,
        source_app_id: ptr::null(),
        source_app_id_len: 0,
        source_app_name: ptr::null(),
        source_app_name_len: 0,
        copied_at_ms: -7,
        concealed: true,
        transient: true,
    };
    // SAFETY: `entry` is alive and `read` is a valid place to write one copy.
    assert!(unsafe { ferrolight_clipboard_entry_read(entry, &mut read) });
    let paths = if read.path_count == 0 {
        Vec::new()
    } else {
        // SAFETY: the boundary promises `paths` is valid for `path_count` texts
        // until the entry is freed.
        unsafe { std::slice::from_raw_parts(read.paths, read.path_count) }
            .iter()
            .map(|path| copied_bytes(path.text, path.len))
            .collect()
    };
    let content = Copy {
        content_kind: read.content_kind,
        text: copied_bytes(read.text, read.text_len),
        html: copied_bytes(read.html, read.html_len),
        rtf: copied_bytes(read.rtf, read.rtf_len),
        image: copied_bytes(read.image, read.image_len),
        image_format: read.image_format,
        image_width: read.image_width,
        image_height: read.image_height,
        paths,
        source_app_id: copied_bytes(read.source_app_id, read.source_app_id_len),
        source_app_name: copied_bytes(read.source_app_name, read.source_app_name_len),
        copied_at_ms: read.copied_at_ms,
        concealed: read.concealed,
        transient: read.transient,
    };
    // SAFETY: freed once, and not used again.
    unsafe { ferrolight_clipboard_entry_free(entry) };
    Some(content)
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
        search(core, "/clipboard "),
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
        "/clipboard ",
        "/clip ",
        "/cb ",
        "/CLIP ",
        "/Clipboard ",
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

    for query in [
        "/c ",
        "/cl ",
        "/cli ",
        "/clipb ",
        "/clipboar ",
        "/C ",
        "/CL ",
    ] {
        assert_eq!(names(core, query), listed, "{query:?}");
    }
    free(core);
}

#[test]
fn nothing_copied_is_listed_until_the_clipboard_scope_is_entered() {
    let folder = TempFolder::new("clip-offered");
    let core = core_with_history(&folder);
    added(
        core,
        &Copy::text("clip of a tracking number", "Mail", now_ms()),
    );

    for query in [
        "/c",
        "/clip",
        "/clipboard",
        "/clpbrd",
        "/clpbrd tracking",
        "clip",
        "clipboard",
    ] {
        assert_eq!(
            names(core, query)[0],
            ("Clipboard history".to_string(), KIND_SCOPE),
            "{query:?}"
        );
        assert!(
            names(core, query)
                .iter()
                .all(|(_, kind)| *kind != KIND_CLIPBOARD),
            "{query:?}"
        );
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
    assert_eq!(names(core, "/cb zebra"), []);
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
        [
            ("Clipboard history".to_string(), KIND_SCOPE),
            ("Clipboard Viewer".to_string(), 0)
        ]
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
        entry_type: ENTRY_NONE,
        colour: 0,
        has_picture: false,
        pinned: false,
        choosable: false,
        may_show_in_field: false,
    }
}

/// Where the history is turned on and resumed: the menu-bar menu on a Mac,
/// the notification area's icon elsewhere.
const WHERE_IT_IS_TURNED_ON: &str = if cfg!(target_os = "macos") {
    "Turn it on from the Ferrolight menu in the menu bar"
} else {
    "Turn it on from Ferrolight's icon in the notification area"
};
const WHERE_IT_IS_RESUMED: &str = if cfg!(target_os = "macos") {
    "Clipboard history is paused; resume it from the Ferrolight menu"
} else {
    "Clipboard history is paused; resume it from Ferrolight's icon in the notification area"
};

fn history_is_off() -> Shown {
    notice("Clipboard history is off", WHERE_IT_IS_TURNED_ON)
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

    for query in ["/clipboard ", "/c ", "/clip invoice"] {
        assert_eq!(search(core, query), [history_is_off()], "{query:?}");
    }
    free(core);
}

#[test]
fn the_clipboard_scope_says_nothing_is_copied_yet_while_the_history_is_empty() {
    let folder = TempFolder::new("clip-empty");
    let core = core_with_history(&folder);

    for query in ["/clipboard ", "/cb invoice"] {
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
    search(core, "/clipboard ")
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

    assert_eq!(search(core, "/clipboard "), [history_is_off()]);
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
    assert_eq!(search(core, "/clipboard "), [history_is_off()]);
    assert_eq!(
        open_clipboard(core, &folder.path, &[9; 32]),
        OPEN_CLIPBOARD_OPENED
    );
    assert_eq!(search(core, "/clipboard "), [nothing_copied_yet()]);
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
    assert_eq!(search(core, "/clipboard "), [nothing_copied_yet()]);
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
    assert_eq!(search(core, "/clipboard "), [history_is_off()]);
    free(core);
}

#[test]
fn closing_the_history_turns_it_off_and_keeps_what_it_holds() {
    let folder = TempFolder::new("clip-closed");
    let core = core_with_history(&folder);
    added(core, &Copy::text("kept while off", "Notes", now_ms()));

    assert!(close_clipboard(core));

    assert_eq!(search(core, "/clipboard "), [history_is_off()]);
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

    assert_eq!(search(core, "/clipboard "), [history_is_off()]);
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
    assert_eq!(search(core, "/clipboard "), [nothing_copied_yet()]);
    free(core);
}

/// The start of a PNG file, enough to be kept as one.
const PNG_BYTES: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR some image bytes";

#[test]
fn each_kind_of_content_is_listed_and_given_back_whole() {
    let folder = TempFolder::new("clip-kinds");
    let core = core_with_history(&folder);
    let now = now_ms();
    let text = Copy::text("Meet at the north entrance", "Mail", now - 4000);
    let rich = Copy::rich_text(
        "Quarterly summary",
        "<b>Quarterly</b> summary",
        "{\\rtf1 {\\b Quarterly} summary}",
        "Pages",
        now - 3000,
    );
    let image = Copy::image(PNG_BYTES, 640, 480, "Preview", now - 2000);
    let files = Copy::files(
        &[
            "/Users/ana/Documents/report.pdf",
            "/Users/ana/Pictures/Café",
        ],
        "Finder",
        now - 1000,
    );
    let ids: Vec<i64> = [&text, &rich, &image, &files]
        .iter()
        .map(|copy| added(core, copy))
        .collect();

    assert_eq!(
        search(core, "/clipboard "),
        [
            entry(
                "report.pdf, Café",
                ids[3],
                CONTENT_FILES,
                "Finder",
                now - 1000
            ),
            entry(
                "Image 640 × 480",
                ids[2],
                CONTENT_IMAGE,
                "Preview",
                now - 2000
            ),
            entry(
                "Quarterly summary",
                ids[1],
                CONTENT_RICH_TEXT,
                "Pages",
                now - 3000
            ),
            entry(
                "Meet at the north entrance",
                ids[0],
                CONTENT_TEXT,
                "Mail",
                now - 4000
            ),
        ]
    );
    for (id, copy) in ids.iter().zip([&text, &rich, &image, &files]) {
        assert_eq!(entry_content(core, *id).as_ref(), Some(copy));
    }
    free(core);
}

#[test]
fn each_entry_says_what_it_is_to_a_person() {
    let folder = TempFolder::new("clip-types");
    let core = core_with_history(&folder);
    let now = now_ms();
    for (text, entry_type, colour) in [
        ("https://example.com/a.jpg", ENTRY_LINK, 0),
        ("ana@example.com", ENTRY_EMAIL, 0),
        ("#F5A524", ENTRY_COLOUR, 0xF5A524FF),
        ("let total = sum();", ENTRY_CODE, 0),
        ("Hello", ENTRY_TEXT, 0),
    ] {
        added(core, &Copy::text(text, "Mail", now));
        let shown = &search(core, "/clipboard ")[0];
        assert_eq!(
            (shown.entry_type, shown.colour, shown.has_picture),
            (entry_type, colour, false),
            "{text}"
        );
    }
    for (path, entry_type, has_picture) in [
        ("/a/b.mp4", ENTRY_VIDEO, false),
        ("/a/b.jpg", ENTRY_IMAGE, true),
    ] {
        added(core, &Copy::files(&[path], "Finder", now));
        let shown = &search(core, "/clipboard ")[0];
        assert_eq!(
            (shown.entry_type, shown.has_picture),
            (entry_type, has_picture),
            "{path}"
        );
    }
    free(core);
}

#[test]
fn an_image_of_unknown_size_and_blank_text_are_named_by_what_they_are() {
    let folder = TempFolder::new("clip-names-of-kinds");
    let core = core_with_history(&folder);
    let now = now_ms();
    added(core, &Copy::image(PNG_BYTES, 0, 0, "Preview", now - 2));
    added(core, &Copy::text(" \n\t ", "Notes", now - 1));

    assert_eq!(
        names(core, "/clipboard "),
        [
            ("Blank text".to_string(), KIND_CLIPBOARD),
            ("Image".to_string(), KIND_CLIPBOARD)
        ]
    );
    free(core);
}

#[test]
fn copying_the_same_content_again_moves_its_entry_to_the_top_with_the_new_time() {
    let folder = TempFolder::new("clip-again");
    let core = core_with_history(&folder);
    let now = now_ms();
    let first = added(core, &Copy::text("copied twice", "Notes", now - 3000));
    added(core, &Copy::text("copied once", "Notes", now - 2000));

    let again = record(core, &Copy::text("copied twice", "Safari", now - 1000));

    assert_eq!(again, (RECORD_CLIPBOARD_MOVED_TO_TOP, first));
    let shown = search(core, "/clipboard ");
    assert_eq!(
        shown.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(),
        ["copied twice", "copied once"]
    );
    assert_eq!(shown[0].copied_at_ms, now - 1000);
    free(core);
}

#[test]
fn concealed_and_transient_copies_are_never_kept_and_need_no_content() {
    let folder = TempFolder::new("clip-refused");
    let core = core_with_history(&folder);
    let now = now_ms();

    for (copy, refused) in [
        (
            Copy::from_app("Passwords", now).concealed(),
            RECORD_CLIPBOARD_CONCEALED,
        ),
        (
            Copy::from_app("Authenticator", now).transient(),
            RECORD_CLIPBOARD_TRANSIENT,
        ),
        (
            Copy::text("hunter2", "Passwords", now).concealed(),
            RECORD_CLIPBOARD_CONCEALED,
        ),
        (
            Copy::text("481 516", "Authenticator", now).transient(),
            RECORD_CLIPBOARD_TRANSIENT,
        ),
        (Copy::text("", "Notes", now), RECORD_CLIPBOARD_EMPTY),
        (Copy::files(&[], "Finder", now), RECORD_CLIPBOARD_EMPTY),
        (
            Copy::text(&"x".repeat(1024 * 1024 + 1), "Notes", now),
            RECORD_CLIPBOARD_TOO_LARGE,
        ),
    ] {
        assert_eq!(record(core, &copy), (refused, -7));
    }
    assert_eq!(search(core, "/clipboard "), [nothing_copied_yet()]);
    free(core);
}

#[test]
fn what_cannot_be_read_as_a_copy_is_not_recorded() {
    let folder = TempFolder::new("clip-unreadable");
    let core = core_with_history(&folder);
    let now = now_ms();
    let unknown_content = Copy {
        content_kind: 99,
        ..Copy::text("text", "Notes", now)
    };
    let no_content = Copy::from_app("Notes", now);
    let unknown_format = Copy {
        image_format: 99,
        ..Copy::image(PNG_BYTES, 1, 1, "Preview", now)
    };
    let mut path_not_utf8 = Copy::files(&["/Users/ana/ok.txt"], "Finder", now);
    path_not_utf8.paths.push(b"/Users/ana/\xFF.txt".to_vec());

    for copy in [unknown_content, no_content, unknown_format, path_not_utf8] {
        assert_eq!(record(core, &copy), (RECORD_CLIPBOARD_FAILED, -7));
    }
    let copied = FerrolightCopied {
        paths: ptr::null(),
        path_count: 2,
        ..zeroed_copy(CONTENT_FILES)
    };
    // SAFETY: a null list of paths with a count, a null copy and a null core
    // are documented arguments.
    unsafe {
        assert_eq!(
            ferrolight_core_record_clipboard(core, &copied, ptr::null_mut()),
            RECORD_CLIPBOARD_FAILED
        );
        assert_eq!(
            ferrolight_core_record_clipboard(core, ptr::null(), ptr::null_mut()),
            RECORD_CLIPBOARD_FAILED
        );
        let text = zeroed_copy(CONTENT_TEXT);
        assert_eq!(
            ferrolight_core_record_clipboard(ptr::null_mut(), &text, ptr::null_mut()),
            RECORD_CLIPBOARD_FAILED
        );
    }
    assert_eq!(search(core, "/clipboard "), [nothing_copied_yet()]);
    free(core);
}

/// A copy of `content_kind` with every pointer null and every number zero.
fn zeroed_copy(content_kind: u32) -> FerrolightCopied {
    FerrolightCopied {
        content_kind,
        text: ptr::null(),
        text_len: 0,
        html: ptr::null(),
        html_len: 0,
        rtf: ptr::null(),
        rtf_len: 0,
        image: ptr::null(),
        image_len: 0,
        image_format: 0,
        image_width: 0,
        image_height: 0,
        paths: ptr::null(),
        path_count: 0,
        source_app_id: ptr::null(),
        source_app_id_len: 0,
        source_app_name: ptr::null(),
        source_app_name_len: 0,
        copied_at_ms: 0,
        concealed: false,
        transient: false,
    }
}

#[test]
fn an_entry_is_given_back_only_while_it_is_in_an_open_history() {
    let folder = TempFolder::new("clip-entry-gone");
    let core = core_with_history(&folder);
    let id = added(core, &Copy::text("kept", "Notes", now_ms()));

    assert!(entry_content(core, id).is_some());
    assert!(entry_content(core, id + 1).is_none());
    assert!(entry_content(core, 0).is_none());
    assert!(entry_content(ptr::null(), id).is_none());
    assert!(close_clipboard(core));
    assert!(entry_content(core, id).is_none());

    let mut out = zeroed_copy(CONTENT_NONE);
    // SAFETY: a null entry and a null output place are documented arguments.
    unsafe {
        assert!(!ferrolight_clipboard_entry_read(ptr::null(), &mut out));
        ferrolight_clipboard_entry_free(ptr::null_mut());
    }
    assert_eq!(
        open_clipboard(core, &folder.path, &KEY),
        OPEN_CLIPBOARD_OPENED
    );
    // SAFETY: `core` is alive; the entry is freed below.
    let entry = unsafe { ferrolight_core_clipboard_entry(core, id) };
    assert!(!entry.is_null());
    // SAFETY: a null output place is a documented argument; `entry` is freed once.
    unsafe {
        assert!(!ferrolight_clipboard_entry_read(entry, ptr::null_mut()));
        ferrolight_clipboard_entry_free(entry);
    }
    free(core);
}

fn pin(core: *mut FerrolightCore, id: i64, pinned: bool) -> bool {
    // SAFETY: `core` is null or alive.
    unsafe { ferrolight_core_pin_clipboard_entry(core, id, pinned) }
}

fn delete(core: *mut FerrolightCore, id: i64) -> bool {
    // SAFETY: `core` is null or alive.
    unsafe { ferrolight_core_delete_clipboard_entry(core, id) }
}

fn undo_delete(core: *mut FerrolightCore) -> i64 {
    // SAFETY: `core` is null or alive.
    unsafe { ferrolight_core_undo_delete_clipboard_entry(core) }
}

fn forget_deleted(core: *mut FerrolightCore) -> bool {
    // SAFETY: `core` is null or alive.
    unsafe { ferrolight_core_forget_deleted_clipboard_entries(core) }
}

fn set_paused(core: *mut FerrolightCore, paused: bool) -> bool {
    // SAFETY: `core` is null or alive.
    unsafe { ferrolight_core_set_clipboard_paused(core, paused) }
}

fn is_paused(core: *const FerrolightCore) -> bool {
    // SAFETY: `core` is null or alive.
    unsafe { ferrolight_core_clipboard_paused(core) }
}

fn set_retention(core: *mut FerrolightCore, days: u32) -> bool {
    // SAFETY: `core` is null or alive.
    unsafe { ferrolight_core_set_clipboard_retention(core, days) }
}

/// The names of the entries `/clipboard` lists, each with whether it is pinned.
fn pinned_and_names(core: *const FerrolightCore) -> Vec<(String, bool)> {
    search(core, "/clipboard ")
        .into_iter()
        .map(|shown| (shown.name, shown.pinned))
        .collect()
}

fn three_texts(core: *mut FerrolightCore) -> [i64; 3] {
    let now = now_ms();
    [
        added(core, &Copy::text("wifi password", "Notes", now - 3000)),
        added(core, &Copy::text("wifi name", "Notes", now - 2000)),
        added(core, &Copy::text("call the plumber", "Notes", now - 1000)),
    ]
}

fn named(entries: &[(&str, bool)]) -> Vec<(String, bool)> {
    entries
        .iter()
        .map(|(name, pinned)| (name.to_string(), *pinned))
        .collect()
}

#[test]
fn a_pinned_entry_is_listed_first_until_it_is_unpinned() {
    let folder = TempFolder::new("clip-pinned");
    let core = core_with_history(&folder);
    let [password, ..] = three_texts(core);

    assert!(pin(core, password, true));

    assert_eq!(
        pinned_and_names(core),
        named(&[
            ("wifi password", true),
            ("call the plumber", false),
            ("wifi name", false)
        ])
    );
    assert_eq!(
        names(core, "/c wifi"),
        [
            ("wifi password".to_string(), KIND_CLIPBOARD),
            ("wifi name".to_string(), KIND_CLIPBOARD)
        ]
    );
    assert!(pin(core, password, false));
    assert_eq!(
        pinned_and_names(core),
        named(&[
            ("call the plumber", false),
            ("wifi name", false),
            ("wifi password", false)
        ])
    );
    assert!(!pin(core, password + 100, true), "no such entry");
    assert!(!pin(core, 0, true), "a notice is no entry");
    assert!(!pin(ptr::null_mut(), password, true));
    assert!(close_clipboard(core));
    assert!(!pin(core, password, true), "no history is open");
    free(core);
}

#[test]
fn a_deleted_entry_is_gone_from_the_list_and_cannot_be_fetched() {
    let folder = TempFolder::new("clip-deleted");
    let core = core_with_history(&folder);
    let [_, name, _] = three_texts(core);

    assert!(delete(core, name));

    assert_eq!(
        pinned_and_names(core),
        named(&[("call the plumber", false), ("wifi password", false)])
    );
    assert!(entry_content(core, name).is_none());
    assert!(!delete(core, name), "deleted already");
    assert!(!delete(ptr::null_mut(), name));
    free(core);
}

#[test]
fn undoing_a_delete_lists_the_entry_where_it_was_until_it_is_forgotten() {
    let folder = TempFolder::new("clip-undone");
    let core = core_with_history(&folder);
    let [_, name, _] = three_texts(core);
    let before = pinned_and_names(core);

    assert_eq!(undo_delete(core), 0, "nothing was deleted");
    assert!(delete(core, name));
    assert_eq!(undo_delete(core), name);
    assert_eq!(pinned_and_names(core), before);
    assert_eq!(undo_delete(core), 0, "put back already");

    assert!(delete(core, name));
    assert!(forget_deleted(core));
    assert_eq!(undo_delete(core), 0, "forgotten");

    assert_eq!(undo_delete(ptr::null_mut()), 0);
    assert!(!forget_deleted(ptr::null_mut()));
    assert!(close_clipboard(core));
    assert!(!forget_deleted(core), "no history is open");
    assert_eq!(undo_delete(core), 0);
    free(core);
}

#[test]
fn clearing_keeps_the_pinned_entries_and_clearing_everything_does_not() {
    let folder = TempFolder::new("clip-cleared");
    let core = core_with_history(&folder);
    let [password, ..] = three_texts(core);
    assert!(pin(core, password, true));

    // SAFETY: `core` is alive.
    assert!(unsafe { ferrolight_core_clear_clipboard(core) });

    assert_eq!(pinned_and_names(core), named(&[("wifi password", true)]));
    // SAFETY: `core` is alive.
    assert!(unsafe { ferrolight_core_clear_clipboard_everything(core) });
    assert_eq!(search(core, "/clipboard "), [nothing_copied_yet()]);
    assert!(close_clipboard(core));
    // SAFETY: `core` is alive, and null is a documented argument.
    unsafe {
        assert!(!ferrolight_core_clear_clipboard(core), "no history is open");
        assert!(!ferrolight_core_clear_clipboard_everything(core));
        assert!(!ferrolight_core_clear_clipboard(ptr::null_mut()));
        assert!(!ferrolight_core_clear_clipboard_everything(ptr::null_mut()));
    }
    free(core);
}

#[test]
fn nothing_is_recorded_while_paused_and_the_pause_lasts_until_it_is_resumed() {
    let folder = TempFolder::new("clip-paused");
    let core = core_with_history(&folder);
    assert!(!is_paused(core));

    assert!(set_paused(core, true));

    assert!(is_paused(core));
    assert_eq!(
        record(core, &Copy::text("copied while paused", "Notes", now_ms())),
        (RECORD_CLIPBOARD_PAUSED, -7)
    );
    assert_eq!(
        search(core, "/clipboard "),
        [notice("Nothing copied yet", WHERE_IT_IS_RESUMED)]
    );
    free(core);

    let core = core_with_history(&folder);
    assert!(is_paused(core), "still paused once opened again");
    assert!(set_paused(core, false));
    assert!(!is_paused(core));
    added(
        core,
        &Copy::text("copied after resuming", "Notes", now_ms()),
    );
    assert!(close_clipboard(core));
    assert!(!is_paused(core), "no history is open");
    assert!(!set_paused(core, true), "no history is open");
    assert!(!set_paused(ptr::null_mut(), true));
    assert!(!is_paused(ptr::null()));
    free(core);
}

const DAY_MS: i64 = 24 * 60 * MINUTE_MS;

#[test]
fn entries_copied_longer_ago_than_the_retention_period_are_forgotten_unless_pinned() {
    let folder = TempFolder::new("clip-retention");
    let core = core_with_history(&folder);
    let now = now_ms();
    let old_pinned = added(
        core,
        &Copy::text("pinned 40 days ago", "Notes", now - 40 * DAY_MS),
    );
    assert!(pin(core, old_pinned, true));
    added(core, &Copy::text("31 days ago", "Notes", now - 31 * DAY_MS));
    added(core, &Copy::text("10 days ago", "Notes", now - 10 * DAY_MS));
    added(
        core,
        &Copy::text("an hour ago", "Notes", now - 60 * MINUTE_MS),
    );

    assert_eq!(
        pinned_and_names(core),
        named(&[
            ("pinned 40 days ago", true),
            ("an hour ago", false),
            ("10 days ago", false)
        ]),
        "30 days by default"
    );
    assert!(set_retention(core, 7));
    assert_eq!(
        pinned_and_names(core),
        named(&[("pinned 40 days ago", true), ("an hour ago", false)])
    );
    assert!(!set_retention(core, 0), "at least a day");
    assert!(!set_retention(ptr::null_mut(), 7));
    free(core);
}

#[test]
fn the_retention_period_set_before_opening_applies_once_the_history_opens() {
    let folder = TempFolder::new("clip-retention-later");
    let first = core_with_history(&folder);
    let now = now_ms();
    added(
        first,
        &Copy::text("two days ago", "Notes", now - 2 * DAY_MS),
    );
    added(first, &Copy::text("just now", "Notes", now));
    free(first);
    let core = ferrolight_core_new();

    assert!(set_retention(core, 1));
    assert_eq!(
        open_clipboard(core, &folder.path, &KEY),
        OPEN_CLIPBOARD_OPENED
    );

    assert_eq!(pinned_and_names(core), named(&[("just now", false)]));
    free(core);
}

#[test]
fn the_limit_caps_the_entries_listed() {
    let folder = TempFolder::new("clip-limit");
    let core = core_with_history(&folder);
    let now = now_ms();
    for n in 0..60 {
        added(
            core,
            &Copy::text(&format!("note {n}"), "Notes", now - 60 + n),
        );
    }

    let shown = search_limited(core, "/clipboard ", 50);

    assert_eq!(shown.len(), 50);
    assert_eq!(shown[0].name, "note 59");
    assert_eq!(search_limited(core, "/c note 5", 3).len(), 3);
    free(core);
}

#[test]
fn nothing_recorded_through_the_boundary_can_be_read_in_the_files_on_disk() {
    let folder = TempFolder::new("clip-encrypted");
    let core = core_with_history(&folder);
    let now = now_ms();
    added(core, &Copy::text("QUOKKATEXT", "QUOKKAAPP", now - 4));
    added(
        core,
        &Copy::rich_text(
            "QUOKKAPLAIN",
            "<b>QUOKKAHTML</b>",
            "{QUOKKARTF}",
            "Pages",
            now - 3,
        ),
    );
    added(core, &Copy::image(b"QUOKKAIMAGE", 1, 1, "Preview", now - 2));
    added(
        core,
        &Copy::files(&["/Users/ana/QUOKKAPATH.pdf"], "Finder", now - 1),
    );
    free(core);

    for marker in [
        "QUOKKATEXT",
        "QUOKKAAPP",
        "QUOKKAPLAIN",
        "QUOKKAHTML",
        "QUOKKARTF",
        "QUOKKAIMAGE",
        "QUOKKAPATH",
    ] {
        for file in fs::read_dir(&folder.path).unwrap() {
            let path = file.unwrap().path();
            let bytes = fs::read(&path).unwrap();
            assert!(
                !bytes
                    .windows(marker.len())
                    .any(|window| window == marker.as_bytes()),
                "{marker} is readable in {}",
                path.display()
            );
        }
    }
    let core = core_with_history(&folder);
    assert_eq!(listed(core).len(), 4);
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
fn every_clipboard_call_may_run_on_one_core_at_the_same_time_as_searches() {
    let folder = TempFolder::new("clip-together");
    let core = SharedCore(core_with_history(&folder));
    let now = now_ms();

    thread::scope(|threads| {
        for thread in 0..2 {
            let core = &core;
            threads.spawn(move || {
                for n in 0..50 {
                    let copy = Copy::text(&format!("thread {thread} note {n}"), "Notes", now + n);
                    let (code, id) = record(core.get(), &copy);
                    assert_eq!(code, RECORD_CLIPBOARD_ADDED);
                    pin(core.get(), id, n % 5 == 0);
                    if n % 7 == 0 {
                        delete(core.get(), id);
                    }
                    let _ = entry_content(core.get(), id);
                }
            });
        }
        for _ in 0..3 {
            threads.spawn(|| {
                for _ in 0..100 {
                    assert!(search(core.get(), "/c note").len() <= 50);
                    assert!(search(core.get(), "note")
                        .iter()
                        .all(|shown| shown.kind != KIND_CLIPBOARD));
                    is_paused(core.get());
                }
            });
        }
        threads.spawn(|| {
            for days in [30, 7, 90, 30] {
                assert!(set_retention(core.get(), days));
            }
        });
    });

    // Of each thread's 50 notes, the 8 whose number is a multiple of 7 are deleted.
    assert_eq!(
        search_limited(core.get(), "/clipboard ", 1000).len(),
        2 * 42
    );
    assert!(close_clipboard(core.get()));
    free(core.get());
}
