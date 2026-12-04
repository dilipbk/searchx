//! Try the calculator row by hand.
//!
//! ```text
//! cargo run -p searchx-calc --example try -- "120 + 15%" "1password" "=3d"
//! ```
//!
//! With no arguments, reads one query per line from stdin.

use searchx_calc::Calculator;
use std::io::BufRead;

fn main() {
    let calc = Calculator::new();
    let show = |query: &str| match calc.evaluate(query) {
        Some(row) if row.expression != row.query.trim_start_matches('=').trim() => {
            println!(
                "{query:28} → {:32} (evaluated {})",
                row.display(),
                row.expression
            )
        }
        Some(row) => println!("{query:28} → {}", row.display()),
        None => println!("{query:28} · no row"),
    };
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            show(&line);
        }
    } else {
        args.iter().for_each(|q| show(q));
    }
}
