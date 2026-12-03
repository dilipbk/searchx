//! The C-compatible boundary through which each native interface calls the
//! Ferrolight core (ADR 0004).
//!
//! Every function here is declared by hand in `include/ferrolight.h`, which the
//! macOS app imports as the `FerrolightCore` module; the header documents each
//! call, its numeric codes and which calls may run at the same time.
//!
//! Text crosses as UTF-8 pointer and length pairs, never NUL-terminated. A null
//! pointer reads as empty text, and bytes that are not UTF-8 are read with
//! replacement characters, except in a path, which is refused instead. No panic
//! leaves this crate: every exported function runs its body inside [`guard`] and
//! returns an empty or null answer instead.
//!
//! The Core synchronises itself, so every call but [`ferrolight_core_free`] may
//! run on one Core from many threads at once.

mod answers;
mod history;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;
use std::{ptr, slice};

use ferrolight_answers::EXCHANGE_RATES_URL;
use ferrolight_core::{Core, IndexState, Item, Kind, Tier};

use crate::answers::{AnswerRow, Answers};

/// The version of this boundary. A native interface checks it before making any
/// other call; it changes whenever a function is added, removed or changed.
pub const ABI_VERSION: u32 = 5;

/// What [`ferrolight_core_index_folder`] returns: indexing started.
const INDEX_FOLDER_STARTED: u32 = 0;
/// The root is not UTF-8 text naming a folder that can be reached.
const INDEX_FOLDER_NOT_A_FOLDER: u32 = 1;
/// Indexing could not start for another reason.
const INDEX_FOLDER_COULD_NOT_START: u32 = 2;

/// The Kind code of an answer Result, which points at no Item.
const KIND_ANSWER: u32 = 3;
/// The Tier code of an answer Result: it is matched by no name.
const TIER_NONE: u32 = u32::MAX;

/// A Core owned by a native interface, created by [`ferrolight_core_new`].
pub struct FerrolightCore {
    core: Core,
    answers: Answers,
}

/// The Results of one search, owning their text, created by [`ferrolight_core_search`].
pub struct FerrolightResults {
    rows: Vec<Row>,
}

struct Row {
    name: String,
    locator: String,
    kind: u32,
    tier: u32,
    copied: String,
    note: String,
    lead: String,
}

impl From<AnswerRow> for Row {
    fn from(answer: AnswerRow) -> Row {
        Row {
            name: answer.shown,
            locator: answer.query,
            kind: KIND_ANSWER,
            tier: TIER_NONE,
            copied: answer.copied,
            note: answer.note,
            lead: answer.lead,
        }
    }
}

/// One Item handed to the core: its name and locator as UTF-8 pointer and length pairs.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FerrolightItem {
    pub name: *const u8,
    pub name_len: usize,
    pub locator: *const u8,
    pub locator_len: usize,
}

/// One Result read back from the core. The text stays valid until its Results are freed.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FerrolightResult {
    pub name: *const u8,
    pub name_len: usize,
    pub locator: *const u8,
    pub locator_len: usize,
    /// The Item's Kind, as a `FERROLIGHT_KIND_` code.
    pub kind: u32,
    /// The Tier the Item matched with, as a `FERROLIGHT_TIER_` code.
    pub tier: u32,
    /// An answer's text to copy when it is chosen; empty for an Item.
    pub copied: *const u8,
    pub copied_len: usize,
    /// A short note shown beside an answer, such as the date of the exchange
    /// rates; empty for an Item and for an answer without one.
    pub note: *const u8,
    pub note_len: usize,
    /// Text shown before the name in a quieter style: for a recalled
    /// calculation, its Query and an equals sign; empty otherwise.
    pub lead: *const u8,
    pub lead_len: usize,
}

/// What the file index holds and what it is doing, read by
/// [`ferrolight_core_index_status`].
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FerrolightIndexStatus {
    /// File Items in the index, links and packages included.
    pub files: u64,
    /// Folder Items in the index.
    pub folders: u64,
    /// Folders whose contents could not be read, as last counted.
    pub unreadable_folders: u64,
    /// Names left out because they are not valid Unicode, as last counted.
    pub non_unicode_names: u64,
    /// What the index is doing, as a `FERROLIGHT_INDEX_STATE_` code.
    pub state: u32,
    /// Whether the index started from a saved index rather than from nothing.
    pub loaded_saved_index: bool,
}

/// Runs `body`, returning `fallback` instead if it panics, so no panic unwinds
/// into the caller's language.
fn guard<T>(fallback: T, body: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(body)).unwrap_or(fallback)
}

fn kind_from_code(code: u32) -> Option<Kind> {
    match code {
        0 => Some(Kind::App),
        _ => None,
    }
}

fn kind_code(kind: Kind) -> u32 {
    match kind {
        Kind::App => 0,
        Kind::File => 1,
        Kind::Folder => 2,
    }
}

fn state_code(state: IndexState) -> u32 {
    match state {
        IndexState::Idle => 0,
        IndexState::Scanning => 1,
        IndexState::Watching => 2,
        IndexState::NotWatching => 3,
    }
}

fn tier_code(tier: Tier) -> u32 {
    match tier {
        Tier::ExactName => 0,
        Tier::NamePrefix => 1,
        Tier::WordPrefix => 2,
        Tier::Initials => 3,
        Tier::Substring => 4,
        Tier::Loose => 5,
    }
}

/// Copies `len` bytes at `pointer` as text, replacing bytes that are not UTF-8.
///
/// # Safety
///
/// If `pointer` is not null, it must be valid for reads of `len` bytes.
unsafe fn text(pointer: *const u8, len: usize) -> String {
    // No allocation is larger than isize::MAX bytes, so such a length cannot be read.
    if pointer.is_null() || len == 0 || len > isize::MAX as usize {
        return String::new();
    }
    // SAFETY: `pointer` is not null and, by this function's contract, valid for
    // reads of `len` bytes, which is at most isize::MAX.
    let bytes = unsafe { slice::from_raw_parts(pointer, len) };
    String::from_utf8_lossy(bytes).into_owned()
}

/// Copies `len` bytes at `pointer` as a path; `None` if they are not UTF-8,
/// since replacing any of them would name another path.
///
/// # Safety
///
/// If `pointer` is not null, it must be valid for reads of `len` bytes.
unsafe fn path_text(pointer: *const u8, len: usize) -> Option<String> {
    if pointer.is_null() || len == 0 {
        return Some(String::new());
    }
    if len > isize::MAX as usize {
        return None;
    }
    // SAFETY: `pointer` is not null and, by this function's contract, valid for
    // reads of `len` bytes, which is at most isize::MAX.
    let bytes = unsafe { slice::from_raw_parts(pointer, len) };
    std::str::from_utf8(bytes).ok().map(str::to_string)
}

/// Returns [`ABI_VERSION`].
// The symbol name is unique to this crate and matches the C header.
#[unsafe(no_mangle)]
pub extern "C" fn ferrolight_abi_version() -> u32 {
    guard(0, || ABI_VERSION)
}

/// Creates a Core holding no Items. Null only if it could not be created.
#[unsafe(no_mangle)]
pub extern "C" fn ferrolight_core_new() -> *mut FerrolightCore {
    guard(ptr::null_mut(), || {
        Box::into_raw(Box::new(FerrolightCore {
            core: Core::new(),
            answers: Answers::default(),
        }))
    })
}

/// Frees a Core. Null is ignored.
///
/// # Safety
///
/// `core` is null or came from [`ferrolight_core_new`] and has not been freed;
/// no other call is using it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_free(core: *mut FerrolightCore) {
    guard((), || {
        if !core.is_null() {
            // SAFETY: by this function's contract, `core` came from Box::into_raw in
            // ferrolight_core_new and is freed only here, once.
            drop(unsafe { Box::from_raw(core) });
        }
    })
}

/// Replaces every Item of the Kind with code `kind` by the `count` Items at `items`.
/// Returns false, changing nothing, if `core` is null, the Kind code is not the
/// app's, `items` is null while `count` is not zero, or the replacement failed.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `items` is null or
/// valid for reads of `count` Items, and each Item's non-null pointers are valid
/// for reads of their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_replace_items(
    core: *mut FerrolightCore,
    kind: u32,
    items: *const FerrolightItem,
    count: usize,
) -> bool {
    guard(false, || {
        let Some(kind) = kind_from_code(kind) else {
            return false;
        };
        if core.is_null() || (items.is_null() && count != 0) {
            return false;
        }
        let Some(bytes) = count.checked_mul(size_of::<FerrolightItem>()) else {
            return false;
        };
        if bytes > isize::MAX as usize {
            return false;
        }
        let items = if count == 0 {
            &[][..]
        } else {
            // SAFETY: `items` is not null and, by this function's contract, valid for
            // reads of `count` Items, which span at most isize::MAX bytes.
            unsafe { slice::from_raw_parts(items, count) }
        };
        let replacements: Vec<Item> = items
            .iter()
            .map(|item| Item {
                kind,
                // SAFETY: by this function's contract, each non-null pointer is valid
                // for reads of its length.
                name: unsafe { text(item.name, item.name_len) },
                // SAFETY: as for the name.
                locator: unsafe { text(item.locator, item.locator_len) },
            })
            .collect();
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let core = unsafe { &(*core).core };
        core.replace(kind, replacements);
        true
    })
}

/// Starts indexing the folder at `root`, saving its index in `data_dir`, and
/// returns a `FERROLIGHT_INDEX_FOLDER_` code.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `root` and `data_dir`
/// are each null or valid for reads of their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_index_folder(
    core: *mut FerrolightCore,
    root: *const u8,
    root_len: usize,
    data_dir: *const u8,
    data_dir_len: usize,
) -> u32 {
    guard(INDEX_FOLDER_COULD_NOT_START, || {
        if core.is_null() {
            return INDEX_FOLDER_COULD_NOT_START;
        }
        // SAFETY: by this function's contract, `root` is null or valid for reads
        // of `root_len` bytes.
        let Some(root) = (unsafe { path_text(root, root_len) }) else {
            return INDEX_FOLDER_NOT_A_FOLDER;
        };
        // The core reports only that it could not index the folder; a path that
        // leads to no folder is told apart here, so the interface can say why.
        if !Path::new(&root).is_dir() {
            return INDEX_FOLDER_NOT_A_FOLDER;
        }
        // SAFETY: as for `root`.
        let Some(data_dir) = (unsafe { path_text(data_dir, data_dir_len) }) else {
            return INDEX_FOLDER_COULD_NOT_START;
        };
        let data_dir = (!data_dir.is_empty()).then(|| Path::new(&data_dir));
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let core = unsafe { &(*core).core };
        match core.index_folder(Path::new(&root), data_dir) {
            Ok(()) => INDEX_FOLDER_STARTED,
            Err(_) => INDEX_FOLDER_COULD_NOT_START,
        }
    })
}

/// Saves the file index to the data directory now. Returns false if `core` is
/// null, no folder is indexed, it is indexed without a data directory, or the
/// file could not be written.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_save_index(core: *mut FerrolightCore) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let core = unsafe { &(*core).core };
        core.save_index().is_ok()
    })
}

/// Writes the file index's status to `out` and returns true; returns false,
/// writing nothing, if `core` or `out` is null.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `out` is null or valid
/// for writing one status.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_index_status(
    core: *const FerrolightCore,
    out: *mut FerrolightIndexStatus,
) -> bool {
    guard(false, || {
        if core.is_null() || out.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let status = unsafe { &(*core).core }.index_status();
        let status = FerrolightIndexStatus {
            files: status.files as u64,
            folders: status.folders as u64,
            unreadable_folders: status.unreadable_folders as u64,
            non_unicode_names: status.non_unicode_names as u64,
            state: state_code(status.state),
            loaded_saved_index: status.loaded_saved_index,
        };
        // SAFETY: `out` is not null and, by this function's contract, valid for
        // writing one status.
        unsafe { out.write(status) };
        true
    })
}

/// Searches for the Query of `query_len` bytes at `query`, returning at most
/// `limit` Results, best first. Null if `core` is null or the search failed;
/// otherwise the caller frees the Results with [`ferrolight_results_free`].
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `query` is null or
/// valid for reads of `query_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_search(
    core: *const FerrolightCore,
    query: *const u8,
    query_len: usize,
    limit: usize,
) -> *mut FerrolightResults {
    guard(ptr::null_mut(), || {
        if core.is_null() {
            return ptr::null_mut();
        }
        // SAFETY: by this function's contract, `query` is null or valid for
        // reads of `query_len` bytes.
        let query = unsafe { text(query, query_len) };
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let core = unsafe { &*core };
        let mut rows: Vec<Row> = core
            .answers
            .rows(&query)
            .into_iter()
            .take(limit)
            .map(Row::from)
            .collect();
        // A Query that recalls past calculations finds no Items.
        let items = if answers::recalls(&query) {
            Vec::new()
        } else {
            core.core.search(&query, limit - rows.len())
        };
        rows.extend(items.into_iter().map(|result| Row {
            kind: kind_code(result.kind),
            tier: tier_code(result.tier),
            name: result.name,
            locator: result.locator,
            copied: String::new(),
            note: String::new(),
            lead: String::new(),
        }));
        Box::into_raw(Box::new(FerrolightResults { rows }))
    })
}

/// The number of Results; zero for null.
///
/// # Safety
///
/// `results` is null or came from [`ferrolight_core_search`] and has not been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_results_count(results: *const FerrolightResults) -> usize {
    guard(0, || {
        // SAFETY: by this function's contract, `results` is null or live.
        match unsafe { results.as_ref() } {
            Some(results) => results.rows.len(),
            None => 0,
        }
    })
}

/// Writes Result `index` to `out` and returns true; returns false, writing
/// nothing, if `results` or `out` is null or `index` is not below the count.
///
/// # Safety
///
/// `results` is null or came from [`ferrolight_core_search`] and has not been
/// freed. `out` is null or valid for writing one Result.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_results_get(
    results: *const FerrolightResults,
    index: usize,
    out: *mut FerrolightResult,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `results` is null or live.
        let Some(results) = (unsafe { results.as_ref() }) else {
            return false;
        };
        let Some(row) = results.rows.get(index) else {
            return false;
        };
        if out.is_null() {
            return false;
        }
        let result = FerrolightResult {
            name: row.name.as_ptr(),
            name_len: row.name.len(),
            locator: row.locator.as_ptr(),
            locator_len: row.locator.len(),
            kind: row.kind,
            tier: row.tier,
            copied: row.copied.as_ptr(),
            copied_len: row.copied.len(),
            note: row.note.as_ptr(),
            note_len: row.note.len(),
            lead: row.lead.as_ptr(),
            lead_len: row.lead.len(),
        };
        // SAFETY: `out` is not null and, by this function's contract, valid for
        // writing one Result.
        unsafe { out.write(result) };
        true
    })
}

/// Frees Results. Null is ignored.
///
/// # Safety
///
/// `results` is null or came from [`ferrolight_core_search`] and has not been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_results_free(results: *mut FerrolightResults) {
    guard((), || {
        if !results.is_null() {
            // SAFETY: by this function's contract, `results` came from Box::into_raw
            // in ferrolight_core_search and is freed only here, once.
            drop(unsafe { Box::from_raw(results) });
        }
    })
}

/// Keeps the core's exchange rates in the folder at `data_dir`, loading those
/// saved there. Returns false, changing nothing, if `core` is null or
/// `data_dir` is empty or not UTF-8.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `data_dir` is null or
/// valid for reads of `data_dir_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_set_data_directory(
    core: *mut FerrolightCore,
    data_dir: *const u8,
    data_dir_len: usize,
) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: by this function's contract, `data_dir` is null or valid for
        // reads of `data_dir_len` bytes.
        let Some(data_dir) = (unsafe { path_text(data_dir, data_dir_len) }) else {
            return false;
        };
        if data_dir.is_empty() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its answers synchronise every other call.
        let core = unsafe { &*core };
        core.answers.set_data_directory(Path::new(&data_dir));
        true
    })
}

/// Sets the region the computer is set to, an ISO 3166 code of two ASCII
/// letters in any case, so that a currency name several currencies share means
/// the one used there; empty clears it. Returns false, changing nothing, if
/// `core` is null or `region` is anything else.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `region` is null or
/// valid for reads of `region_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_set_region(
    core: *mut FerrolightCore,
    region: *const u8,
    region_len: usize,
) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: by this function's contract, `region` is null or valid for
        // reads of `region_len` bytes.
        let region = unsafe { text(region, region_len) };
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its answers synchronise every other call.
        let core = unsafe { &*core };
        core.answers.set_region(&region)
    })
}

/// Returns the URL the app downloads the exchange rates from, as UTF-8 text that
/// lives as long as the program, and writes its length to `len` unless it is null.
///
/// # Safety
///
/// `len` is null or valid for writing one length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_exchange_rates_url(len: *mut usize) -> *const u8 {
    guard(ptr::null(), || {
        if !len.is_null() {
            // SAFETY: `len` is not null and, by this function's contract, valid
            // for writing one length.
            unsafe { len.write(EXCHANGE_RATES_URL.len()) };
        }
        EXCHANGE_RATES_URL.as_ptr()
    })
}

/// Whether the app should download the exchange rates now; false if `core` is
/// null or has no data directory.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_exchange_rates_due(core: *const FerrolightCore) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its answers synchronise every other call.
        let core = unsafe { &*core };
        core.answers.exchange_rates_due()
    })
}

/// Hands the core the body of a response from the exchange-rate URL. True once
/// its rates are saved and used; false, keeping the rates held before, otherwise.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `response` is null or
/// valid for reads of `response_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_accept_exchange_rates(
    core: *mut FerrolightCore,
    response: *const u8,
    response_len: usize,
) -> bool {
    guard(false, || {
        if core.is_null() || response.is_null() || response_len > isize::MAX as usize {
            return false;
        }
        // SAFETY: `response` is not null and, by this function's contract, valid
        // for reads of `response_len` bytes, which is at most isize::MAX.
        let response = unsafe { slice::from_raw_parts(response, response_len) };
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its answers synchronise every other call.
        let core = unsafe { &*core };
        core.answers.accept_exchange_rates(response)
    })
}

/// Records that the answer of `answer_len` bytes at `answer` was copied for the
/// calculation of `query_len` bytes at `query`. True once recorded and saved.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `query` and `answer`
/// are each null or valid for reads of their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_record_calculation(
    core: *mut FerrolightCore,
    query: *const u8,
    query_len: usize,
    answer: *const u8,
    answer_len: usize,
) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: by this function's contract, `query` is null or valid for
        // reads of `query_len` bytes.
        let query = unsafe { text(query, query_len) };
        // SAFETY: as for `query`.
        let answer = unsafe { text(answer, answer_len) };
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its answers synchronise every other call.
        let core = unsafe { &*core };
        core.answers.record(&query, &answer)
    })
}

/// Forgets every recorded calculation. True once forgotten; false if `core` is
/// null or the history could not be written.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_clear_calculations(core: *mut FerrolightCore) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its answers synchronise every other call.
        let core = unsafe { &*core };
        core.answers.clear()
    })
}
