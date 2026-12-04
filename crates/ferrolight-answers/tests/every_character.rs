//! A guard: no Query, whatever characters it holds, makes `answer` panic or hang.
//!
//! Ignored by plain `cargo test` because it takes a while in a debug build; CI
//! runs it in release mode with
//! `cargo test --release -p ferrolight-answers --test every_character -- --ignored --nocapture`.

use std::time::{Duration, Instant};

use ferrolight_answers::{answer, Context, ExchangeRates};
use jiff::civil::date;

/// Far beyond the engine's own budget of about 50 ms of work: a Query this slow hangs.
const HANG: Duration = Duration::from_secs(1);

const RANDOM_QUERIES: usize = 5_000;

fn context() -> Context {
    Context {
        now: "2026-12-02T10:00:00+05:45[Asia/Kathmandu]"
            .parse()
            .expect("a valid zoned date-time"),
        exchange_rates: Some(ExchangeRates::new(
            date(2026, 12, 1),
            "EUR",
            [("USD", 1.0625), ("GBP", 0.84), ("NPR", 147.36)],
        )),
        region: Some("NP".to_string()),
    }
}

/// Answers a Query, failing if that takes as long as a hang. Returns how long it took.
fn answer_in_time(query: &str, context: &Context) -> Duration {
    let start = Instant::now();
    answer(query, context);
    let took = start.elapsed();
    assert!(took < HANG, "{query:?} took {took:?}");
    took
}

/// SplitMix64: a small fixed-seed generator, so every run tries the same Queries.
struct Generator(u64);

impl Generator {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn pick<'a>(&mut self, pieces: &[&'a str]) -> &'a str {
        pieces[(self.next() % pieces.len() as u64) as usize]
    }
}

/// What random Queries are made of: numbers, operators, brackets, units,
/// currencies, conversion words, functions, times and dates.
const PIECES: &[&str] = &[
    "0", "1", "2", "9", "12", "255", "0.5", "1e5", "1,000", "0x1f", "0b101", "99999999", "-", "+",
    "*", "/", "^", "**", "%", "!", "(", ")", " ", " ", " ", ".", ",", "=", "e", "pi", "x", "mod",
    "of", "to", "in", "as", "km", "miles", "f", "c", "kg", "lb", "pounds", "GB", "MB", "hex",
    "binary", "decimal", "base", "usd", "eur", "€", "$", "£", "yen", "sqrt", "sin", "log", "ln",
    "abs", "pm", "am", ":", "3pm", "PST", "Tokyo", "time", "now", "days", "until", "since", "dec",
    "today", "weeks", "é", "क", "文", "\u{0}", "\u{200b}", "🙂", "nrs", "Rs.", "rs", "rupees",
    "nepal", "nepalese", "us", "dollars", "₹", "रु", "us$", "&", "'", "-",
];

#[test]
#[ignore = "slow in a debug build; run in release mode by CI"]
fn no_query_makes_answer_panic_or_hang() {
    let context = context();
    let start = Instant::now();
    let mut slowest = (Duration::ZERO, String::new());
    let mut note = |query: String, took: Duration| {
        if took > slowest.0 {
            slowest = (took, query);
        }
    };

    for c in (0..=u32::from(char::MAX)).filter_map(char::from_u32) {
        for query in [
            c.to_string(),
            format!("1 + {c}"),
            format!("2{c}3"),
            format!("5 {c} to km"),
            format!("time in {c}"),
            format!("days until {c} dec"),
        ] {
            let took = answer_in_time(&query, &context);
            note(query, took);
        }
    }

    let mut generator = Generator(0x5EED);
    for _ in 0..RANDOM_QUERIES {
        let length = 1 + generator.next() % 12;
        let query: String = (0..length).map(|_| generator.pick(PIECES)).collect();
        let took = answer_in_time(&query, &context);
        note(query, took);
    }

    println!(
        "every character and {RANDOM_QUERIES} random Queries in {:.1?}; slowest {:?} in {:.1?}",
        start.elapsed(),
        slowest.1,
        slowest.0
    );
}
