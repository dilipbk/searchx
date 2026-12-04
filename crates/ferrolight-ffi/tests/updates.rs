//! "Check for updates" across the boundary, as the app calls it: the address
//! to ask, the core's own version, and GitHub's answer handed over with the
//! running build's version and read back as an outcome.

use std::{ptr, slice};

use ferrolight_ffi::{
    ferrolight_latest_release_url, ferrolight_read_latest_release, ferrolight_release_check_free,
    ferrolight_release_check_outcome, ferrolight_version, FerrolightReleaseOutcome,
};

const UP_TO_DATE: u32 = 0;
const NEWER: u32 = 1;
const NO_RELEASE_YET: u32 = 2;
const UNREACHABLE: u32 = 3;
const RATE_LIMITED: u32 = 4;
const REFUSED: u32 = 5;
const UNREADABLE: u32 = 6;

const RELEASE: &[u8] =
    include_bytes!("../../ferrolight-updates/tests/fixtures/latest-release-v0.2.0.json");
const NO_RELEASE: &[u8] =
    include_bytes!("../../ferrolight-updates/tests/fixtures/no-release-404.json");
const RATE_LIMIT: &[u8] =
    include_bytes!("../../ferrolight-updates/tests/fixtures/rate-limited-403.json");

/// An outcome read back across the boundary: its code, version, page and reason.
#[derive(Debug, PartialEq)]
struct Read {
    outcome: u32,
    version: String,
    page: String,
    reason: String,
}

fn owned(pointer: *const u8, len: usize) -> String {
    if pointer.is_null() {
        assert_eq!(len, 0);
        return String::new();
    }
    // SAFETY: the boundary hands out `len` bytes at `pointer`, live until the
    // check is freed, which happens after this copy.
    String::from_utf8(unsafe { slice::from_raw_parts(pointer, len) }.to_vec()).unwrap()
}

/// Hands `response` with `status` to the core for a build of `current`, as C would.
fn check(status: u32, response: &[u8], current: &str) -> Read {
    // SAFETY: both slices outlive the call.
    let check = unsafe {
        ferrolight_read_latest_release(
            status,
            response.as_ptr(),
            response.len(),
            current.as_ptr(),
            current.len(),
        )
    };
    assert!(!check.is_null());
    let mut out = FerrolightReleaseOutcome {
        version: ptr::null(),
        version_len: 0,
        page: ptr::null(),
        page_len: 0,
        reason: ptr::null(),
        reason_len: 0,
        outcome: u32::MAX,
    };
    // SAFETY: `check` is live and `out` is valid for writing one outcome.
    assert!(unsafe { ferrolight_release_check_outcome(check, &mut out) });
    let read = Read {
        outcome: out.outcome,
        version: owned(out.version, out.version_len),
        page: owned(out.page, out.page_len),
        reason: owned(out.reason, out.reason_len),
    };
    // SAFETY: freed once, after its text was copied.
    unsafe { ferrolight_release_check_free(check) };
    read
}

fn text(read: impl FnOnce(*mut usize) -> *const u8) -> String {
    let mut len = usize::MAX;
    let pointer = read(&mut len);
    owned(pointer, len)
}

#[test]
fn the_address_is_the_latest_release_on_github_and_lives_as_long_as_the_program() {
    // SAFETY: `len` is valid for writing one length.
    let url = text(|len| unsafe { ferrolight_latest_release_url(len) });
    assert_eq!(
        url,
        "https://api.github.com/repos/dilipbk/searchx/releases/latest"
    );
    // SAFETY: a null length is allowed.
    assert!(!unsafe { ferrolight_latest_release_url(ptr::null_mut()) }.is_null());
}

#[test]
fn the_cores_version_is_the_workspace_version() {
    // SAFETY: `len` is valid for writing one length.
    let version = text(|len| unsafe { ferrolight_version(len) });
    assert_eq!(version, env!("CARGO_PKG_VERSION"));
    // SAFETY: a null length is allowed.
    assert!(!unsafe { ferrolight_version(ptr::null_mut()) }.is_null());
}

#[test]
fn a_newer_release_comes_back_with_its_version_and_page() {
    assert_eq!(
        check(200, RELEASE, "0.1.0"),
        Read {
            outcome: NEWER,
            version: "0.2.0".to_string(),
            page: "https://github.com/dilipbk/searchx/releases/tag/v0.2.0".to_string(),
            reason: String::new(),
        }
    );
}

#[test]
fn the_same_release_is_up_to_date_and_names_the_latest_version() {
    assert_eq!(
        check(200, RELEASE, "0.2.0"),
        Read {
            outcome: UP_TO_DATE,
            version: "0.2.0".to_string(),
            page: String::new(),
            reason: String::new(),
        }
    );
}

#[test]
fn no_release_yet_comes_back_as_its_own_code() {
    let read = check(404, NO_RELEASE, "0.0.0");
    assert_eq!(read.outcome, NO_RELEASE_YET);
    assert_eq!((read.version.as_str(), read.reason.as_str()), ("", ""));
}

#[test]
fn each_problem_comes_back_with_its_reason() {
    for (status, response, outcome, words) in [
        (0, &b""[..], UNREACHABLE, "couldn't reach GitHub"),
        (403, RATE_LIMIT, RATE_LIMITED, "too many checks"),
        (503, b"", REFUSED, "error 503"),
        (70_000, b"", REFUSED, "error 65535"),
        (200, b"<html>", UNREADABLE, "couldn't be read"),
    ] {
        let read = check(status, response, "0.1.0");
        assert_eq!(read.outcome, outcome, "status {status}");
        assert!(read.reason.contains(words), "{}", read.reason);
        assert_eq!((read.version.as_str(), read.page.as_str()), ("", ""));
    }
}

#[test]
fn null_or_unreadable_input_is_handled_without_crashing() {
    // SAFETY: null pointers with any length are allowed and read as empty.
    let check = unsafe { ferrolight_read_latest_release(200, ptr::null(), 99, ptr::null(), 7) };
    assert!(!check.is_null());
    let mut out = FerrolightReleaseOutcome {
        version: ptr::null(),
        version_len: 0,
        page: ptr::null(),
        page_len: 0,
        reason: ptr::null(),
        reason_len: 0,
        outcome: u32::MAX,
    };
    // SAFETY: `check` is live; `out` is valid.
    assert!(unsafe { ferrolight_release_check_outcome(check, &mut out) });
    assert_eq!(out.outcome, UNREADABLE);
    // SAFETY: a null out pointer is refused, not written.
    assert!(!unsafe { ferrolight_release_check_outcome(check, ptr::null_mut()) });
    // SAFETY: freed once.
    unsafe { ferrolight_release_check_free(check) };

    // SAFETY: a null check is refused and freeing null does nothing.
    assert!(!unsafe { ferrolight_release_check_outcome(ptr::null(), &mut out) });
    unsafe { ferrolight_release_check_free(ptr::null_mut()) };

    // A version that is not UTF-8 cannot be read, so any release is offered.
    let current = [0xff, 0xfe];
    // SAFETY: both slices outlive the call.
    let check = unsafe {
        ferrolight_read_latest_release(200, RELEASE.as_ptr(), RELEASE.len(), current.as_ptr(), 2)
    };
    // SAFETY: as above.
    assert!(unsafe { ferrolight_release_check_outcome(check, &mut out) });
    assert_eq!(out.outcome, NEWER);
    // SAFETY: freed once.
    unsafe { ferrolight_release_check_free(check) };
}
