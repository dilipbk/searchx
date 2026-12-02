//! The C-compatible boundary through which each native interface calls the
//! Ferrolight core (ADR 0004).
//!
//! Every function here is declared by hand in `include/ferrolight.h`, which the
//! macOS app imports as the `FerrolightCore` module; the header documents each
//! call, its numeric codes and which calls may run at the same time.
//!
//! Text crosses as UTF-8 pointer and length pairs, never NUL-terminated. A null
//! pointer reads as empty text, and bytes that are not UTF-8 are read with
//! replacement characters. No panic leaves this crate: every exported function
//! runs its body inside [`guard`] and returns an empty or null answer instead.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::{ptr, slice};

use ferrolight_core::{Core, Item, Kind, Tier};

/// The version of this boundary. A native interface checks it before making any
/// other call; it changes whenever a function is added, removed or changed.
pub const ABI_VERSION: u32 = 2;

/// A Core owned by a native interface, created by [`ferrolight_core_new`].
pub struct FerrolightCore {
    core: Core,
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
        // Nothing through this boundary adds files or folders yet, so these codes
        // are not declared in the header until it does.
        Kind::File => 1,
        Kind::Folder => 2,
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
        Box::into_raw(Box::new(FerrolightCore { core: Core::new() }))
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
/// Returns false, changing nothing, if `core` is null, the Kind code is unknown,
/// `items` is null while `count` is not zero, or the replacement failed.
///
/// # Safety
///
/// `core` is null or a live Core that no other call is using. `items` is null or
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
        // that no other call is using.
        let core = unsafe { &(*core).core };
        core.replace(kind, replacements);
        true
    })
}

/// Searches for the Query of `query_len` bytes at `query`, returning at most
/// `limit` Results, best first. Null if `core` is null or the search failed;
/// otherwise the caller frees the Results with [`ferrolight_results_free`].
///
/// # Safety
///
/// `core` is null or a live Core that is not being replaced or freed. `query` is
/// null or valid for reads of `query_len` bytes.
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
        // that nothing is changing; searches only read it.
        let core = unsafe { &(*core).core };
        let rows = core
            .search(&query, limit)
            .into_iter()
            .map(|result| Row {
                kind: kind_code(result.kind),
                tier: tier_code(result.tier),
                name: result.name,
                locator: result.locator,
            })
            .collect();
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
