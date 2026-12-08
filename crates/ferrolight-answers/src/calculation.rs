//! Calculations and conversions: currencies read as their codes, then the
//! gate, then the rewrite step, then the engine, then the display rule.

use std::collections::BTreeSet;
use std::time::Duration;

use jiff::civil::Date;
use jiff::ToSpan;

use crate::budget::Budget;
use crate::display::Style;
use crate::engine::Part;
use crate::tokens::{self, Kind, Token};
use crate::{currencies, display, engine, gate, rewrite, ExchangeRates, InstantAnswer};

/// How much work the engine may do on one Query before it is given up. `answer`
/// runs on every keystroke; anything slower is not an Instant Answer. Work is
/// the CPU time the thread uses, not the time that passes, so a pause that stops
/// the thread, such as the process being descheduled, cannot cost an answer.
/// Neither clock it is measured on gives the date and time an answer may depend
/// on: that comes from the context.
const BUDGET: Duration = Duration::from_millis(50);

/// The answer to a calculation, or, while it is still being typed, to its
/// longest complete beginning. A currency name several currencies share means
/// the one `region` uses, if any.
pub(crate) fn answer(
    query: &str,
    rates: Option<&ExchangeRates>,
    region: Option<&str>,
) -> Option<InstantAnswer> {
    let budget = Budget::start(BUDGET);
    let tokens = tokens::tokens(query);
    if let Some(answer) = evaluate(&tokens, rates, region, &budget) {
        return Some(answer);
    }
    let complete = complete_beginning(&tokens);
    if complete.len() == tokens.len() {
        return None;
    }
    evaluate(complete, rates, region, &budget)
}

fn evaluate(
    tokens: &[Token],
    rates: Option<&ExchangeRates>,
    region: Option<&str>,
    budget: &Budget,
) -> Option<InstantAnswer> {
    let tokens = currencies::read(tokens, region);
    let query: String = tokens.iter().map(|token| token.text).collect();
    let (query, tokens) = (query.as_str(), tokens.as_slice());
    if !gate::is_calculation(query, tokens) {
        return None;
    }
    let expression = rewrite::rewrite(tokens, rates);
    let evaluation = engine::evaluate(&expression.text, rates, expression.base.is_some(), budget)?;
    let (style, note, uses_old_rate) = match (!evaluation.currencies.is_empty(), rates) {
        (false, _) => (
            expression.base.map_or(
                Style::Decimal {
                    exact: evaluation.exact,
                },
                Style::Base,
            ),
            None,
            false,
        ),
        (true, Some(rates)) => {
            // Money is converted only to a currency the Query names after "to"
            // or "in": there is no home currency to fall back on.
            let converted = tokens::conversion(tokens).is_some()
                && currency_of(&evaluation.parts).is_some_and(|code| rates.has(code));
            if !converted {
                return None;
            }
            let used = RatesUsed::of(&evaluation.currencies, rates);
            (
                Style::Money,
                Some(money_note(&used, rates)),
                !used.old.is_empty(),
            )
        }
        (true, None) => return None,
    };
    let written = display::value(&evaluation.parts, style)?;
    if gate::merely_repeats(query, tokens, &written.copied) {
        return None;
    }
    Some(InstantAnswer {
        shown: written.shown,
        copied: written.copied,
        note,
        uses_old_rate,
    })
}

/// How much older than the newest rate in the table a rate may be before the
/// note under an answer that used it names it.
const OLD_RATE_DAYS: i32 = 7;

/// What the rates converted money used say about their dates: the oldest, and
/// the currencies whose rates are more than [`OLD_RATE_DAYS`] older than the
/// newest in the table.
struct RatesUsed<'c> {
    oldest: Date,
    old: Vec<&'c str>,
}

impl<'c> RatesUsed<'c> {
    fn of(currencies: &'c BTreeSet<String>, rates: &ExchangeRates) -> RatesUsed<'c> {
        let newest = rates.date();
        let dated: Vec<(&String, Date)> = currencies
            .iter()
            .filter_map(|code| Some((code, rates.date_of(code)?)))
            .collect();
        let oldest = dated.iter().map(|&(_, date)| date).min().unwrap_or(newest);
        let old = dated
            .iter()
            .filter(|&&(_, date)| {
                date.checked_add(OLD_RATE_DAYS.days())
                    .is_ok_and(|week_later| week_later < newest)
            })
            .map(|&(code, _)| code.as_str())
            .collect();
        RatesUsed { oldest, old }
    }
}

/// The note under converted money: the date of the oldest rate used, naming
/// the currencies whose rates are old, then the source of the rates if the
/// table names one.
fn money_note(used: &RatesUsed, rates: &ExchangeRates) -> String {
    let day = used.oldest.strftime("%-d %b %Y");
    let dated = match used.old.as_slice() {
        [] => format!("Exchange rates from {day}"),
        [code] => format!("Rate for {code} from {day}, older than the others"),
        [first @ .., last] => format!(
            "Rates for {} and {last} from {day}, older than the others",
            first.join(", ")
        ),
    };
    match rates.source() {
        Some(source) => format!("{dated} · {source}"),
        None => dated,
    }
}

/// The currency code an amount of money was written in, such as `EUR` in
/// `80 EUR`.
fn currency_of(parts: &[Part]) -> Option<&str> {
    match parts {
        [Part::Number(_), Part::Text(code)] => Some(code.trim()),
        _ => None,
    }
}

/// The tokens without what is still waiting for an operand at the end: an
/// operator, an opening bracket, a conversion word or a function name.
fn complete_beginning<'q, 't>(tokens: &'t [Token<'q>]) -> &'t [Token<'q>] {
    let mut end = tokens.len();
    while end > 0 && waits_for_more(&tokens[end - 1]) {
        end -= 1;
    }
    &tokens[..end]
}

fn waits_for_more(token: &Token) -> bool {
    match token.kind {
        Kind::Space => true,
        Kind::Symbol => matches!(
            token.text,
            "+" | "-" | "−" | "*" | "×" | "/" | "÷" | "^" | "(" | "," | "="
        ),
        // A trailing `x` is a times still waiting for the number after it.
        Kind::Word => {
            gate::is_function(token.text)
                || gate::is_word_operator(token.text)
                || matches!(token.text, "x" | "X")
        }
        Kind::Number => false,
    }
}
