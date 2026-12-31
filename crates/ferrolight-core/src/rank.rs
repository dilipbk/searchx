//! Ordering the Results of a Query with what was learned, and saying why each
//! is where it is.
//!
//! The fixed rule: what is learned reorders Results only within a Tier, and
//! never lifts a worse match above a better one, except a Pick for the exact
//! Query typed. So the order is:
//!
//! 1. Items picked for this very Query, the one chosen last first;
//! 2. then by band (apps that match by name, a prefix, the start of a word or
//!    their initials before everything else, then settings pages and Commands
//!    that match so), unless Affinity puts files and folders first, which
//!    lifts the bands;
//! 3. then by Tier;
//! 4. within a Tier: a Pick inherited from a shorter Query (the longest
//!    first), then Frecency (Items opened before first, the higher first),
//!    then apps, settings pages and Commands before files and folders or, with
//!    Affinity for files and folders, the other way round, then the usual
//!    order (apps before settings pages and Commands, files and folders most
//!    recently changed first, shorter names, alphabetical).
//!
//! # Why every Item that belongs is found
//!
//! Each scan keeps only the best `limit` candidates in the usual order: one of
//! the apps, one of the settings pages and Commands, one of the Quicklinks,
//! which rank as those do, and one of the files and folders. Learning moves
//! remembered Items ahead within their Tier, or to the top, and never behind an
//! Item that is not remembered; the band, the Kind order and Affinity only ever
//! compare across these. So among Items not remembered, each keeps its usual
//! order, and any of them in the best `limit` overall is in its own scan's best
//! `limit`. Every remembered Item that matches is offered besides, whatever its
//! place in its scan, and so is every Item whose Keyword matches, as no scan
//! looks at those (ADR 0020).

use std::cmp::Ordering;
use std::collections::HashMap;

use crate::files::FILE_KEY;
use crate::learned::Learning;
use crate::top::{Candidate, Top};
use crate::{Index, KindOrder, Picked, Tier, Why, APP_KEY};

/// A candidate, and what is learned about it if anything is.
struct Ranked {
    candidate: Candidate,
    learning: Option<Learning>,
}

impl Ranked {
    fn is_file(&self) -> bool {
        self.candidate.key & FILE_KEY != 0
    }

    fn exact(&self) -> Option<(i64, usize)> {
        self.learning.as_ref().and_then(|learning| learning.exact)
    }

    fn inherited(&self) -> Option<(usize, i64, usize)> {
        self.learning
            .as_ref()
            .and_then(|learning| learning.inherited.as_ref())
            .map(|inherited| inherited.strength())
    }

    fn frecency(&self) -> Option<f64> {
        self.learning.as_ref().map(|learning| learning.frecency)
    }
}

/// The best `limit` candidates from the scans of the apps and of the files and
/// folders, and the Items that match and are remembered or do so by their
/// Keyword, in ranked order, each with why it is there.
pub(crate) fn rank(
    index: &Index,
    apps: Top,
    files: Top,
    besides: Vec<(Candidate, Option<Learning>)>,
    files_first: bool,
    limit: usize,
) -> Vec<(Candidate, Why)> {
    let mut ranked: Vec<Ranked> = apps
        .into_sorted()
        .into_iter()
        .chain(files.into_sorted())
        .map(|candidate| Ranked {
            candidate,
            learning: None,
        })
        .collect();
    let mut at: HashMap<(bool, u32), usize> = ranked
        .iter()
        .enumerate()
        .map(|(at, ranked)| ((ranked.is_file(), ranked.candidate.index), at))
        .collect();
    for (candidate, learning) in besides {
        let item = Ranked {
            candidate,
            learning,
        };
        match at.get(&(item.is_file(), candidate.index)) {
            Some(&found) => {
                let found = &mut ranked[found];
                found.candidate.tier = found.candidate.tier.min(candidate.tier);
                found.learning = found.learning.take().or(item.learning);
            }
            None => {
                at.insert((item.is_file(), candidate.index), ranked.len());
                ranked.push(item);
            }
        }
    }
    // Loose matches only when nothing matched better, unless picked for this
    // very Query.
    if ranked
        .iter()
        .any(|ranked| ranked.candidate.tier < Tier::Loose)
    {
        ranked.retain(|ranked| ranked.candidate.tier < Tier::Loose || ranked.exact().is_some());
    }
    ranked.sort_by(|a, b| order(index, files_first, a, b));
    ranked.truncate(limit);
    explain(ranked, files_first)
}

fn order(index: &Index, files_first: bool, a: &Ranked, b: &Ranked) -> Ordering {
    match (a.exact(), b.exact()) {
        (Some(a_at), Some(b_at)) => {
            return b_at
                .cmp(&a_at)
                .then_with(|| index.usual_order(&a.candidate, &b.candidate));
        }
        (Some(_), None) => return Ordering::Less,
        (None, Some(_)) => return Ordering::Greater,
        (None, None) => {}
    }
    let band = |ranked: &Ranked| {
        if files_first {
            0
        } else {
            ranked.candidate.band()
        }
    };
    // Apps first, or with Affinity for files, files and folders first.
    // (Apps before settings pages and Commands is the usual order's.)
    let later_kind = |ranked: &Ranked| ranked.is_file() != files_first;
    band(a)
        .cmp(&band(b))
        .then(a.candidate.tier.cmp(&b.candidate.tier))
        .then_with(|| b.inherited().cmp(&a.inherited()))
        .then_with(|| match (a.frecency(), b.frecency()) {
            (Some(a), Some(b)) => b.total_cmp(&a),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => Ordering::Equal,
        })
        .then_with(|| later_kind(a).cmp(&later_kind(b)))
        .then_with(|| index.usual_order(&a.candidate, &b.candidate))
}

/// A bit per Tier, for sets of Tiers.
fn bit(tier: Tier) -> u8 {
    1 << tier as u8
}

/// The Tiers an app, settings page or Command can match with and be lifted
/// above every file and folder.
const LIFTED_TIERS: u8 = 0b1111;

/// Why each of the `ranked` candidates is where it is.
fn explain(ranked: Vec<Ranked>, files_first: bool) -> Vec<(Candidate, Why)> {
    // Results picked for this very Query are first because of that alone; the
    // others are compared among themselves.
    let counts = |ranked: &Ranked| ranked.exact().is_none();
    // The Tiers of the files and folders above each place, and of the apps below it.
    let mut file_tiers_above = vec![0u8; ranked.len()];
    let mut seen = 0;
    for (at, ranked) in ranked.iter().enumerate() {
        file_tiers_above[at] = seen;
        if counts(ranked) && ranked.is_file() {
            seen |= bit(ranked.candidate.tier);
        }
    }
    // The Tiers below each place: of apps, settings pages and Commands
    // together; of settings pages and Commands alone; and of files and folders.
    let mut app_tiers_below = vec![0u8; ranked.len()];
    let mut after_app_tiers_below = vec![0u8; ranked.len()];
    let mut file_tiers_below = vec![0u8; ranked.len()];
    let (mut apps, mut after_apps, mut files) = (0, 0, 0);
    for (at, ranked) in ranked.iter().enumerate().rev() {
        app_tiers_below[at] = apps;
        after_app_tiers_below[at] = after_apps;
        file_tiers_below[at] = files;
        if counts(ranked) {
            if ranked.is_file() {
                files |= bit(ranked.candidate.tier);
            } else {
                apps |= bit(ranked.candidate.tier);
                if ranked.candidate.key != APP_KEY {
                    after_apps |= bit(ranked.candidate.tier);
                }
            }
        }
    }
    ranked
        .into_iter()
        .enumerate()
        .map(|(at, ranked)| {
            let tier = ranked.candidate.tier;
            let better = bit(tier) - 1;
            let order = if ranked.exact().is_some() {
                KindOrder::Usual
            } else if !files_first {
                // An app lifted above settings pages, Commands, files and
                // folders that match better, or a settings page or Command
                // lifted above files and folders that do.
                let lifted_above = match ranked.candidate.band() {
                    0 => after_app_tiers_below[at] | file_tiers_below[at],
                    1 => file_tiers_below[at],
                    _ => 0,
                };
                if lifted_above & better != 0 {
                    KindOrder::AppsFirst
                } else {
                    KindOrder::Usual
                }
            } else if ranked.is_file() {
                // Ahead of an app that matches as well, or of one that would
                // have been lifted above it.
                if app_tiers_below[at] & (bit(tier) | LIFTED_TIERS) != 0 {
                    KindOrder::FilesFirst
                } else {
                    KindOrder::Usual
                }
            } else {
                let lifted = bit(tier) & LIFTED_TIERS != 0;
                if file_tiers_above[at] & bit(tier) != 0 || (lifted && file_tiers_above[at] != 0) {
                    KindOrder::FilesFirst
                } else {
                    KindOrder::Usual
                }
            };
            let picked = match &ranked.learning {
                Some(learning) if learning.exact.is_some() => Some(Picked::ThisQuery),
                Some(learning) => learning
                    .inherited
                    .as_ref()
                    .map(|inherited| Picked::ShorterQuery(inherited.query.clone())),
                None => None,
            };
            let why = Why {
                picked,
                opened_before: ranked.learning.is_some(),
                order,
                by_keyword: false,
            };
            (ranked.candidate, why)
        })
        .collect()
}
