use searchx_rates::{
    Error, RateCache, RateTable, RefreshPolicy, Refreshed, SharedRates, Source, refresh_with,
};
use std::path::PathBuf;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The ECB feed as published for 2026-12-03 (fetched 2026-12-04).
const ECB_2026_12_03: &str = include_str!("fixtures/eurofxref-daily-2026-12-03.xml");

fn at(secs: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(secs)
}

const T0: u64 = 1_796_400_000;
const HOUR: u64 = 3600;

fn table() -> RateTable {
    RateTable::from_ecb_xml(ECB_2026_12_03, at(T0)).unwrap()
}

fn temp_cache(name: &str) -> RateCache {
    let dir =
        std::env::temp_dir().join(format!("searchx-rates-test-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    RateCache::new(dir.join("nested").join("rates.txt"))
}

#[test]
fn parses_the_ecb_daily_feed() {
    let t = table();
    assert_eq!(t.source(), Source::Ecb);
    assert_eq!(t.date(), "2026-12-03");
    assert_eq!(t.fetched_at(), at(T0));
    assert_eq!(t.per_base("USD"), Some(1.0827));
    assert_eq!(t.per_base("JPY"), Some(173.61));
    assert_eq!(t.per_base("GBP"), Some(0.834));
    assert_eq!(t.per_base("EUR"), Some(1.0));
    assert_eq!(t.per_base("usd"), Some(1.0827));
    assert_eq!(t.per_base("NPR"), None);
    // 29 published currencies plus the base.
    assert_eq!(t.currencies().count(), 30);
}

#[test]
fn accepts_double_quotes_and_other_whitespace() {
    let xml =
        r#"<Cube><Cube time="2026-01-02"><Cube  currency="USD"   rate="1.1" /></Cube></Cube>"#;
    let t = RateTable::from_ecb_xml(xml, at(T0)).unwrap();
    assert_eq!(t.date(), "2026-01-02");
    assert_eq!(t.per_base("USD"), Some(1.1));
}

#[test]
fn rejects_malformed_feeds() {
    let cases = [
        ("", "no date"),
        ("<html>Service unavailable</html>", "no date"),
        ("<Cube time='2026-12-03'></Cube>", "no rates"),
        ("<Cube currency='USD' rate='1.1'/>", "no date"),
        (
            "<Cube time='03/12/2026'><Cube currency='USD' rate='1.1'/>",
            "bad date",
        ),
        (
            "<Cube time='2026-12-03'><Cube currency='USD' rate='abc'/>",
            "bad rate",
        ),
        (
            "<Cube time='2026-12-03'><Cube currency='USD' rate='-1'/>",
            "bad rate",
        ),
        (
            "<Cube time='2026-12-03'><Cube currency='USD' rate='0'/>",
            "bad rate",
        ),
        (
            "<Cube time='2026-12-03'><Cube currency='USD' rate='inf'/>",
            "bad rate",
        ),
        (
            "<Cube time='2026-12-03'><Cube currency='usd' rate='1.1'/>",
            "bad currency",
        ),
        (
            "<Cube time='2026-12-03'><Cube currency='USDX' rate='1.1'/>",
            "bad currency",
        ),
        (
            "<Cube time='2026-12-03'><Cube currency='USD'/>",
            "incomplete",
        ),
        (
            "<Cube time='2026-12-03'><Cube time='2026-12-02'><Cube currency='USD' rate='1'/>",
            "more than one date",
        ),
    ];
    for (xml, expected) in cases {
        match RateTable::from_ecb_xml(xml, at(T0)) {
            Err(Error::Parse(msg)) => assert!(msg.contains(expected), "{xml:?}: {msg}"),
            other => panic!("{xml:?} should fail with {expected:?}, got {other:?}"),
        }
    }
}

#[test]
fn attribution_cites_the_ecb_and_the_date() {
    assert_eq!(
        table().attribution(),
        "Calculated from European Central Bank reference rates of 2026-12-03"
    );
}

#[test]
fn cache_format_round_trips_exactly() {
    let t = table();
    let text = t.to_cache_string();
    assert!(text.starts_with("searchx-rates v1\nsource ecb\ndate 2026-12-03\n"));
    assert_eq!(RateTable::from_cache_string(&text).unwrap(), t);
}

#[test]
fn rejects_corrupt_cache_text() {
    let good = table().to_cache_string();
    let cases = [
        String::new(),
        "searchx-rates v0\n".to_owned(),
        good.replace("source ecb", "source xyz"),
        good.replace("date 2026-12-03", "date yesterday"),
        good.replace(&format!("fetched_at {T0}"), "fetched_at soon"),
        good.replace("EUR 1\n", ""),
        good.replace("USD 1.0827", "USD"),
        good.replace("USD 1.0827", "USD NaN"),
    ];
    for text in cases {
        assert!(
            RateTable::from_cache_string(&text).is_err(),
            "should reject:\n{text}"
        );
    }
}

#[test]
fn cache_file_store_and_load() {
    let cache = temp_cache("store");
    assert!(cache.load().unwrap().is_none());
    cache.store(&table()).unwrap();
    assert_eq!(cache.load().unwrap(), Some(table()));
    let tmp: PathBuf = format!("{}.tmp", cache.path().display()).into();
    assert!(!tmp.exists());
}

#[test]
fn policy_is_due_when_missing_old_or_from_the_future() {
    let policy = RefreshPolicy::default();
    assert_eq!(policy.refresh_after, Duration::from_secs(6 * HOUR));
    let t = table();
    assert!(policy.is_due(None, at(T0)));
    assert!(!policy.is_due(Some(&t), at(T0)));
    assert!(!policy.is_due(Some(&t), at(T0 + 6 * HOUR - 1)));
    assert!(policy.is_due(Some(&t), at(T0 + 6 * HOUR)));
    assert!(policy.is_due(Some(&t), at(T0 - 1)));
}

#[test]
fn refresh_uses_a_fresh_cache_without_fetching() {
    let cache = temp_cache("fresh");
    cache.store(&table()).unwrap();
    let out = refresh_with(&cache, &RefreshPolicy::default(), at(T0 + HOUR), || {
        panic!("should not fetch")
    })
    .unwrap();
    assert!(matches!(out, Refreshed::Cached(_)));
    assert_eq!(out.table(), &table());
}

#[test]
fn refresh_fetches_when_due_and_saves() {
    let cache = temp_cache("due");
    cache.store(&table()).unwrap();
    let later = at(T0 + 7 * HOUR);
    let out = refresh_with(&cache, &RefreshPolicy::default(), later, || {
        Ok(ECB_2026_12_03.replace("1.0827", "1.0900"))
    })
    .unwrap();
    let Refreshed::Fetched { table, cache_error } = out else {
        panic!("expected Fetched");
    };
    assert!(cache_error.is_none());
    assert_eq!(table.per_base("USD"), Some(1.09));
    assert_eq!(table.fetched_at(), later);
    assert_eq!(cache.load().unwrap(), Some(table));
}

#[test]
fn refresh_falls_back_to_a_stale_cache_when_offline() {
    let cache = temp_cache("offline");
    cache.store(&table()).unwrap();
    let out = refresh_with(
        &cache,
        &RefreshPolicy::default(),
        at(T0 + 30 * 24 * HOUR),
        || Err(Error::Fetch("offline".into())),
    )
    .unwrap();
    let Refreshed::Stale { table: t, error } = out else {
        panic!("expected Stale");
    };
    assert_eq!(t, table());
    assert!(error.to_string().contains("offline"));
}

#[test]
fn refresh_treats_a_bad_download_like_being_offline() {
    let cache = temp_cache("bad-download");
    cache.store(&table()).unwrap();
    let out = refresh_with(&cache, &RefreshPolicy::default(), at(T0 + 7 * HOUR), || {
        Ok("<html>captive portal</html>".into())
    })
    .unwrap();
    assert!(matches!(out, Refreshed::Stale { .. }));
    // The good cache is not overwritten.
    assert_eq!(cache.load().unwrap(), Some(table()));
}

#[test]
fn refresh_fails_only_with_no_cache_and_no_network() {
    let cache = temp_cache("nothing");
    let out = refresh_with(&cache, &RefreshPolicy::default(), at(T0), || {
        Err(Error::Fetch("offline".into()))
    });
    assert!(matches!(out, Err(Error::Fetch(_))));
}

#[test]
fn refresh_ignores_a_corrupt_cache_file() {
    let cache = temp_cache("corrupt");
    cache.store(&table()).unwrap();
    std::fs::write(cache.path(), "garbage").unwrap();
    let out = refresh_with(&cache, &RefreshPolicy::default(), at(T0), || {
        Ok(ECB_2026_12_03.to_owned())
    })
    .unwrap();
    assert!(matches!(out, Refreshed::Fetched { .. }));
    assert_eq!(cache.load().unwrap(), Some(table()));
}

#[test]
fn shared_rates_are_seen_by_every_clone() {
    let shared = SharedRates::new();
    let reader = shared.clone();
    assert!(reader.get().is_none());
    shared.set(table());
    assert_eq!(reader.get().unwrap().date(), "2026-12-03");
}

/// Hits the real ECB endpoint. Run with `cargo test -p searchx-rates -- --ignored`.
#[cfg(feature = "fetch")]
#[test]
#[ignore = "needs network access to www.ecb.europa.eu"]
fn live_fetch_from_the_ecb() {
    let xml = searchx_rates::fetch_ecb_daily(searchx_rates::DEFAULT_TIMEOUT).unwrap();
    let t = RateTable::from_ecb_xml(&xml, SystemTime::now()).unwrap();
    assert!(t.per_base("USD").is_some());
    assert!(t.currencies().count() >= 20);
}
