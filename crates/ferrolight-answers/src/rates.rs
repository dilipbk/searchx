//! Exchange rates, as the app hands them over: one table from one day.

use std::collections::BTreeMap;
use std::sync::Arc;

use jiff::civil::Date;

/// Exchange rates published on one date, each given as the units of a currency
/// that one unit of a base currency buys.
#[derive(Debug, Clone, PartialEq)]
pub struct ExchangeRates {
    date: Date,
    /// Units of each currency per unit of the base, by upper-case ISO 4217 code.
    /// Shared, because the engine needs its own handle on every evaluation.
    per_base: Arc<BTreeMap<String, f64>>,
}

impl ExchangeRates {
    /// Rates published on `date`. Each rate is the number of units of that
    /// currency one unit of `base` buys; the base itself is 1. Codes are ISO 4217
    /// in any case. A rate that is not a positive, finite number is left out.
    pub fn new<C: AsRef<str>>(
        date: Date,
        base: &str,
        rates: impl IntoIterator<Item = (C, f64)>,
    ) -> ExchangeRates {
        let mut per_base: BTreeMap<String, f64> = rates
            .into_iter()
            .filter(|(_, rate)| rate.is_finite() && *rate > 0.0)
            .map(|(code, rate)| (code.as_ref().to_ascii_uppercase(), rate))
            .collect();
        per_base.insert(base.to_ascii_uppercase(), 1.0);
        ExchangeRates {
            date,
            per_base: Arc::new(per_base),
        }
    }

    /// The date the rates were published.
    pub fn date(&self) -> Date {
        self.date
    }

    /// The units of a currency one unit of the base buys.
    pub(crate) fn rate(&self, code: &str) -> Option<f64> {
        self.per_base.get(&code.to_ascii_uppercase()).copied()
    }

    /// True when the table has a rate for this code, in any case.
    pub(crate) fn has(&self, code: &str) -> bool {
        self.rate(code).is_some()
    }
}
