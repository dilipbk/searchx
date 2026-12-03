//! The calculation engine, `fend-core`, behind one boundary so it could be replaced.
//!
//! Nothing outside this module knows fend exists.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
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

/// Hands the engine the supplied exchange rates, and notes that it asked.
struct Rates {
    table: ExchangeRates,
    asked: Arc<AtomicBool>,
}

impl fend_core::ExchangeRateFnV2 for Rates {
    fn relative_to_base_currency(
        &self,
        currency: &str,
        _options: &fend_core::ExchangeRateFnV2Options,
    ) -> Result<f64, Box<dyn std::error::Error + Send + Sync + 'static>> {
        self.asked.store(true, Ordering::Relaxed);
        self.table
            .rate(currency)
            .ok_or_else(|| format!("no exchange rate for {currency}").into())
    }
}

/// What an expression came to.
pub(crate) struct Evaluation {
    pub(crate) parts: Vec<Part>,
    /// True when the engine needed an exchange rate.
    pub(crate) used_exchange_rates: bool,
    /// True when the numbers are exact, not rounded by the engine.
    pub(crate) exact: bool,
}

/// Evaluates an expression already prepared by the rewrite step, giving up with
/// nothing once `deadline` has passed. Currencies are converted only with the
/// rates given.
pub(crate) fn evaluate(
    expression: &str,
    rates: Option<&ExchangeRates>,
    deadline: Instant,
) -> Option<Evaluation> {
    let mut context = fend_core::Context::new();
    let asked = Arc::new(AtomicBool::new(false));
    if let Some(table) = rates {
        context.set_exchange_rate_handler_v2(Rates {
            table: table.clone(),
            asked: Arc::clone(&asked),
        });
    }
    let precise = format!("({expression}) to {PRECISION}");
    let result =
        fend_core::evaluate_with_interrupt(&precise, &mut context, &Deadline(deadline)).ok()?;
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
    Some(Evaluation {
        parts,
        used_exchange_rates: asked.load(Ordering::Relaxed),
        exact,
    })
}
