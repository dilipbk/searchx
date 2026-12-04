//! "Check for updates" (ADR 0006): GitHub's answer about the latest release,
//! decided on by ferrolight-updates, held for the app to read.

use ferrolight_updates::{read_latest_release, Outcome, Problem};

/// What [`crate::ferrolight_release_check_outcome`] reports.
pub(crate) const RELEASE_UP_TO_DATE: u32 = 0;
pub(crate) const RELEASE_NEWER: u32 = 1;
pub(crate) const RELEASE_NO_RELEASE_YET: u32 = 2;
pub(crate) const RELEASE_UNREACHABLE: u32 = 3;
pub(crate) const RELEASE_RATE_LIMITED: u32 = 4;
pub(crate) const RELEASE_REFUSED: u32 = 5;
pub(crate) const RELEASE_UNREADABLE: u32 = 6;

/// What checking for updates found, owning its text.
pub struct FerrolightReleaseCheck {
    pub(crate) outcome: u32,
    pub(crate) version: String,
    pub(crate) page: String,
    pub(crate) reason: String,
}

impl FerrolightReleaseCheck {
    /// Decides on GitHub's answer: `status` 0 when nothing answered, a status
    /// past 65535 read as 65535.
    pub(crate) fn new(status: u32, response: &[u8], current: &str) -> FerrolightReleaseCheck {
        let status = u16::try_from(status).unwrap_or(u16::MAX);
        let mut check = FerrolightReleaseCheck {
            outcome: RELEASE_UP_TO_DATE,
            version: String::new(),
            page: String::new(),
            reason: String::new(),
        };
        match read_latest_release(status, response, current) {
            Outcome::UpToDate { latest } => check.version = latest.unwrap_or_default(),
            Outcome::Newer { version, page } => {
                check.outcome = RELEASE_NEWER;
                check.version = version;
                check.page = page;
            }
            Outcome::NoReleaseYet => check.outcome = RELEASE_NO_RELEASE_YET,
            Outcome::CouldNotCheck(problem) => {
                check.outcome = match problem {
                    Problem::Unreachable => RELEASE_UNREACHABLE,
                    Problem::RateLimited => RELEASE_RATE_LIMITED,
                    Problem::Refused { .. } => RELEASE_REFUSED,
                    Problem::Unreadable => RELEASE_UNREADABLE,
                };
                check.reason = problem.reason();
            }
        }
        check
    }
}
