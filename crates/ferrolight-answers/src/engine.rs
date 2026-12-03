//! The calculation engine, `fend-core`, behind one boundary so it could be replaced.
//!
//! Nothing outside this module knows fend exists.

use std::collections::BTreeSet;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use crate::ExchangeRates;

/// Significant figures asked of the engine, more than an answer shows, so that
/// the display rounds once from a precise value.
const PRECISION: &str = "15 sf";

/// What an expression comes to, in the order it is written: numbers and the
/// text around them, such as a unit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Part {
    /// A number as a plain decimal, such as `-1234.5`.
    Number(String),
    /// Anything else, such as ` miles`.
    Text(String),
}

/// Tells the engine to stop once the deadline has passed.
struct Deadline(Instant);

impl fend_core::Interrupt for Deadline {
    fn should_interrupt(&self) -> bool {
        Instant::now() >= self.0
    }
}

/// Hands the engine the supplied exchange rates, and notes which it asked for.
struct Rates {
    table: ExchangeRates,
    asked: Arc<Mutex<BTreeSet<String>>>,
}

impl fend_core::ExchangeRateFnV2 for Rates {
    fn relative_to_base_currency(
        &self,
        currency: &str,
        _options: &fend_core::ExchangeRateFnV2Options,
    ) -> Result<f64, Box<dyn std::error::Error + Send + Sync + 'static>> {
        self.asked
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .insert(currency.to_ascii_uppercase());
        self.table
            .rate(currency)
            .ok_or_else(|| format!("no exchange rate for {currency}").into())
    }
}

/// What an expression came to.
pub(crate) struct Evaluation {
    pub(crate) parts: Vec<Part>,
    /// The currencies whose exchange rates the engine asked for, by upper-case
    /// code; none when it converted no money.
    pub(crate) currencies: BTreeSet<String>,
    /// True when the numbers are exact, not rounded by the engine.
    pub(crate) exact: bool,
}

/// Evaluates an expression already prepared by the rewrite step, giving up with
/// nothing once `deadline` has passed. Currencies are converted only with the
/// rates given. A decimal answer is rounded to [`PRECISION`]; an answer written in
/// another base (`in_another_base`) is not, because fend counts significant
/// figures in the base it writes and would round away a long binary, octal or
/// hexadecimal number's last digits.
pub(crate) fn evaluate(
    expression: &str,
    rates: Option<&ExchangeRates>,
    in_another_base: bool,
    deadline: Instant,
) -> Option<Evaluation> {
    let mut context = fend_core::Context::new();
    let asked = Arc::new(Mutex::new(BTreeSet::new()));
    if let Some(table) = rates {
        context.set_exchange_rate_handler_v2(Rates {
            table: table.clone(),
            asked: Arc::clone(&asked),
        });
    }
    let input = if in_another_base {
        expression.to_string()
    } else {
        format!("({expression}) to {PRECISION}")
    };
    let result =
        fend_core::evaluate_with_interrupt(&input, &mut context, &Deadline(deadline)).ok()?;
    let mut parts = Vec::new();
    let mut exact = true;
    for span in result.get_main_result_spans() {
        let text = span.string();
        match span.kind() {
            fend_core::SpanKind::Number => parts.push(Part::Number(text.to_string())),
            fend_core::SpanKind::Ident | fend_core::SpanKind::Whitespace => {
                if text == "approx. " {
                    exact = false;
                } else if !text.is_empty() {
                    parts.push(Part::Text(text.to_string()));
                }
            }
            _ => return None,
        }
    }
    if !parts.iter().any(|part| matches!(part, Part::Number(_))) {
        return None;
    }
    let currencies = std::mem::take(
        &mut *asked
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    );
    Some(Evaluation {
        parts,
        currencies,
        exact,
    })
}
