//! The exchange-rate cache, specified through its public API against a
//! temporary data directory: it keeps the rates the app downloaded, says when a
//! refresh is due, and keeps the rates it had when a download cannot be read.
//!
//! `fixtures/frankfurter-eur-2026-12-03.json` is a response saved from the
//! source on 3 December 2026: every currency's rate against the euro, central
//! banks' rates blended by Frankfurter.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use ferrolight_answers::{answer, Context, ExchangeRateCache, InstantAnswer, RatesRefused};
use jiff::civil::date;
use jiff::Timestamp;

/// A response from the source, saved on 3 December 2026: each row dated 2 or 3
/// December, with 1.0885 US dollars and 174.78 yen to the euro, and crypto
/// assets and precious metals among the currencies.
const RESPONSE: &[u8] = include_bytes!("fixtures/frankfurter-eur-2026-12-03.json");

/// A folder of its own under the system's temporary folder, removed when dropped.
struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(label: &str) -> TempDir {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "ferrolight-rates-{label}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        TempDir { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// A moment written as jiff prints a timestamp, such as `2026-12-03T09:00:00Z`.
fn at(moment: &str) -> Timestamp {
    moment.parse().expect("a valid timestamp")
}

/// The Instant Answer for a Query, converting with the rates the cache holds.
fn ask(cache: &ExchangeRateCache, query: &str) -> Option<InstantAnswer> {
    let context = Context {
        now: "2026-12-03T10:00:00+05:45[Asia/Kathmandu]".parse().unwrap(),
        exchange_rates: cache.rates().cloned(),
        region: None,
    };
    answer(query, &context)
}

#[test]
fn an_empty_data_directory_holds_no_rates_and_a_refresh_is_due() {
    let data = TempDir::new("empty");

    let cache = ExchangeRateCache::open(data.path());

    assert_eq!(cache.rates(), None);
    assert!(cache.refresh_due(at("2026-12-03T09:00:00Z")));
}

#[test]
fn the_rates_of_a_response_from_the_source_are_used_to_convert_currencies() {
    let data = TempDir::new("accept");
    let mut cache = ExchangeRateCache::open(data.path());

    cache
        .accept(RESPONSE, at("2026-12-03T04:35:59Z"))
        .expect("the saved response is understood");

    // 100 / 1.0885 = 91.8695...
    let converted = ask(&cache, "100 usd to eur").expect("an answer");
    assert_eq!(converted.shown, "91.87 EUR");
    assert_eq!(
        converted.note.as_deref(),
        Some("Exchange rates from 3 Dec 2026 · Frankfurter")
    );
    // 100 × 174.78 yen per euro.
    assert_eq!(
        ask(&cache, "100 eur in jpy").map(|answer| answer.shown),
        Some("17,478.00 JPY".to_string())
    );
}

#[test]
fn a_broken_response_is_refused_and_the_rates_held_before_are_kept() {
    let data = TempDir::new("broken");
    let mut cache = ExchangeRateCache::open(data.path());
    cache.accept(RESPONSE, at("2026-12-03T04:35:59Z")).unwrap();
    let mixed_bases = br#"[{"date":"2026-12-03","base":"EUR","quote":"USD","rate":1.1},
        {"date":"2026-12-03","base":"USD","quote":"JPY","rate":150}]"#;

    for broken in [
        &RESPONSE[..RESPONSE.len() / 2],
        b"<!DOCTYPE html><html><body>502 Bad Gateway</body></html>".as_slice(),
        b"",
        b"[]",
        br#"{"message":"not found"}"#,
        br#"[{"date":"2026-12-03","base":"EUR","quote":"USD","rate":"high"}]"#,
        mixed_bases,
        b"\xFF\xFE[]",
    ] {
        assert!(
            cache.accept(broken, at("2026-12-04T05:00:00Z")).is_err(),
            "{:?} was accepted",
            String::from_utf8_lossy(broken)
        );
    }

    assert_eq!(
        ask(&cache, "100 usd to eur").map(|answer| answer.shown),
        Some("91.87 EUR".to_string())
    );
    assert_eq!(
        ExchangeRateCache::open(data.path())
            .rates()
            .map(|rates| rates.date()),
        Some(date(2026, 12, 3))
    );
}

#[test]
fn a_response_laid_out_or_escaped_differently_is_read_the_same() {
    let data = TempDir::new("layout");
    let mut cache = ExchangeRateCache::open(data.path());
    let response = br#"
        [
          { "date": "2026-12-02", "base": "eur", "quote": "\u0055SD", "rate": 1.0856e0,
            "provider": "ECB", "extra": [null, true, false, {"nested": -0.5}] },
          { "date": "2026-12-02", "base": "EUR", "quote": "XXX", "rate": null },
          { "date": "2026-12-02", "base": "EUR", "quote": "JPY", "rate": 175.17 }
        ]
    "#;

    cache.accept(response, at("2026-12-03T04:35:59Z")).unwrap();

    assert_eq!(
        ask(&cache, "100 usd to eur").map(|answer| answer.shown),
        Some("92.11 EUR".to_string())
    );
    assert_eq!(
        ask(&cache, "100 eur in jpy").map(|answer| answer.shown),
        Some("17,517.00 JPY".to_string())
    );
}

#[test]
fn accepted_rates_are_kept_on_disk_and_held_by_the_next_cache_opened_there() {
    let data = TempDir::new("kept");
    ExchangeRateCache::open(data.path())
        .accept(RESPONSE, at("2026-12-03T04:35:59Z"))
        .unwrap();

    let reopened = ExchangeRateCache::open(data.path());

    assert_eq!(
        reopened.rates().map(|rates| rates.date()),
        Some(date(2026, 12, 3))
    );
    assert_eq!(
        ask(&reopened, "100 usd to eur").map(|answer| answer.shown),
        Some("91.87 EUR".to_string())
    );
}

#[test]
fn a_refresh_is_due_once_the_rates_were_fetched_more_than_a_day_before() {
    let data = TempDir::new("due");
    let mut cache = ExchangeRateCache::open(data.path());

    cache.accept(RESPONSE, at("2026-12-03T04:35:59Z")).unwrap();

    assert!(!cache.refresh_due(at("2026-12-03T04:36:00Z")));
    assert!(!cache.refresh_due(at("2026-12-04T04:35:59Z")));
    assert!(cache.refresh_due(at("2026-12-04T04:36:00Z")));
    // The time of the fetch is kept on disk with the rates.
    let reopened = ExchangeRateCache::open(data.path());
    assert!(!reopened.refresh_due(at("2026-12-04T04:35:59Z")));
    assert!(reopened.refresh_due(at("2026-12-04T04:36:00Z")));
}

/// Rates fetched while the clock was set a year ahead must not wait a year for
/// their next refresh once the clock is put right.
#[test]
fn a_refresh_is_due_when_the_rates_were_fetched_more_than_a_day_after_now() {
    let data = TempDir::new("ahead");
    let mut cache = ExchangeRateCache::open(data.path());

    cache.accept(RESPONSE, at("2027-12-03T04:35:59Z")).unwrap();

    assert!(cache.refresh_due(at("2026-12-03T04:35:59Z")));
    assert!(!cache.refresh_due(at("2027-12-02T05:00:00Z")));
}

#[test]
fn a_data_directory_that_does_not_exist_yet_is_created_when_rates_are_saved() {
    let data = TempDir::new("created");
    let inside = data.path().join("Application Support").join("ferrolight");
    let mut cache = ExchangeRateCache::open(&inside);

    cache.accept(RESPONSE, at("2026-12-03T04:35:59Z")).unwrap();

    assert!(ExchangeRateCache::open(&inside).rates().is_some());
}

#[test]
fn rates_that_cannot_be_saved_are_refused() {
    let data = TempDir::new("unsaved");
    let not_a_folder = data.path().join("a file");
    fs::write(&not_a_folder, b"").unwrap();
    let mut cache = ExchangeRateCache::open(&not_a_folder);

    let refused = cache.accept(RESPONSE, at("2026-12-03T04:35:59Z"));

    assert!(
        matches!(refused, Err(RatesRefused::NotSaved(_))),
        "{refused:?}"
    );
    assert_eq!(cache.rates(), None);
    assert!(cache.refresh_due(at("2026-12-03T04:36:00Z")));
}

#[test]
fn a_damaged_saved_file_is_ignored_and_a_refresh_is_due() {
    let data = TempDir::new("damaged");
    ExchangeRateCache::open(data.path())
        .accept(RESPONSE, at("2026-12-03T04:35:59Z"))
        .unwrap();
    for file in fs::read_dir(data.path()).unwrap() {
        let path = file.unwrap().path();
        let bytes = fs::read(&path).unwrap();
        fs::write(&path, &bytes[..bytes.len() / 2]).unwrap();
    }

    let reopened = ExchangeRateCache::open(data.path());

    assert_eq!(reopened.rates(), None);
    assert!(reopened.refresh_due(at("2026-12-03T04:36:00Z")));
}

#[test]
fn the_currencies_people_convert_every_day_are_converted_with_the_date_and_source_named() {
    let data = TempDir::new("all-rates");
    let mut cache = ExchangeRateCache::open(data.path());

    cache.accept(RESPONSE, at("2026-12-03T05:00:00Z")).unwrap();

    // 100 US dollars at 1.0885 per euro, in each currency at its rate per euro,
    // all of them published on 3 December.
    for (query, shown) in [
        ("100 usd to npr", "14,849.79 NPR"),
        ("100 usd to aed", "367.23 AED"),
        ("100 usd to sar", "374.98 SAR"),
        ("100 usd to pkr", "27,690.40 PKR"),
        ("100 usd to bdt", "12,525.49 BDT"),
        ("100 usd to lkr", "33,270.56 LKR"),
        ("100 usd to vnd", "2,604,869.09 VND"),
        ("100 usd to egp", "5,409.19 EGP"),
        ("100 usd to kes", "13,005.97 KES"),
        ("100 usd to ngn", "137,507.58 NGN"),
    ] {
        let converted = ask(&cache, query).unwrap_or_else(|| panic!("{query} has no answer"));
        assert_eq!(converted.shown, shown, "for {query:?}");
        assert_eq!(
            converted.note.as_deref(),
            Some("Exchange rates from 3 Dec 2026 · Frankfurter"),
            "for {query:?}"
        );
    }
}

#[test]
fn each_currency_keeps_the_date_of_its_own_rate() {
    let data = TempDir::new("own-dates");
    let mut cache = ExchangeRateCache::open(data.path());

    cache.accept(RESPONSE, at("2026-12-03T05:00:00Z")).unwrap();

    // The dram's rate, 391.86 per euro, is from 2 December, a day older than the
    // dollar's: 100 / 1.0885 × 391.86 = 36,000.
    let to_drams = ask(&cache, "100 usd to amd").unwrap();
    assert_eq!(to_drams.shown, "36,000.00 AMD");
    assert_eq!(
        to_drams.note.as_deref(),
        Some("Exchange rates from 2 Dec 2026 · Frankfurter")
    );
}

/// Only currencies are kept: not crypto assets, nor gold, silver, platinum or
/// palladium, which the source also quotes.
#[test]
fn crypto_assets_and_precious_metals_are_left_out() {
    let data = TempDir::new("not-currencies");
    let mut cache = ExchangeRateCache::open(data.path());
    cache.accept(RESPONSE, at("2026-12-03T05:00:00Z")).unwrap();

    for query in ["1 xau to usd", "1 xag to eur", "100 usd to xpt"] {
        assert_eq!(ask(&cache, query), None, "for {query:?}");
    }

    // Crypto rates are published every day of the week; kept, a Sunday's would
    // make Friday's currency rates look two days old.
    let weekend = br#"[
        {"date":"2026-12-04","base":"EUR","quote":"USD","rate":1.09},
        {"date":"2026-12-06","base":"EUR","quote":"BTC","rate":0.0000181},
        {"date":"2026-12-06","base":"EUR","quote":"USDT","rate":1.09},
        {"date":"2026-12-06","base":"EUR","quote":"XAU","rate":0.0003}
    ]"#;
    cache.accept(weekend, at("2026-12-06T12:00:00Z")).unwrap();
    assert_eq!(
        cache.rates().map(|rates| rates.date()),
        Some(date(2026, 12, 4))
    );
}

#[test]
fn a_rate_in_the_response_more_than_a_week_older_than_the_rest_is_named() {
    let data = TempDir::new("old-rate");
    let mut cache = ExchangeRateCache::open(data.path());
    let response = br#"[
        {"date":"2026-12-03","base":"EUR","quote":"USD","rate":1.0885},
        {"date":"2026-11-25","base":"EUR","quote":"NPR","rate":160.0}
    ]"#;

    cache.accept(response, at("2026-12-03T05:00:00Z")).unwrap();

    // 100 / 1.0885 × 160 = 14,699.13...
    let to_rupees = ask(&cache, "100 usd to npr").unwrap();
    assert_eq!(to_rupees.shown, "14,699.13 NPR");
    assert_eq!(
        to_rupees.note.as_deref(),
        Some("Rate for NPR from 25 Nov 2026, older than the others · Frankfurter")
    );
    assert!(to_rupees.uses_old_rate);
    // The dollar's own rate is current: converting with it alone uses no old rate.
    assert!(!ask(&cache, "100 eur to usd").unwrap().uses_old_rate);
}
