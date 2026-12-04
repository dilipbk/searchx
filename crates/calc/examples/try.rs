//! Try the calculator row by hand.
//!
//! ```text
//! cargo run -p searchx-calc --example try -- "120 + 15%" "1password" "=3d"
//! cargo run -p searchx-calc --example try -- --rates "100 EUR to USD"
//! ```
//!
//! `--rates` loads ECB exchange rates, from a cache in the system temp
//! directory or, if that is missing or over six hours old, from the network.
//! With no queries, reads one query per line from stdin.

use searchx_calc::{Calculator, SharedRates};
use searchx_rates::{RateCache, RefreshPolicy, Refreshed};
use std::io::BufRead;

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let calc = if let Some(i) = args.iter().position(|a| a == "--rates") {
        args.remove(i);
        let rates = SharedRates::new();
        let cache = RateCache::new(std::env::temp_dir().join("searchx-try-rates.txt"));
        match searchx_rates::refresh(&cache, &RefreshPolicy::default()) {
            Ok(refreshed) => {
                match &refreshed {
                    Refreshed::Cached(t) => eprintln!("rates {} (cached)", t.date()),
                    Refreshed::Fetched { table, .. } => {
                        eprintln!("rates {} (fetched)", table.date())
                    }
                    Refreshed::Stale { table, error } => {
                        eprintln!("rates {} (stale cache; {error})", table.date())
                    }
                }
                rates.set(refreshed.into_table());
            }
            Err(err) => eprintln!("no rates: {err}"),
        }
        Calculator::with_rates(rates)
    } else {
        Calculator::new()
    };

    let show = |query: &str| match calc.evaluate(query) {
        Some(row) => {
            let mut line = format!("{query:28} → {}", row.display());
            if row.expression != row.query.trim_start_matches('=').trim() {
                line.push_str(&format!("   (evaluated {})", row.expression));
            }
            if let Some(rates) = &row.rates {
                line.push_str(&format!("   [{}]", rates.attribution));
            }
            println!("{line}");
        }
        None => println!("{query:28} · no row"),
    };
    if args.is_empty() {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            show(&line);
        }
    } else {
        args.iter().for_each(|q| show(q));
    }
}
