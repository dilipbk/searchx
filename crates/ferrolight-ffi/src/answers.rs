//! Instant Answers joined to search: the answer a Query has, put before the
//! Items the core finds for it, the exchange rates it converts with, and the
//! calculations recalled by the Query `=`.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, RwLock};
use std::time::SystemTime;

use ferrolight_answers::{answer, Context, ExchangeRateCache, ExchangeRates};
use jiff::{Timestamp, ZonedDateTime};

use crate::history::{Calculation, History};

/// The Query that recalls past calculations instead of searching.
const RECALL: &str = "=";

/// What the Query `=` shows while no calculation is kept: a notice, an answer
/// Result with nothing to copy, saying how the history fills up.
const NO_CALCULATIONS: &str = "No calculations yet";
/// Names the key as its own keyboard does: Return on a Mac, Enter elsewhere.
const HOW_CALCULATIONS_ARE_KEPT: &str = if cfg!(target_os = "macos") {
    "Press Return on an answer to keep it here"
} else {
    "Press Enter on an answer to keep it here"
};

/// The longest Query or answer a calculation is recorded with, in bytes.
const MAX_RECORDED: usize = 4096;

/// Whether `query` recalls past calculations: `=` alone, spaces around it
/// ignored. Such a Query finds no Items.
pub(crate) fn recalls(query: &str) -> bool {
    query.trim() == RECALL
}

/// The system clock's time, unless it is set outside what can be written as a date.
fn now() -> Option<Timestamp> {
    Timestamp::try_from(SystemTime::now()).ok()
}

/// Locks `mutex`. A panic while it was held leaves its value whole, since every
/// change to it is a single assignment.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// An answer Result: what is shown, what is copied, the note beside it, the
/// Query it answers, the text shown more quietly before it (for a recalled
/// calculation, its Query and an equals sign), and whether it may be drawn in
/// the search field after the Query instead of as a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AnswerRow {
    pub shown: String,
    pub copied: String,
    pub note: String,
    pub query: String,
    pub lead: String,
    pub may_show_in_field: bool,
}

/// What Instant Answers are computed from besides the Query, safe to use from
/// many threads at once. A search never waits for a file to be written: it reads
/// a copy of the exchange rates, swapped in once new ones are saved.
#[derive(Debug, Default)]
pub(crate) struct Answers {
    /// The exchange-rate cache, once a data directory to keep it in is set;
    /// locked while new rates are saved.
    cache: Mutex<Option<ExchangeRateCache>>,
    /// The rates searches convert with: the cache's, copied.
    rates: RwLock<Option<ExchangeRates>>,
    /// The calculation history, once a data directory to keep it in is set.
    history: Mutex<Option<History>>,
    /// The region the computer is set to, as an upper-case ISO 3166 code, once
    /// the interface has said.
    region: RwLock<Option<String>>,
}

impl Answers {
    fn set_rates(&self, rates: Option<ExchangeRates>) {
        *self
            .rates
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = rates;
    }

    /// The exchange rates searches convert with, if any.
    fn rates(&self) -> Option<ExchangeRates> {
        self.rates
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Reads currency names several currencies share as those of `region`, an
    /// ISO 3166 code of two ASCII letters in any case, from now on; an empty
    /// `region` clears it. False, changing nothing, for anything else.
    pub fn set_region(&self, region: &str) -> bool {
        let region = match region.len() {
            0 => None,
            2 if region.bytes().all(|b| b.is_ascii_alphabetic()) => {
                Some(region.to_ascii_uppercase())
            }
            _ => return false,
        };
        *self
            .region
            .write()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = region;
        true
    }

    fn region(&self) -> Option<String> {
        self.region
            .read()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }

    /// Keeps the exchange rates and the calculation history in `directory` from
    /// now on, loading those saved there.
    pub fn set_data_directory(&self, directory: &Path) {
        let mut cache = lock(&self.cache);
        let opened = ExchangeRateCache::open(directory);
        self.set_rates(opened.rates().cloned());
        *cache = Some(opened);
        // Read under the lock, so no calculation is being recorded meanwhile.
        let mut history = lock(&self.history);
        *history = Some(History::open(directory));
    }

    /// Records that `answer` was copied for the calculation `query`, newest
    /// first. False, changing nothing, without a data directory, for a blank or
    /// overlong Query or answer, or if the history could not be saved.
    pub fn record(&self, query: &str, answer: &str) -> bool {
        let query = query.trim();
        if query.is_empty()
            || answer.trim().is_empty()
            || query.len() > MAX_RECORDED
            || answer.len() > MAX_RECORDED
        {
            return false;
        }
        let mut history = lock(&self.history);
        let Some(history) = history.as_mut() else {
            return false;
        };
        history
            .record(Calculation {
                query: query.to_string(),
                answer: answer.to_string(),
            })
            .is_ok()
    }

    /// Forgets every recorded calculation. True once forgotten, in memory and on
    /// disk, or when there is no data directory and so nothing to forget.
    pub fn clear(&self) -> bool {
        match lock(&self.history).as_mut() {
            Some(history) => history.clear().is_ok(),
            None => true,
        }
    }

    /// The past calculations as answer Results, newest first: each shows its
    /// answer, led by "Query =", and copies the answer. With none kept, one
    /// notice instead, with nothing to copy, saying how the history fills up.
    /// None is drawn in the search field.
    fn recalled(&self) -> Vec<AnswerRow> {
        let history = lock(&self.history);
        let calculations = history.as_ref().map_or(&[][..], History::calculations);
        if calculations.is_empty() {
            return vec![AnswerRow {
                shown: NO_CALCULATIONS.to_string(),
                copied: String::new(),
                note: HOW_CALCULATIONS_ARE_KEPT.to_string(),
                query: RECALL.to_string(),
                lead: String::new(),
                may_show_in_field: false,
            }];
        }
        calculations
            .iter()
            .map(|calculation| AnswerRow {
                shown: calculation.answer.clone(),
                copied: calculation.answer.clone(),
                note: String::new(),
                query: calculation.query.clone(),
                lead: format!("{} =", calculation.query),
                // A row, where its Query is read before it.
                may_show_in_field: false,
            })
            .collect()
    }

    /// Whether the app should download the exchange rates now; never without a
    /// data directory to keep them in, nor while the clock cannot be read.
    pub fn exchange_rates_due(&self) -> bool {
        let Some(now) = now() else {
            return false;
        };
        lock(&self.cache)
            .as_ref()
            .is_some_and(|cache| cache.refresh_due(now))
    }

    /// Takes the body of a response from the exchange-rate source, fetched now.
    /// True once its rates are saved in the data directory and used; false,
    /// keeping the rates held before, if there is no data directory, the bytes
    /// are not exchange rates or they could not be saved.
    pub fn accept_exchange_rates(&self, response: &[u8]) -> bool {
        let Some(now) = now() else {
            return false;
        };
        let mut cache = lock(&self.cache);
        let Some(cache) = cache.as_mut() else {
            return false;
        };
        if cache.accept(response, now).is_err() {
            return false;
        }
        self.set_rates(cache.rates().cloned());
        true
    }

    /// The answer Results that come first for `query`: the past calculations
    /// if it [`recalls`] them, or else its Instant Answer, if it has one, which
    /// may be drawn in the search field unless it converts money at an old
    /// exchange rate.
    pub fn rows(&self, query: &str) -> Vec<AnswerRow> {
        if recalls(query) {
            return self.recalled();
        }
        let query = query.trim();
        // A clock outside what can be written as a date gives no "now", and so
        // no answer; the Items are still found.
        let Ok(now) = ZonedDateTime::try_from(SystemTime::now()) else {
            return Vec::new();
        };
        let context = Context {
            now,
            exchange_rates: self.rates(),
            region: self.region(),
        };
        answer(query, &context)
            .map(|answer| AnswerRow {
                shown: answer.shown,
                copied: answer.copied,
                note: answer.note.unwrap_or_default(),
                query: query.to_string(),
                lead: String::new(),
                // One converted at an old exchange rate is a row, where the
                // note that says so is read in full.
                may_show_in_field: !answer.uses_old_rate,
            })
            .into_iter()
            .collect()
    }
}
