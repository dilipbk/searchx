//! Bounded selection: the best `limit` candidates seen so far, without sorting every match.

use crate::files::FILE_KEY;
use crate::{Index, Tier, APP_KEY};

/// The worst Tier an app can match with and still rank above every settings
/// page, Command, file and folder; and a settings page or Command above every
/// file and folder.
const APPS_FIRST_DOWN_TO: Tier = Tier::Initials;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Candidate {
    pub tier: Tier,
    /// The Item's place within its band and Tier before its length counts: apps
    /// first, then settings pages and Commands, then files and folders, most
    /// recently modified first. Lower is better.
    pub key: u64,
    /// The number of characters in the folded name.
    pub length: u32,
    pub index: u32,
}

impl Candidate {
    /// The band the candidate ranks in, before its Tier counts: 0 for an app that
    /// matches by its name, a prefix, the start of a word or its initials, which
    /// ranks above everything else; 1 for a settings page or Command that
    /// matches so, which ranks above every file and folder; 2 for everything
    /// else.
    #[inline]
    pub fn band(&self) -> u8 {
        if self.key & FILE_KEY != 0 || self.tier > APPS_FIRST_DOWN_TO {
            2
        } else if self.key == APP_KEY {
            0
        } else {
            1
        }
    }
}

/// Holds at most `limit` candidates, best first, and never a Loose one beside a
/// better one: once a better candidate is seen, Loose ones are dropped and refused.
/// It can also be told to refuse them when a better one is kept by another Top
/// it will be merged with ([`Top::refuse_loose`]).
///
/// The shortcuts that let a scan skip work ([`Top::worst_kept_tier`] and
/// [`Top::worst_tier_worth_checking`]) assume a better Tier always ranks first,
/// which holds among the apps alone, among the settings pages and Commands
/// alone, and among the files and folders alone. A Top is therefore filled from
/// one of these only; Tops are combined with [`Top::merge`], which uses the
/// full order.
pub(crate) struct Top {
    limit: usize,
    best: Vec<Candidate>,
    /// Whether Loose candidates are refused even while nothing better is kept,
    /// because a better candidate is known to be kept elsewhere.
    refuses_loose: bool,
}

impl Top {
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            // Reserve for a typical list of Results; a larger limit grows as matches arrive.
            best: Vec::with_capacity(limit.min(64) + 1),
            refuses_loose: false,
        }
    }

    /// Whether a candidate better than Loose is kept.
    pub fn keeps_better_than_loose(&self) -> bool {
        self.best
            .first()
            .is_some_and(|best| best.tier < Tier::Loose)
    }

    #[cfg(test)]
    pub fn refuses_or_better(&self) -> bool {
        self.refuses_loose || self.keeps_better_than_loose()
    }

    /// Drops any Loose candidates kept and refuses more, for when a candidate
    /// better than Loose is kept by another Top this one will be merged with.
    pub fn refuse_loose(&mut self) {
        if !self.keeps_better_than_loose() {
            self.best.clear();
        }
        self.refuses_loose = true;
    }

    /// The Tier of the worst candidate kept once full, or Loose while there is room.
    #[inline]
    pub fn worst_kept_tier(&self) -> Tier {
        match self.best.last() {
            Some(worst) if self.best.len() == self.limit => worst.tier,
            _ => Tier::Loose,
        }
    }

    /// The worst Tier a new candidate with this `key` and `length` could have and
    /// still be kept, or `None` when it cannot be kept whatever its Tier.
    pub fn worst_tier_worth_checking(&self, key: u64, length: u32) -> Option<Tier> {
        match self.best.last() {
            Some(worst) if self.best.len() == self.limit => {
                if (key, length) > (worst.key, worst.length) {
                    // A candidate that would rank after the worst kept one within a
                    // Tier must beat it on Tier alone.
                    worst.tier.better()
                } else {
                    Some(worst.tier)
                }
            }
            // Nothing Loose is kept beside a better candidate, so the worst kept
            // being better than Loose means a better one is kept and a Loose one
            // would only be refused.
            Some(worst) if worst.tier < Tier::Loose => Some(Tier::Substring),
            _ if self.refuses_loose => Some(Tier::Substring),
            _ => Some(Tier::Loose),
        }
    }

    /// Keeps `candidate` if it is among the best `limit` seen so far.
    /// A Loose candidate is refused once a better one is kept, and a better one drops
    /// every Loose one kept.
    pub fn offer(&mut self, candidate: Candidate, index: &Index) -> bool {
        if candidate.tier == Tier::Loose && self.refuses_loose {
            return false;
        }
        match self.best.first() {
            Some(best) if candidate.tier == Tier::Loose && best.tier < Tier::Loose => return false,
            // Everything kept is Loose, since a better candidate would be first.
            Some(best) if candidate.tier < Tier::Loose && best.tier == Tier::Loose => {
                self.best.clear();
            }
            _ => {}
        }
        if self.best.len() == self.limit {
            match self.best.last() {
                Some(worst) if index.order(&candidate, worst).is_lt() => {}
                _ => return false,
            }
        }
        let at = self
            .best
            .partition_point(|kept| index.order(kept, &candidate).is_lt());
        self.best.insert(at, candidate);
        self.best.truncate(self.limit);
        true
    }

    pub fn merge(mut self, other: Top, index: &Index) -> Top {
        for candidate in other.best {
            self.offer(candidate, index);
        }
        self
    }

    pub fn into_sorted(self) -> Vec<Candidate> {
        self.best
    }
}
