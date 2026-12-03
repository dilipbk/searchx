//! The speed gate: `answer` runs on every keystroke, so every representative
//! Query, answered or not, must take under 2 ms at the median.
//!
//! Ignored by plain `cargo test`; CI runs it in release mode with
//! `cargo test --release -p ferrolight-answers --test speed -- --ignored --nocapture`.

use std::time::{Duration, Instant};

use ferrolight_answers::{answer, Context, ExchangeRates};
use jiff::civil::date;

const RUNS: usize = 51;
const BUDGET: Duration = Duration::from_millis(2);

const QUERIES: &[&str] = &[
    // Answered.
    "12 * 3",
    "1234567 * 2",
    "(2 + 3) * (4 - 1) / 5",
    "sin(pi/4)^2",
    "sqrt(2) + log(1000)",
    "120 + 15%",
    "15% of 80",
    "5 km to miles",
    "100 f to c",
    "1.5 GB in MB",
    "60 mph in km/h",
    "255 to hex",
    "0b1010 + 1",
    "100 usd to eur",
    "€50 in npr",
    "100 usd to nrs",
    "$100 in rupees",
    "100 usd in nepalese rupees",
    "2^100",
    "12 * 3 +",
    "time in Tokyo",
    "3pm PST in Kathmandu",
    "days until 25 dec",
    "today + 30 days",
    // Not answered.
    "safari",
    "visual studio code",
    "42",
    "1password",
    "report.pdf",
    "2026-12-02",
    "+977 98 1234 5678",
    "back to the future",
    "time in nowhere",
];

fn context() -> Context {
    Context {
        now: "2026-12-02T10:00:00+05:45[Asia/Kathmandu]"
            .parse()
            .expect("a valid zoned date-time"),
        exchange_rates: Some(ExchangeRates::new(
            date(2026, 12, 1),
            "EUR",
            [("USD", 1.0625), ("NPR", 147.36), ("JPY", 165.98)],
        )),
        // A Mac in Nepal, as the app passes its region.
        region: Some("NP".to_string()),
    }
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

#[test]
#[ignore = "a release-mode measurement; run by CI"]
fn every_representative_query_is_answered_in_under_two_milliseconds() {
    let context = context();
    // The first Query builds the list of places once.
    answer("time in Tokyo", &context);

    let mut slow = Vec::new();
    println!("{:<28} {:>12} {:>12}  answer", "query", "median", "slowest");
    for query in QUERIES {
        let mut times = Vec::with_capacity(RUNS);
        let mut shown = None;
        for _ in 0..RUNS {
            let start = Instant::now();
            let result = answer(query, &context);
            times.push(start.elapsed());
            shown = result.map(|answer| answer.shown);
        }
        let slowest = *times.iter().max().unwrap();
        let median = median(times);
        println!(
            "{query:<28} {:>12} {:>12}  {}",
            format!("{median:.1?}"),
            format!("{slowest:.1?}"),
            shown.as_deref().unwrap_or("-")
        );
        if median >= BUDGET {
            slow.push((query, median));
        }
    }
    assert!(
        slow.is_empty(),
        "slower than {BUDGET:?} at the median: {slow:?}"
    );
}
