//! End-to-end behaviour of the calculator row, against the real fend-core.
//!
//! Cases come from the launcher research addendum (sections C5 and C8).

use searchx_calc::{CalcRow, Calculator, Deadline};
use std::time::Duration;

fn row(query: &str) -> Option<CalcRow> {
    Calculator::new().evaluate(query)
}

fn value(query: &str) -> Option<String> {
    row(query).map(|r| r.display())
}

#[track_caller]
fn shows(query: &str, expected: &str) {
    assert_eq!(value(query).as_deref(), Some(expected), "query {query:?}");
}

#[track_caller]
fn hidden(query: &str) {
    assert_eq!(value(query), None, "query {query:?} should not show a row");
}

#[test]
fn plain_arithmetic() {
    shows("1 + 2", "3");
    shows("(2 + 3) * 4", "20");
    shows("10-3", "7");
    shows("1,000 + 1", "1001");
    shows("2^10", "1024");
    shows("10!", "3628800");
    shows("5 % 2", "1");
    shows("1 << 4", "16");
    shows("0xFF + 0b1010", "0x109");
}

#[test]
fn unicode_operators() {
    shows("2 × 3", "6");
    shows("6 ÷ 4", "1.5");
    shows("5 − 2", "3");
}

#[test]
fn approximate_results_are_marked() {
    let r = row("1/3").unwrap();
    assert!(r.approximate);
    assert_eq!(r.value, "0.3333333333");
    assert_eq!(r.display(), "≈ 0.3333333333");
}

#[test]
fn functions_and_constants() {
    shows("sqrt(16)", "4");
    shows("ln(10)", "≈ 2.3025850930");
    shows("pi * 2", "≈ 6.2831853072");
    shows("abs(-3)", "3");
}

#[test]
fn units_and_conversions() {
    shows("5 km to miles", "≈ 3.1068559612 miles");
    shows("1 inch to cm", "2.54 cm");
    shows("1 GB to MB", "1000 MB");
    shows("60 mph * 2.5 hours to km", "241.4016 km");
    shows("100 °F to °C", "≈ 37.7777777778 °C");
    shows("255 to hex", "ff");
}

// Section C3/C5: fend reads `%` as 0.01, so `120 + 15%` is 120.15.
#[test]
fn percent_adds_to_the_left_operand() {
    shows("120 + 15%", "138");
    shows("120 - 15%", "102");
    shows("100 + 10% + 10%", "121");
    shows("120 + 15% + 3", "141");
    shows("(100 + 10%) * 2", "220");
    shows("50 kg + 10%", "55 kg");
}

#[test]
fn percent_elsewhere_means_hundredths() {
    shows("120 * 15%", "18");
    shows("15% of 120", "18");
    shows("50%", "0.5");
}

// Section C3: fend parses `sin(pi/4)^2` as `sin((pi/4)^2)`.
#[test]
fn function_power_binds_to_the_call() {
    shows("sin(pi/4)^2", "≈ 0.5");
    shows("sin(pi/4)^2 + cos(pi/4)^2", "≈ 1.0000000000");
}

// Section C5: these all evaluate in every engine, but should not show a row.
#[test]
fn engine_ok_is_not_enough() {
    hidden("42");
    hidden("3d");
    hidden("2026-12-02");
    hidden("1e10");
    hidden("123456");
}

// Section C8: reported false positives in other launchers.
#[test]
fn reported_false_positives_are_hidden() {
    hidden("1password");
    hidden("v1.2.3");
    hidden("1.2.3");
    hidden("192.168.1.1");
    hidden("hello world");
    hidden("SDL_VIDEODRIVER=");
    hidden("GNUPGHOME=x11");
    hidden("ασδφ");
    hidden("2024-05");
    hidden("2024-0");
    hidden("12-2025");
    hidden("555-1234");
    hidden("555-123-4567");
    hidden("todo.org");
    hidden("model.pt");
}

#[test]
fn incomplete_input_shows_nothing() {
    hidden("");
    hidden("   ");
    hidden("3 +");
    hidden("=");
}

#[test]
fn equals_forces_evaluation() {
    let r = row("=42").unwrap();
    assert!(r.forced);
    assert_eq!(r.value, "42");

    let r = row("= 2026-12-02").unwrap();
    assert_eq!(r.value, "2012");

    shows("=3d", "3 d");
    // Forced results skip the preview length limit.
    shows(
        "=2^200",
        "1606938044258990275541962092341162602522202993782792835301376",
    );
}

#[test]
fn row_records_what_was_evaluated() {
    let r = row(" 120 + 15% ").unwrap();
    assert_eq!(r.query, "120 + 15%");
    assert_eq!(r.expression, "(120) * (1 + 15/100)");
    assert!(!r.forced);
}

#[test]
fn an_expired_deadline_stops_evaluation() {
    let calc = Calculator::new();
    let expired = Deadline(std::time::Instant::now() - Duration::from_secs(1));
    assert_eq!(calc.evaluate_with_interrupt("1 + 2", &expired), None);
    let generous = Deadline::after(Duration::from_secs(10));
    assert!(calc.evaluate_with_interrupt("1 + 2", &generous).is_some());
}

#[test]
fn calculator_is_shareable_across_threads() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Calculator>();
}

#[test]
fn odd_input_never_panics() {
    let calc = Calculator::new();
    let inputs = [
        "%",
        "%%",
        "+%",
        "-%",
        "(%)",
        "()",
        ")(",
        "((",
        "))",
        "(((1)))^2",
        "f()^2",
        "^",
        "**",
        "1 +- 2%",
        "1 -- 2%",
        "1 + + 2%",
        "e-5",
        "1e-",
        "1e+5%",
        "0x",
        "0b2",
        "0o9 + 1",
        ",",
        ",,1",
        "1,",
        "max(,)",
        "°",
        "°C",
        "1 °",
        "√",
        "√4",
        "√ + 1",
        "µs + 1",
        "π",
        "2π",
        "\u{E000} + 1",
        "(\u{E000})^2",
        "1 << 2 >> 3 + 4%",
        "🙂 + 1",
        "1 + 🙂",
        "a(1)^2(2)^3",
        "sin(sin(sin(1)^2)^2)^2",
        "1 + 10% to",
        "to + 10%",
        " to 10%",
        "100 + 10%, 5",
        "=",
        "==",
        "= =",
        "=(",
        "=1 +",
        "=%",
    ];
    for input in inputs {
        let _ = calc.evaluate(input);
        let _ = searchx_calc::rewrite::rewrite(input);
        let _ = searchx_calc::gate::looks_like_math(input);
    }
}

mod currency {
    use searchx_calc::{Calculator, RateTable, SharedRates};
    use std::time::SystemTime;

    /// ECB rates for 2026-12-03: USD 1.0827, GBP 0.834 per EUR.
    const ECB_2026_12_03: &str =
        include_str!("../../rates/tests/fixtures/eurofxref-daily-2026-12-03.xml");

    fn loaded() -> SharedRates {
        let rates = SharedRates::new();
        rates.set(RateTable::from_ecb_xml(ECB_2026_12_03, SystemTime::now()).unwrap());
        rates
    }

    fn value(calc: &Calculator, query: &str) -> Option<String> {
        calc.evaluate(query).map(|r| r.display())
    }

    #[test]
    fn no_rates_means_no_currency_row() {
        assert_eq!(value(&Calculator::new(), "10 USD to EUR"), None);
        let empty = Calculator::with_rates(SharedRates::new());
        assert_eq!(value(&empty, "10 USD to EUR"), None);
    }

    #[test]
    fn converts_with_ecb_rates() {
        let calc = Calculator::with_rates(loaded());
        assert_eq!(
            value(&calc, "100 EUR to USD").as_deref(),
            Some("108.27 USD")
        );
        assert_eq!(
            value(&calc, "10 usd to eur").as_deref(),
            Some("≈ 9.2361688372 EUR")
        );
        assert_eq!(
            value(&calc, "10 dollars to euros").as_deref(),
            Some("≈ 9.2361688372 euros")
        );
        assert_eq!(
            value(&calc, "£10 to $").as_deref(),
            Some("≈ $12.9820143885")
        );
        assert_eq!(value(&calc, "10 GBP * 2").as_deref(), Some("20 GBP"));
    }

    #[test]
    fn percent_rewrite_works_with_currencies() {
        // Plain fend rejects `100 EUR + 10%`.
        let calc = Calculator::with_rates(loaded());
        assert_eq!(value(&calc, "100 EUR + 10%").as_deref(), Some("110 EUR"));
    }

    #[test]
    fn currency_without_a_rate_shows_nothing() {
        let calc = Calculator::with_rates(loaded());
        assert_eq!(value(&calc, "10 USD to NPR"), None);
    }

    #[test]
    fn row_carries_the_ecb_attribution() {
        let calc = Calculator::with_rates(loaded());
        let rates = calc.evaluate("100 EUR to USD").unwrap().rates.unwrap();
        assert_eq!(rates.source, "European Central Bank");
        assert_eq!(rates.date, "2026-12-03");
        assert_eq!(
            rates.attribution,
            "Calculated from European Central Bank reference rates of 2026-12-03"
        );
        // Rows that do not touch currencies carry no attribution.
        assert_eq!(calc.evaluate("1 + 2").unwrap().rates, None);
        // ... including the next row after a currency row on the same thread.
        calc.evaluate("100 EUR to USD").unwrap();
        assert_eq!(calc.evaluate("5 km to m").unwrap().rates, None);
    }

    #[test]
    fn rates_loaded_later_are_picked_up() {
        let rates = SharedRates::new();
        let calc = Calculator::with_rates(rates.clone());
        assert_eq!(value(&calc, "100 EUR to USD"), None);
        rates.set(RateTable::from_ecb_xml(ECB_2026_12_03, SystemTime::now()).unwrap());
        assert_eq!(
            value(&calc, "100 EUR to USD").as_deref(),
            Some("108.27 USD")
        );
    }

    #[test]
    fn forced_currency_rows_work_too() {
        let calc = Calculator::with_rates(loaded());
        let row = calc.evaluate("=100 EUR to USD").unwrap();
        assert!(row.forced);
        assert_eq!(row.value, "108.27 USD");
        assert!(row.rates.is_some());
    }
}

mod time_limits {
    use searchx_calc::{Calculator, Deadline};
    use std::time::{Duration, Instant};

    // Takes about 12.7 s in full (release build) and passes the gate.
    const VERY_SLOW: &str = "2^2^22";

    #[test]
    fn evaluate_has_a_default_time_limit() {
        let start = Instant::now();
        assert_eq!(Calculator::new().evaluate(VERY_SLOW), None);
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "took {:?}",
            start.elapsed()
        );
    }

    #[test]
    fn a_deadline_stops_a_single_huge_operation() {
        let calc = Calculator::new();
        let start = Instant::now();
        let deadline = Deadline::after(Duration::from_millis(50));
        assert_eq!(
            calc.evaluate_with_interrupt("=(2^1000000) * (3^600000)", &deadline),
            None
        );
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "took {:?}",
            start.elapsed()
        );
    }
}
