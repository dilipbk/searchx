//! "Check for updates": deciding, from GitHub's answer about the latest
//! release, whether a newer Ferrolight is out (ADR 0006).
//!
//! The app asks [`LATEST_RELEASE_URL`] only when the person chooses "Check for
//! Updates…", and hands over the HTTP status and body it got back, with the
//! version of the running build. [`read_latest_release`] decides what to tell
//! the person (ADR 0004): nothing here touches the network.

mod version;

use ferrolight_json::Value;

use crate::version::Version;

/// Where the latest release is asked for: GitHub's REST API, with no account.
///
/// This is the one place the address is written. After the repository is
/// renamed, GitHub answers this address with a permanent redirect to the
/// renamed repository, which the app follows, for as long as no new
/// repository takes the old name.
pub const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/dilipbk/searchx/releases/latest";

/// What a release page's address must start with to be opened.
const RELEASE_PAGE_START: &str = "https://github.com/";

/// The largest answer read. A release's answer is a few kilobytes, more with a
/// long description or many files.
const MAX_RESPONSE: usize = 1 << 20;

/// How deeply the answer's arrays and objects may nest: a release's files nest
/// their uploader three deep.
const MAX_DEPTH: usize = 16;

/// What checking for updates found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing newer than the running build is published. `latest` is the
    /// version of the latest release, when there is one that may be offered.
    UpToDate { latest: Option<String> },
    /// A newer release: its version, as its tag gives it without a leading
    /// `v`, and the address of its page on GitHub, to open in the browser.
    Newer { version: String, page: String },
    /// The repository has published no release yet.
    NoReleaseYet,
    /// The check could not be made, or its answer could not be used.
    CouldNotCheck(Problem),
}

/// Why checking for updates found nothing either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// Nothing answered: this computer is offline, or GitHub could not be reached.
    Unreachable,
    /// GitHub limits how often one address may ask, and this one asked too
    /// often.
    RateLimited,
    /// GitHub answered with this HTTP status instead of the release.
    Refused { status: u16 },
    /// GitHub's answer was not a release Ferrolight can read.
    Unreadable,
}

impl Problem {
    /// Why the check could not be made, in a sentence a person can act on.
    pub fn reason(&self) -> String {
        match self {
            Problem::Unreachable => "Ferrolight couldn't reach GitHub. Check that this \
                computer is connected to the internet, then try again."
                .to_string(),
            Problem::RateLimited => "GitHub has had too many checks from your network. It \
                allows about sixty an hour, so try again in an hour."
                .to_string(),
            Problem::Refused { status } if *status >= 500 => format!(
                "GitHub couldn't answer just now (error {status}). Try again in a few minutes."
            ),
            Problem::Refused { status } => {
                format!("GitHub turned down the check (error {status}). Try again later.")
            }
            Problem::Unreadable => "GitHub's answer couldn't be read, so Ferrolight can't tell \
                whether a newer version is out. Try again later."
                .to_string(),
        }
    }
}

/// Decides what checking for updates found, from GitHub's answer to
/// [`LATEST_RELEASE_URL`]: its HTTP `status`, 0 when nothing answered, and the
/// body of the `response`, for `current`, the version of the running build.
///
/// A release is offered only when it is published, is not a pre-release (by
/// its flag or by a `-` in its tag) and is newer than `current`. A build whose
/// own version cannot be read is offered any release. An answer that is not a
/// release with a readable tag and a page on GitHub is refused as unreadable.
pub fn read_latest_release(status: u16, response: &[u8], current: &str) -> Outcome {
    match status {
        0 => return Outcome::CouldNotCheck(Problem::Unreachable),
        200 => {}
        // GitHub's answer when the repository has no published release.
        404 => return Outcome::NoReleaseYet,
        429 => return Outcome::CouldNotCheck(Problem::RateLimited),
        403 if mentions_rate_limit(response) => {
            return Outcome::CouldNotCheck(Problem::RateLimited)
        }
        status => return Outcome::CouldNotCheck(Problem::Refused { status }),
    }
    let Some(release) = Release::read(response) else {
        return Outcome::CouldNotCheck(Problem::Unreadable);
    };
    if release.draft || release.prerelease || release.version.is_pre_release() {
        return Outcome::UpToDate { latest: None };
    }
    let newer =
        Version::parse(current).is_none_or(|current| release.version.is_newer_than(&current));
    if newer {
        Outcome::Newer {
            version: release.shown,
            page: release.page,
        }
    } else {
        Outcome::UpToDate {
            latest: Some(release.shown),
        }
    }
}

/// Whether a refusal's body says it is GitHub's rate limit: its primary one,
/// "API rate limit exceeded", or its secondary one.
fn mentions_rate_limit(response: &[u8]) -> bool {
    let Some(Value::String(message)) = ferrolight_json::read(response, MAX_DEPTH)
        .as_ref()
        .and_then(|answer| answer.field("message"))
        .cloned()
    else {
        return false;
    };
    message.to_ascii_lowercase().contains("rate limit")
}

/// The fields of a release that the decision reads.
struct Release {
    version: Version,
    /// The tag as shown: without its leading `v`.
    shown: String,
    page: String,
    draft: bool,
    prerelease: bool,
}

impl Release {
    fn read(response: &[u8]) -> Option<Release> {
        if response.len() > MAX_RESPONSE {
            return None;
        }
        let answer = ferrolight_json::read(response, MAX_DEPTH)?;
        let Some(Value::String(tag)) = answer.field("tag_name") else {
            return None;
        };
        let Some(Value::String(page)) = answer.field("html_url") else {
            return None;
        };
        let flag = |name: &str| match answer.field(name) {
            None => Some(false),
            Some(Value::Bool(flag)) => Some(*flag),
            Some(_) => None,
        };
        let (draft, prerelease) = (flag("draft")?, flag("prerelease")?);
        let version = Version::parse(tag)?;
        if !page.starts_with(RELEASE_PAGE_START)
            || page.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return None;
        }
        Some(Release {
            version,
            shown: version::without_v(tag.trim()).to_string(),
            page: page.clone(),
            draft,
            prerelease,
        })
    }
}
