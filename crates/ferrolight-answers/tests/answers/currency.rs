//! Currency conversion with an explicit target, using the exchange rates the
//! context supplies, never a guess.

use ferrolight_answers::{answer, Context, ExchangeRates, InstantAnswer};
use jiff::civil::date;

use crate::support::context;

/// Rates published on 1 December 2026, as units of each currency per euro.
fn rates() -> ExchangeRates {
    ExchangeRates::new(
        date(2026, 12, 1),
        "EUR",
        [("USD", 1.25), ("GBP", 0.8), ("JPY", 160.0), ("NPR", 147.36)],
    )
}

fn ask_with_rates(query: &str) -> Option<InstantAnswer> {
    let context = Context {
        exchange_rates: Some(rates()),
        ..context()
    };
    answer(query, &context)
}

#[test]
fn converts_an_amount_to_the_currency_asked_for() {
    // 100 USD is 100 / 1.25 = 80 EUR.
    let answer = ask_with_rates("100 usd to eur").unwrap();
    assert_eq!(answer.shown, "80.00 EUR");
    assert_eq!(answer.copied, "80.00 EUR");
    assert_eq!(
        answer.note.as_deref(),
        Some("Exchange rates from 1 Dec 2026")
    );
}

fn shown_with_rates(query: &str) -> Option<String> {
    ask_with_rates(query).map(|answer| answer.shown)
}

#[test]
fn reads_currency_names() {
    // 100 / 1.25 × 160 = 12,800.
    assert_eq!(
        shown_with_rates("100 dollars in yen").as_deref(),
        Some("12,800.00 JPY")
    );
    // 10 × 160 = 1,600.
    assert_eq!(
        shown_with_rates("10 euros to yen").as_deref(),
        Some("1,600.00 JPY")
    );
}

#[test]
fn answers_in_the_currency_code_when_the_target_is_named_in_words() {
    // 100 / 1.25 = 80.
    assert_eq!(
        shown_with_rates("100 dollars to euros").as_deref(),
        Some("80.00 EUR")
    );
    // 100 / 160 × 1.25 = 0.78125.
    assert_eq!(
        shown_with_rates("100 yen to dollars").as_deref(),
        Some("0.78 USD")
    );
}

#[test]
fn rounds_money_to_the_cent_unless_that_would_lose_it_all() {
    // 147.36 / 1.25 = 117.888.
    assert_eq!(
        shown_with_rates("1 usd to npr").as_deref(),
        Some("117.89 NPR")
    );
    // 1.25 / 160 = 0.0078125, less than a cent.
    assert_eq!(
        shown_with_rates("1 jpy to usd").as_deref(),
        Some("0.0078125 USD")
    );
}

/// "Pound" is a mass, unless the other side of the conversion is a currency.
#[test]
fn reads_pounds_as_mass_unless_converted_to_or_from_a_currency() {
    // 5 × 0.45359237 kg.
    assert_eq!(
        shown_with_rates("5 pounds to kg").as_deref(),
        Some("2.26796185 kg")
    );
    // 100 / 0.8 × 1.25 = 156.25.
    assert_eq!(
        shown_with_rates("100 pounds to usd").as_deref(),
        Some("156.25 USD")
    );
    // 10 / 1.25 × 0.8 = 6.4.
    assert_eq!(
        shown_with_rates("10 usd in pounds").as_deref(),
        Some("6.40 GBP")
    );
    // "lb" is only ever a mass.
    assert_eq!(shown_with_rates("5 lb to usd"), None);
}

#[test]
fn gives_no_answer_without_exchange_rates() {
    assert_eq!(crate::support::ask("100 usd to eur"), None);
}

#[test]
fn gives_no_answer_for_a_currency_missing_from_the_rates() {
    assert_eq!(ask_with_rates("100 usd to chf"), None);
    assert_eq!(ask_with_rates("100 chf to usd"), None);
}

#[test]
fn gives_no_answer_without_a_target_currency() {
    for query in ["100 usd", "€50", "100 usd * 2", "100 usd + 5 eur", "$5 * 3"] {
        assert_eq!(ask_with_rates(query), None, "for {query:?}");
    }
}

#[test]
fn does_not_convert_cryptocurrencies() {
    for query in ["1 btc to usd", "100 usd to eth"] {
        assert_eq!(ask_with_rates(query), None, "for {query:?}");
    }
}

#[test]
fn reads_a_currency_symbol_after_the_amount_or_apart_from_it() {
    // 50 × 1.25 = 62.5.
    for query in ["50€ to usd", "50 € to usd", "€ 50 to usd"] {
        assert_eq!(
            shown_with_rates(query).as_deref(),
            Some("62.50 USD"),
            "for {query:?}"
        );
    }
    // 100 / 1.25 = 80.
    assert_eq!(
        shown_with_rates("100$ in eur").as_deref(),
        Some("80.00 EUR")
    );
}

#[test]
fn reads_a_currency_symbol_before_the_amount() {
    // 50 × 147.36 = 7,368.
    assert_eq!(
        shown_with_rates("€50 in npr").as_deref(),
        Some("7,368.00 NPR")
    );
    // 20 / 0.8 × 1.25 = 31.25.
    assert_eq!(shown_with_rates("£20 to usd").as_deref(), Some("31.25 USD"));
    // 10 / 1.25 × 147.36 = 1,178.88.
    assert_eq!(
        shown_with_rates("$10 in npr").as_deref(),
        Some("1,178.88 NPR")
    );
}
