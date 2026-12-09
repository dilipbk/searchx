//! Reading GitHub's answer about the latest release, as the app hands it over
//! after "Check for Updates…": the HTTP status (0 when nothing answered) and the
//! body, with the version of the running build.
//!
//! `no-release-404.json` was saved from
//! https://api.github.com/repos/dilipbk/searchx/releases/latest on 4 December
//! 2026, before any release was published. No release exists yet to save, so the
//! `latest-release-*.json` files are written in the shape of GitHub's documented
//! "Get the latest release" response, with every field it sends.

use ferrolight_updates::{read_latest_release, Outcome, Problem, LATEST_RELEASE_URL};

const RELEASE: &[u8] = include_bytes!("fixtures/latest-release-v0.2.0.json");
const PRERELEASE: &[u8] = include_bytes!("fixtures/latest-release-prerelease.json");
const DRAFT: &[u8] = include_bytes!("fixtures/latest-release-draft.json");
const NO_RELEASE: &[u8] = include_bytes!("fixtures/no-release-404.json");
const RATE_LIMITED: &[u8] = include_bytes!("fixtures/rate-limited-403.json");

const PAGE: &str = "https://github.com/dilipbk/searchx/releases/tag/v0.2.0";

fn release_tagged(tag: &str) -> Vec<u8> {
    String::from_utf8(RELEASE.to_vec())
        .unwrap()
        .replace(
            "\"tag_name\":\"v0.2.0\"",
            &format!("\"tag_name\":\"{tag}\""),
        )
        .into_bytes()
}

#[test]
fn the_address_asked_is_the_latest_release_of_the_repository_over_https() {
    assert_eq!(
        LATEST_RELEASE_URL,
        "https://api.github.com/repos/dilipbk/searchx/releases/latest"
    );
}

#[test]
fn a_newer_release_is_offered_with_its_version_and_page() {
    for current in ["0.1.0", "0.1.9", "0.0.0", "v0.1.0", "0.2.0-dev", "0.1"] {
        assert_eq!(
            read_latest_release(200, RELEASE, current),
            Outcome::Newer {
                version: "0.2.0".to_string(),
                page: PAGE.to_string(),
            },
            "running {current}"
        );
    }
}

#[test]
fn the_same_release_is_up_to_date() {
    for current in ["0.2.0", "v0.2.0", "0.2", "0.2.0+build.7"] {
        assert_eq!(
            read_latest_release(200, RELEASE, current),
            Outcome::UpToDate {
                latest: Some("0.2.0".to_string())
            },
            "running {current}"
        );
    }
}

#[test]
fn an_older_release_than_this_build_is_up_to_date() {
    for current in ["0.2.1", "0.3.0", "1.0.0", "0.3.0-dev"] {
        assert_eq!(
            read_latest_release(200, RELEASE, current),
            Outcome::UpToDate {
                latest: Some("0.2.0".to_string())
            },
            "running {current}"
        );
    }
}

#[test]
fn versions_compare_by_number_not_by_text() {
    let release = release_tagged("v0.10.0");

    assert!(matches!(
        read_latest_release(200, &release, "0.9.0"),
        Outcome::Newer { version, .. } if version == "0.10.0"
    ));
    assert!(matches!(
        read_latest_release(200, &release_tagged("v0.9.0"), "0.10.0"),
        Outcome::UpToDate { .. }
    ));
}

#[test]
fn a_tag_without_a_leading_v_or_with_two_numbers_is_read_too() {
    assert!(matches!(
        read_latest_release(200, &release_tagged("1.4.2"), "1.4.1"),
        Outcome::Newer { version, .. } if version == "1.4.2"
    ));
    assert!(matches!(
        read_latest_release(200, &release_tagged("v1.5"), "1.4.9"),
        Outcome::Newer { version, .. } if version == "1.5"
    ));
}

#[test]
fn a_pre_release_is_never_offered() {
    // GitHub's latest release is never a pre-release, but if one is ever
    // answered, it is not offered, whether it is marked or only tagged as one.
    for (response, current) in [
        (PRERELEASE.to_vec(), "0.2.0"),
        (PRERELEASE.to_vec(), "0.0.0"),
        (release_tagged("v0.3.0-rc.1"), "0.2.0"),
    ] {
        assert_eq!(
            read_latest_release(200, &response, current),
            Outcome::UpToDate { latest: None },
            "running {current}"
        );
    }
}

#[test]
fn a_draft_is_never_offered() {
    assert_eq!(
        read_latest_release(200, DRAFT, "0.2.0"),
        Outcome::UpToDate { latest: None }
    );
}

#[test]
fn no_release_published_yet_is_its_own_outcome() {
    for current in ["0.0.0", "0.2.0"] {
        assert_eq!(
            read_latest_release(404, NO_RELEASE, current),
            Outcome::NoReleaseYet
        );
    }
    // Whatever the body says: GitHub answers 404 when the repository has no
    // published release.
    assert_eq!(
        read_latest_release(404, b"", "0.0.0"),
        Outcome::NoReleaseYet
    );
}

#[test]
fn nothing_answering_is_unreachable() {
    assert_eq!(
        read_latest_release(0, b"", "0.1.0"),
        Outcome::CouldNotCheck(Problem::Unreachable)
    );
}

#[test]
fn a_rate_limit_is_told_apart_from_a_refusal() {
    assert_eq!(
        read_latest_release(403, RATE_LIMITED, "0.1.0"),
        Outcome::CouldNotCheck(Problem::RateLimited)
    );
    assert_eq!(
        read_latest_release(429, b"", "0.1.0"),
        Outcome::CouldNotCheck(Problem::RateLimited)
    );
    let secondary = br#"{"message":"You have exceeded a secondary rate limit. Please wait a few minutes before you try again."}"#;
    assert_eq!(
        read_latest_release(403, secondary, "0.1.0"),
        Outcome::CouldNotCheck(Problem::RateLimited)
    );
    assert_eq!(
        read_latest_release(403, br#"{"message":"Forbidden"}"#, "0.1.0"),
        Outcome::CouldNotCheck(Problem::Refused { status: 403 })
    );
}

#[test]
fn any_other_status_is_a_refusal_with_its_number() {
    for status in [301, 400, 401, 410, 451, 500, 502, 503] {
        assert_eq!(
            read_latest_release(status, b"<html>Unicorn!</html>", "0.1.0"),
            Outcome::CouldNotCheck(Problem::Refused { status }),
            "status {status}"
        );
    }
}

#[test]
fn a_malformed_answer_is_refused_rather_than_guessed_at() {
    let release = String::from_utf8(RELEASE.to_vec()).unwrap();
    let truncated = &RELEASE[..RELEASE.len() / 2];
    let without_tag = release.replace("\"tag_name\":\"v0.2.0\",", "");
    let numeric_tag = release.replace("\"tag_name\":\"v0.2.0\"", "\"tag_name\":2");
    let without_page = release.replace(&format!("\"html_url\":\"{PAGE}\","), "");
    let foreign_page = release.replace(PAGE, "https://example.com/v0.2.0");
    let plain_http_page = release.replace(PAGE, "http://github.com/dilipbk/searchx");
    let flags_as_text = release.replace("\"prerelease\":false", "\"prerelease\":\"no\"");
    let huge = vec![b' '; 4 << 20];
    let mut cases: Vec<(&str, Vec<u8>)> = vec![
        ("empty", Vec::new()),
        ("html", b"<html>502 Bad Gateway</html>".to_vec()),
        ("truncated", truncated.to_vec()),
        ("a list", b"[]".to_vec()),
        ("no tag", without_tag.into_bytes()),
        ("a numeric tag", numeric_tag.into_bytes()),
        ("no page", without_page.into_bytes()),
        ("a page off GitHub", foreign_page.into_bytes()),
        ("a page over plain HTTP", plain_http_page.into_bytes()),
        ("flags as text", flags_as_text.into_bytes()),
        ("too large", huge),
    ];
    for tag in [
        "latest",
        "v",
        "v1.2.3.4",
        "v1..2",
        "v1.2.",
        "v-1.0.0",
        "v1.0.0-",
        "v1.0.0+",
        "v99999999999999999999.0.0",
        "version 2",
    ] {
        cases.push(("an unreadable tag", release_tagged(tag)));
    }
    for (what, response) in cases {
        assert_eq!(
            read_latest_release(200, &response, "0.1.0"),
            Outcome::CouldNotCheck(Problem::Unreadable),
            "{what}: {}",
            String::from_utf8_lossy(&response[..response.len().min(80)])
        );
    }
}

#[test]
fn a_build_whose_own_version_cannot_be_read_is_offered_any_release() {
    for current in ["", "development", "1.2.3.4"] {
        assert!(
            matches!(
                read_latest_release(200, RELEASE, current),
                Outcome::Newer { .. }
            ),
            "running {current:?}"
        );
    }
}

#[test]
fn each_problem_has_a_reason_in_plain_words() {
    let unreachable = Problem::Unreachable.reason();
    assert!(
        unreachable.contains("couldn't reach GitHub"),
        "{unreachable}"
    );
    assert!(unreachable.contains("internet"), "{unreachable}");
    // Read on Windows and Linux too, so it names no one system.
    assert!(unreachable.contains("this computer"), "{unreachable}");
    assert!(!unreachable.contains("Mac"), "{unreachable}");

    let limited = Problem::RateLimited.reason();
    assert!(limited.contains("too many"), "{limited}");
    assert!(limited.contains("an hour"), "{limited}");

    let refused = Problem::Refused { status: 503 }.reason();
    assert!(refused.contains("503"), "{refused}");

    let unreadable = Problem::Unreadable.reason();
    assert!(unreadable.contains("couldn't be read"), "{unreadable}");

    for problem in [
        Problem::Unreachable,
        Problem::RateLimited,
        Problem::Refused { status: 500 },
        Problem::Unreadable,
    ] {
        let reason = problem.reason();
        assert!(reason.ends_with('.'), "{reason}");
        assert!(!reason.contains("HTTP"), "no jargon: {reason}");
    }
}
