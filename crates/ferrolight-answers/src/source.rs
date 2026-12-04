//! Reading a response from the exchange-rate source: Frankfurter's `/v2/rates`,
//! central banks' and other official sources' rates, blended by Frankfurter.
//!
//! The response is a JSON array with one object per currency, such as
//! `{"date":"2026-12-03","base":"EUR","quote":"USD","rate":1.0885}`: the units
//! of `quote` that one unit of `base` bought on `date`. Each currency has its
//! own date, as each source publishes on its own days.

use ferrolight_json::Value;
use jiff::civil::Date;

use crate::ExchangeRates;

/// The source's name, as the note under converted money credits it.
pub(crate) const SOURCE: &str = "Frankfurter";

/// The largest response read; the source's is about 13 KB.
const MAX_RESPONSE: usize = 1 << 20;

/// How deeply arrays and objects may nest; the source's nest two deep.
const MAX_DEPTH: usize = 8;

/// The exchange rates in a response from the source, or nothing if the bytes
/// are not such a response.
///
/// Every entry must have the same base currency. Only [`CURRENCIES`] are kept:
/// the source also quotes crypto assets and precious metals, which are left
/// out. An entry without a date or a positive rate is left out too, and the
/// response is refused if no other currency remains. Each rate keeps its own
/// date.
pub(crate) fn exchange_rates(response: &[u8]) -> Option<ExchangeRates> {
    if response.len() > MAX_RESPONSE {
        return None;
    }
    let Value::Array(entries) = ferrolight_json::read(response, MAX_DEPTH)? else {
        return None;
    };
    let mut base: Option<String> = None;
    let mut rates = Vec::with_capacity(entries.len());
    for entry in &entries {
        let Value::Object(fields) = entry else {
            return None;
        };
        let field = |name: &str| fields.iter().find(|(key, _)| key == name).map(|(_, v)| v);
        let Some(Value::String(entry_base)) = field("base") else {
            return None;
        };
        let entry_base = entry_base.to_ascii_uppercase();
        if !is_code(&entry_base) || base.as_ref().is_some_and(|base| *base != entry_base) {
            return None;
        }
        base = Some(entry_base.clone());
        let (
            Some(Value::String(entry_date)),
            Some(Value::String(quote)),
            Some(&Value::Number(rate)),
        ) = (field("date"), field("quote"), field("rate"))
        else {
            continue;
        };
        let Ok(entry_date) = entry_date.parse::<Date>() else {
            continue;
        };
        let quote = quote.to_ascii_uppercase();
        if !CURRENCIES.contains(&quote.as_str())
            || quote == entry_base
            || !(rate.is_finite() && rate > 0.0)
        {
            continue;
        }
        rates.push((quote, rate, entry_date));
    }
    Some(ExchangeRates::dated(&base?, rates)?.with_source(SOURCE))
}

/// The ISO 4217 codes of the currencies in use: what a person converts money
/// between. Left out are ISO's codes for precious metals (XAU, XAG, XPT, XPD),
/// funds, units of account and testing, and every crypto asset, whatever its
/// code (BTC, ETH, SOL, USDT, ...).
pub(crate) const CURRENCIES: &[&str] = &[
    "AED", "AFN", "ALL", "AMD", "ANG", "AOA", "ARS", "AUD", "AWG", "AZN", "BAM", "BBD", "BDT",
    "BGN", "BHD", "BIF", "BMD", "BND", "BOB", "BRL", "BSD", "BTN", "BWP", "BYN", "BZD", "CAD",
    "CDF", "CHF", "CLP", "CNY", "COP", "CRC", "CUP", "CVE", "CZK", "DJF", "DKK", "DOP", "DZD",
    "EGP", "ERN", "ETB", "EUR", "FJD", "FKP", "GBP", "GEL", "GHS", "GIP", "GMD", "GNF", "GTQ",
    "GYD", "HKD", "HNL", "HTG", "HUF", "IDR", "ILS", "INR", "IQD", "IRR", "ISK", "JMD", "JOD",
    "JPY", "KES", "KGS", "KHR", "KMF", "KPW", "KRW", "KWD", "KYD", "KZT", "LAK", "LBP", "LKR",
    "LRD", "LSL", "LYD", "MAD", "MDL", "MGA", "MKD", "MMK", "MNT", "MOP", "MRU", "MUR", "MVR",
    "MWK", "MXN", "MYR", "MZN", "NAD", "NGN", "NIO", "NOK", "NPR", "NZD", "OMR", "PAB", "PEN",
    "PGK", "PHP", "PKR", "PLN", "PYG", "QAR", "RON", "RSD", "RUB", "RWF", "SAR", "SBD", "SCR",
    "SDG", "SEK", "SGD", "SHP", "SLE", "SOS", "SRD", "SSP", "STN", "SVC", "SYP", "SZL", "THB",
    "TJS", "TMT", "TND", "TOP", "TRY", "TTD", "TWD", "TZS", "UAH", "UGX", "USD", "UYU", "UZS",
    "VED", "VES", "VND", "VUV", "WST", "XAF", "XCD", "XCG", "XOF", "XPF", "YER", "ZAR", "ZMW",
    "ZWG",
];

/// Whether `text` reads as a currency code: a few ASCII letters.
fn is_code(text: &str) -> bool {
    (3..=5).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_alphabetic())
}
