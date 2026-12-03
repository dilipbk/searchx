//! Exchange rates, as the app hands them over: one table, each rate with the
//! date it was published.

use std::collections::BTreeMap;
use std::sync::Arc;

use jiff::civil::Date;

/// Exchange rates, each given as the units of a currency that one unit of a
/// base currency buys, and dated by the day it was published.
#[derive(Debug, Clone, PartialEq)]
pub struct ExchangeRates {
    /// The date of the newest rate; the base currency's own date.
    newest: Date,
    /// Each currency's rate and date, by upper-case ISO 4217 code. Shared,
    /// because the engine needs its own handle on every evaluation.
    per_base: Arc<BTreeMap<String, (f64, Date)>>,
    /// Who published the rates, named in the note under converted money.
    source: Option<Arc<str>>,
}

impl ExchangeRates {
    /// Rates all published on `date`. Each rate is the number of units of that
    /// currency one unit of `base` buys; the base itself is 1. Codes are ISO 4217
    /// in any case. A rate that is not a positive, finite number is left out.
    pub fn new<C: AsRef<str>>(
        date: Date,
        base: &str,
        rates: impl IntoIterator<Item = (C, f64)>,
    ) -> ExchangeRates {
        ExchangeRates::from_dated(
            date,
            base,
            rates.into_iter().map(|(code, rate)| (code, rate, date)),
        )
    }

    /// Rates each published on its own date, as `(code, rate, date)`: the
    /// number of units of that currency one unit of `base` bought that day. The
    /// base itself is 1 on every day, so it counts as current as the newest
    /// rate. Codes are ISO 4217 in any case; a rate that is not a positive,
    /// finite number is left out. Nothing when no rate is left.
    pub fn dated<C: AsRef<str>>(
        base: &str,
        rates: impl IntoIterator<Item = (C, f64, Date)>,
    ) -> Option<ExchangeRates> {
        let rates: Vec<(C, f64, Date)> = rates
            .into_iter()
            .filter(|(_, rate, _)| usable(*rate))
            .collect();
        let newest = rates.iter().map(|(_, _, date)| *date).max()?;
        Some(ExchangeRates::from_dated(newest, base, rates))
    }

    fn from_dated<C: AsRef<str>>(
        newest: Date,
        base: &str,
        rates: impl IntoIterator<Item = (C, f64, Date)>,
    ) -> ExchangeRates {
        let mut per_base: BTreeMap<String, (f64, Date)> = rates
            .into_iter()
            .filter(|(_, rate, _)| usable(*rate))
            .map(|(code, rate, date)| (code.as_ref().to_ascii_uppercase(), (rate, date)))
            .collect();
        per_base.insert(base.to_ascii_uppercase(), (1.0, newest));
        ExchangeRates {
            newest,
            per_base: Arc::new(per_base),
            source: None,
        }
    }

    /// The same rates, credited to `source` (such as "Frankfurter") in the note
    /// under every answer that converts with them.
    pub fn with_source(self, source: &str) -> ExchangeRates {
        ExchangeRates {
            source: Some(Arc::from(source)),
            ..self
        }
    }

    /// Who published the rates, if the table says.
    pub fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }

    /// The date of the newest rate.
    pub fn date(&self) -> Date {
        self.newest
    }

    /// The units of a currency one unit of the base buys.
    pub(crate) fn rate(&self, code: &str) -> Option<f64> {
        self.per_base
            .get(&code.to_ascii_uppercase())
            .map(|&(rate, _)| rate)
    }

    /// The date a currency's rate was published; for the base, the newest date.
    pub(crate) fn date_of(&self, code: &str) -> Option<Date> {
        self.per_base
            .get(&code.to_ascii_uppercase())
            .map(|&(_, date)| date)
    }

    /// True when the table has a rate for this code, in any case.
    pub(crate) fn has(&self, code: &str) -> bool {
        self.rate(code).is_some()
    }
}

/// Whether a rate is a positive, finite number.
fn usable(rate: f64) -> bool {
    rate.is_finite() && rate > 0.0
}
