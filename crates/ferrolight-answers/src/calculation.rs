//! Calculations and conversions: the gate, then the rewrite step, then the
//! engine, then the display rule.

use std::time::{Duration, Instant};

use crate::display::Style;
use crate::engine::Part;
use crate::tokens::{self, Kind, Token};
use crate::{display, engine, gate, rewrite, ExchangeRates, InstantAnswer};

/// How long the engine may work on one Query before it is given up. `answer`
/// runs on every keystroke; anything slower is not an Instant Answer. Measured
/// on a monotonic clock, which tells elapsed time only: the date and time an
/// answer may depend on comes from the context.
const BUDGET: Duration = Duration::from_millis(50);

/// The answer to a calculation, or, while it is still being typed, to its
/// longest complete beginning.
pub(crate) fn answer(query: &str, rates: Option<&ExchangeRates>) -> Option<InstantAnswer> {
    let deadline = Instant::now() + BUDGET;
    let tokens = tokens::tokens(query);
    if let Some(answer) = evaluate(query, &tokens, rates, deadline) {
        return Some(answer);
    }
    let complete = complete_beginning(&tokens);
    if complete.len() == tokens.len() {
        return None;
    }
    let beginning: String = complete.iter().map(|token| token.text).collect();
    evaluate(&beginning, complete, rates, deadline)
}

fn evaluate(
    query: &str,
    tokens: &[Token],
    rates: Option<&ExchangeRates>,
    deadline: Instant,
) -> Option<InstantAnswer> {
    if !gate::is_calculation(query, tokens) {
        return None;
    }
    let expression = rewrite::rewrite(tokens, rates);
    let evaluation = engine::evaluate(&expression.text, rates, deadline)?;
    let (style, note) = match (evaluation.used_exchange_rates, rates) {
        (false, _) => (
            expression.base.map_or(
                Style::Decimal {
                    exact: evaluation.exact,
                },
                Style::Base,
            ),
            None,
        ),
        (true, Some(rates)) => {
            // Money is converted only to a currency the Query names after "to"
            // or "in": there is no home currency to fall back on.
            let converted = tokens::conversion(tokens).is_some()
                && currency_of(&evaluation.parts).is_some_and(|code| rates.has(code));
            if !converted {
                return None;
            }
            let date = rates.date().strftime("%-d %b %Y");
            (Style::Money, Some(format!("Exchange rates from {date}")))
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
    })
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
