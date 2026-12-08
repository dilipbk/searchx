//! Currency conversion with an explicit target, using the exchange rates the
//! context supplies, never a guess.

use ferrolight_answers::{answer, Context, ExchangeRates, InstantAnswer};
use jiff::civil::date;

use crate::support::context;

/// Rates published on 1 December 2026, as units of each currency per euro:
/// 1.6 Nepalese rupees to the Indian rupee.
fn rates() -> ExchangeRates {
    ExchangeRates::new(
        date(2026, 12, 1),
        "EUR",
        [
            ("USD", 1.25),
            ("GBP", 0.8),
            ("JPY", 160.0),
            ("NPR", 147.36),
            ("INR", 92.1),
        ],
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
        Some("2.27 kg")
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

/// Rates as a source publishes them, each currency on its own day: most on
/// 2 December 2026, the Nepalese rupee on 1 December, the Swiss franc a week
/// before the newest and the yen twelve days before it.
fn dated_rates() -> ExchangeRates {
    ExchangeRates::dated(
        "EUR",
        [
            ("USD", 1.25, date(2026, 12, 2)),
            ("GBP", 0.8, date(2026, 12, 2)),
            ("NPR", 147.36, date(2026, 12, 1)),
            ("CHF", 0.9, date(2026, 11, 25)),
            ("JPY", 160.0, date(2026, 11, 20)),
        ],
    )
    .expect("usable rates")
}

fn ask_with_dated_rates(query: &str) -> Option<InstantAnswer> {
    let context = Context {
        exchange_rates: Some(dated_rates()),
        ..context()
    };
    answer(query, &context)
}

#[test]
fn names_the_date_of_the_older_of_the_two_rates_used() {
    // 100 / 1.25 × 147.36 = 11,788.8; the rupee's rate is a day older.
    let to_rupees = ask_with_dated_rates("100 usd to npr").unwrap();
    assert_eq!(to_rupees.shown, "11,788.80 NPR");
    assert_eq!(
        to_rupees.note.as_deref(),
        Some("Exchange rates from 1 Dec 2026")
    );
    assert!(!to_rupees.uses_old_rate);
    // 100 / 1.25 × 0.8 = 64; both rates are from 2 December.
    assert_eq!(
        ask_with_dated_rates("100 usd to gbp")
            .and_then(|answer| answer.note)
            .as_deref(),
        Some("Exchange rates from 2 Dec 2026")
    );
    // The base currency is current on every day: only the rupee's date counts.
    assert_eq!(
        ask_with_dated_rates("100 eur to npr")
            .and_then(|answer| answer.note)
            .as_deref(),
        Some("Exchange rates from 1 Dec 2026")
    );
}

/// A rate the source has not updated for over a week is still used, but the
/// note says which one it is and how old.
#[test]
fn says_which_rate_is_old_when_one_used_is_more_than_a_week_older_than_the_newest() {
    // 100 / 1.25 × 160 = 12,800; the yen's rate is from 20 November, twelve
    // days before the newest, 2 December.
    let to_yen = ask_with_dated_rates("100 usd to jpy").unwrap();
    assert_eq!(to_yen.shown, "12,800.00 JPY");
    assert_eq!(
        to_yen.note.as_deref(),
        Some("Rate for JPY from 20 Nov 2026, older than the others")
    );
    assert!(to_yen.uses_old_rate);
    // The franc's, from 25 November, is exactly a week older: not called old.
    let to_francs = ask_with_dated_rates("100 usd to chf").unwrap();
    assert_eq!(
        to_francs.note.as_deref(),
        Some("Exchange rates from 25 Nov 2026")
    );
    assert!(!to_francs.uses_old_rate);
    // Both old: both named, with the older date.
    let old_table = ExchangeRates::dated(
        "EUR",
        [
            ("USD", 1.25, date(2026, 12, 2)),
            ("JPY", 160.0, date(2026, 11, 20)),
            ("CHF", 0.9, date(2026, 11, 22)),
        ],
    );
    let context = Context {
        exchange_rates: old_table,
        ..context()
    };
    let both_old = answer("100 chf to jpy", &context).unwrap();
    assert_eq!(
        both_old.note.as_deref(),
        Some("Rates for CHF and JPY from 20 Nov 2026, older than the others")
    );
    assert!(both_old.uses_old_rate);
}

#[test]
fn names_the_source_of_the_rates_after_their_date() {
    let context = Context {
        exchange_rates: Some(dated_rates().with_source("Frankfurter")),
        ..context()
    };

    assert_eq!(
        answer("100 usd to gbp", &context)
            .and_then(|answer| answer.note)
            .as_deref(),
        Some("Exchange rates from 2 Dec 2026 · Frankfurter")
    );
    assert_eq!(
        answer("100 usd to jpy", &context)
            .and_then(|answer| answer.note)
            .as_deref(),
        Some("Rate for JPY from 20 Nov 2026, older than the others · Frankfurter")
    );
}

/// People write a currency many ways: its code, a symbol, an abbreviation, its
/// name in the singular or plural, or the country that uses it.
#[test]
fn reads_a_common_abbreviation_as_the_currency() {
    // 100 / 1.25 × 147.36 = 11,788.8.
    assert_eq!(
        shown_with_rates("100 usd to nrs").as_deref(),
        Some("11,788.80 NPR")
    );
}

#[test]
fn reads_a_currency_named_with_or_without_its_country_or_by_the_country_alone() {
    // 100 / 1.25 × 147.36 = 11,788.8.
    for query in [
        "100 usd in nepalese rupees",
        "100 usd in Nepali rupees",
        "100 us dollars to nepalese rupee",
        "100 U.S. dollars in NPR",
        "100 usd to nepal",
        "100 usd in nepalese",
    ] {
        assert_eq!(
            shown_with_rates(query).as_deref(),
            Some("11,788.80 NPR"),
            "for {query:?}"
        );
    }
    // 100 / 1.25 × 160 = 12,800.
    assert_eq!(
        shown_with_rates("100 usd in japan").as_deref(),
        Some("12,800.00 JPY")
    );
}

#[test]
fn converts_between_two_rupees_by_their_codes() {
    // 147.36 / 92.1 = 1.6.
    assert_eq!(
        shown_with_rates("1 inr to npr").as_deref(),
        Some("1.60 NPR")
    );
}

/// The answer for a Query on a computer set to `region`, with the rates.
fn shown_in(region: &str, query: &str) -> Option<String> {
    let context = Context {
        exchange_rates: Some(rates()),
        region: Some(region.to_string()),
        ..context()
    };
    answer(query, &context).map(|answer| answer.shown)
}

/// A name several currencies share means the one of the computer's region,
/// when it uses one of them, and otherwise a fixed default; the answer names
/// the currency by its code, so the reading shows.
#[test]
fn reads_a_name_several_currencies_share_as_the_one_of_the_region() {
    // In Nepal, 100 NPR: 100 / 147.36 × 1.25 = 0.8482…
    assert_eq!(shown_in("NP", "100 rs to usd").as_deref(), Some("0.85 USD"));
    // In India, 100 INR: 100 / 92.1 × 1.25 = 1.3572…
    assert_eq!(shown_in("IN", "100 rs to usd").as_deref(), Some("1.36 USD"));
    // Without a region, the rupee is the Indian rupee.
    assert_eq!(
        shown_with_rates("100 rs to usd").as_deref(),
        Some("1.36 USD")
    );
}

#[test]
fn reads_a_currency_before_or_after_the_amount_and_after_the_conversion_word() {
    // On a computer in Nepal, $100 is still US dollars, as Nepal uses no
    // dollar: 100 / 1.25 × 147.36 = 11,788.8.
    assert_eq!(
        shown_in("NP", "$100 in rupees").as_deref(),
        Some("11,788.80 NPR")
    );
    assert_eq!(
        shown_with_rates("usd 100 to npr").as_deref(),
        Some("11,788.80 NPR")
    );
    // 50 × 147.36 = 7,368.
    assert_eq!(
        shown_with_rates("€50 in nrs").as_deref(),
        Some("7,368.00 NPR")
    );
    // 50 × 160 = 8,000.
    assert_eq!(
        shown_with_rates("50 euros to yen").as_deref(),
        Some("8,000.00 JPY")
    );
    // ¥ is the yen unless the computer is in China: 1000 / 160 × 1.25 = 7.8125.
    assert_eq!(
        shown_with_rates("¥1000 to usd").as_deref(),
        Some("7.81 USD")
    );
}

/// "Rs." is often written with a full stop, which is not the amount's
/// decimal point.
#[test]
fn reads_an_abbreviation_written_with_a_full_stop() {
    // 100 NPR: 100 / 147.36 × 1.25 = 0.8482…
    for query in ["Rs.100 to usd", "rs. 100 in usd", "100 Rs. to usd"] {
        assert_eq!(
            shown_in("NP", query).as_deref(),
            Some("0.85 USD"),
            "for {query:?}"
        );
    }
}

#[test]
fn reads_a_currency_written_against_the_amount() {
    // 100 NPR: 100 / 147.36 × 1.25 = 0.8482…
    for query in [
        "Rs100 to usd",
        "रु100 to usd",
        "npr100 in usd",
        "100npr in usd",
    ] {
        assert_eq!(
            shown_in("NP", query).as_deref(),
            Some("0.85 USD"),
            "for {query:?}"
        );
    }
}

/// Pounds sterling are money however they are written; "pounds" alone keeps
/// its rule, a mass unless the other side is money.
#[test]
fn reads_pounds_as_sterling_when_the_name_says_so_or_the_other_side_is_money() {
    // 100 / 1.25 × 0.8 = 64.
    assert_eq!(
        shown_with_rates("100 dollars to pounds").as_deref(),
        Some("64.00 GBP")
    );
    // 100 / 0.8 × 1.25 = 156.25.
    assert_eq!(
        shown_with_rates("100 pounds sterling to usd").as_deref(),
        Some("156.25 USD")
    );
    // £ is sterling wherever the computer is: 10 / 0.8 × 147.36 = 1,842.
    assert_eq!(
        shown_in("NP", "£10 in rupees").as_deref(),
        Some("1,842.00 NPR")
    );
}

#[test]
fn gives_no_answer_for_a_word_that_is_not_a_currency() {
    for query in [
        "100 apples to oranges",
        "100 usd to apples",
        "100 apples to usd",
        "3 in nepal",
    ] {
        assert_eq!(ask_with_rates(query), None, "for {query:?}");
    }
}
