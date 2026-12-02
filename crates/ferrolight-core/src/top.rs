//! Bounded selection: the best `limit` candidates seen so far, without sorting every match.

use crate::{Core, Tier};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Candidate {
    pub tier: Tier,
    /// The number of characters in the folded name.
    pub length: u32,
    pub index: u32,
}

/// Holds at most `limit` candidates, best first.
pub(crate) struct Top {
    limit: usize,
    best: Vec<Candidate>,
}

impl Top {
    pub fn new(limit: usize) -> Self {
        Self {
            limit,
            // Reserve for a typical list of Results; a larger limit grows as matches arrive.
            best: Vec::with_capacity(limit.min(64) + 1),
        }
    }

    /// The Tier of the worst candidate kept once full, or Loose while there is room.
    #[inline]
    pub fn worst_kept_tier(&self) -> Tier {
        match self.best.last() {
            Some(worst) if self.best.len() == self.limit => worst.tier,
            _ => Tier::Loose,
        }
    }

    /// The worst Tier a new candidate of `length` characters could have and still
    /// be kept, or `None` when it cannot be kept whatever its Tier.
    pub fn worst_tier_worth_checking(&self, length: u32) -> Option<Tier> {
        match self.best.last() {
            Some(worst) if self.best.len() == self.limit => {
                if length > worst.length {
                    // A longer name must beat the worst kept candidate on Tier alone.
                    worst.tier.better()
                } else {
                    Some(worst.tier)
                }
            }
            _ => Some(Tier::Loose),
        }
    }

    /// Keeps `candidate` if it is among the best `limit` seen so far.
    pub fn offer(&mut self, candidate: Candidate, core: &Core) {
        if self.best.len() == self.limit {
            match self.best.last() {
                Some(worst) if core.order(&candidate, worst).is_lt() => {}
                _ => return,
            }
        }
        let at = self
            .best
            .partition_point(|kept| core.order(kept, &candidate).is_lt());
        self.best.insert(at, candidate);
        self.best.truncate(self.limit);
    }

    pub fn merge(mut self, other: Top, core: &Core) -> Top {
        for candidate in other.best {
            self.offer(candidate, core);
        }
        self
    }

    pub fn into_sorted(self) -> Vec<Candidate> {
        self.best
    }
}
