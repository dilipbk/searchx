//! Release versions, written as Ferrolight's tags write them: `v` (optional),
//! then one to three numbers separated by dots, then optionally a pre-release
//! after `-` and build details after `+`, as in `v1.2.0`, `0.3`, `1.0.0-beta.2`
//! or `1.0.0+7`. A missing number counts as 0.

use std::cmp::Ordering;

/// The longest version read.
const MAX_LENGTH: usize = 64;

/// A version, compared by its numbers and then by whether it is a pre-release.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Version {
    numbers: [u64; 3],
    pre_release: bool,
}

impl Version {
    /// The version `text` writes, white space around it ignored; none for
    /// anything else.
    pub(crate) fn parse(text: &str) -> Option<Version> {
        let text = without_v(text.trim());
        if text.is_empty() || text.len() > MAX_LENGTH {
            return None;
        }
        let (text, build) = match text.split_once('+') {
            Some((text, build)) => (text, Some(build)),
            None => (text, None),
        };
        let (core, pre_release) = match text.split_once('-') {
            Some((core, pre_release)) => (core, Some(pre_release)),
            None => (text, None),
        };
        if [build, pre_release]
            .into_iter()
            .flatten()
            .any(|part| !is_label(part))
        {
            return None;
        }
        let mut numbers = [0; 3];
        let mut parts = core.split('.');
        for (index, part) in parts.by_ref().take(3).enumerate() {
            if part.is_empty() || !part.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            numbers[index] = part.parse().ok()?;
        }
        if parts.next().is_some() {
            return None;
        }
        Some(Version {
            numbers,
            pre_release: pre_release.is_some(),
        })
    }

    pub(crate) fn is_pre_release(&self) -> bool {
        self.pre_release
    }

    /// Whether this version comes after `other`: higher numbers, or the same
    /// numbers released where `other` was only a pre-release of them.
    pub(crate) fn is_newer_than(&self, other: &Version) -> bool {
        match self.numbers.cmp(&other.numbers) {
            Ordering::Greater => true,
            Ordering::Less => false,
            Ordering::Equal => other.pre_release && !self.pre_release,
        }
    }
}

/// `text` without one leading `v` or `V`.
pub(crate) fn without_v(text: &str) -> &str {
    text.strip_prefix(['v', 'V']).unwrap_or(text)
}

/// Whether `text` is a pre-release or build label: dot-separated parts, none
/// empty, of ASCII letters, digits and `-`.
fn is_label(text: &str) -> bool {
    text.split('.').all(|part| {
        !part.is_empty() && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(text: &str) -> Version {
        Version::parse(text).unwrap_or_else(|| panic!("{text} should be read"))
    }

    #[test]
    fn missing_numbers_count_as_zero_and_build_details_are_ignored() {
        assert_eq!(version("1"), version("1.0.0"));
        assert_eq!(version("v1.2"), version("1.2.0"));
        assert_eq!(version(" V1.2.3+build.5 "), version("1.2.3"));
    }

    #[test]
    fn a_release_is_newer_than_its_own_pre_release_but_not_the_reverse() {
        assert!(version("1.0.0").is_newer_than(&version("1.0.0-beta.1")));
        assert!(!version("1.0.0-beta.2").is_newer_than(&version("1.0.0")));
        assert!(!version("1.0.0").is_newer_than(&version("1.0.0")));
        assert!(version("1.0.1-beta").is_newer_than(&version("1.0.0")));
    }

    #[test]
    fn a_version_too_long_to_be_one_is_refused() {
        assert!(Version::parse(&format!("1.0.0-{}", "a".repeat(64))).is_none());
    }
}
