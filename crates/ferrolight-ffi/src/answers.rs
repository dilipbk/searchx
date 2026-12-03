//! Instant Answers joined to search: the answer a Query has, put before the
//! Items the core finds for it, and the exchange rates it converts with.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, RwLock};
use std::time::SystemTime;

use ferrolight_answers::{answer, Context, ExchangeRateCache, ExchangeRates};
use jiff::{Timestamp, ZonedDateTime};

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

/// An answer Result: what is shown, what is copied, the note beside it, and the
/// Query it answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AnswerRow {
    pub shown: String,
    pub copied: String,
    pub note: String,
    pub query: String,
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

    /// Keeps the exchange rates in `directory` from now on, loading those saved there.
    pub fn set_data_directory(&self, directory: &Path) {
        let mut cache = lock(&self.cache);
        let opened = ExchangeRateCache::open(directory);
        self.set_rates(opened.rates().cloned());
        *cache = Some(opened);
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

    /// The answer Results that come first for `query`: its Instant Answer, if it
    /// has one.
    pub fn rows(&self, query: &str) -> Vec<AnswerRow> {
        let query = query.trim();
        // A clock outside what can be written as a date gives no "now", and so
        // no answer; the Items are still found.
        let Ok(now) = ZonedDateTime::try_from(SystemTime::now()) else {
            return Vec::new();
        };
        let context = Context {
            now,
            exchange_rates: self.rates(),
        };
        answer(query, &context)
            .map(|answer| AnswerRow {
                shown: answer.shown,
                copied: answer.copied,
                note: answer.note.unwrap_or_default(),
                query: query.to_string(),
            })
            .into_iter()
            .collect()
    }
}
