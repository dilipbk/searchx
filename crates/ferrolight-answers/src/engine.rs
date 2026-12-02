//! The calculation engine, `fend-core`, behind one boundary so it could be replaced.
//!
//! Nothing outside this module knows fend exists.

use std::time::Instant;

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

/// Evaluates an expression already prepared by the rewrite step, giving up with
/// nothing once `deadline` has passed.
pub(crate) fn evaluate(expression: &str, deadline: Instant) -> Option<Vec<Part>> {
    let mut context = fend_core::Context::new();
    let precise = format!("({expression}) to {PRECISION}");
    let result =
        fend_core::evaluate_with_interrupt(&precise, &mut context, &Deadline(deadline)).ok()?;
    let mut parts = Vec::new();
    for span in result.get_main_result_spans() {
        let text = span.string();
        match span.kind() {
            fend_core::SpanKind::Number => parts.push(Part::Number(text.to_string())),
            fend_core::SpanKind::Ident | fend_core::SpanKind::Whitespace => {
                if !text.is_empty() && text != "approx. " {
                    parts.push(Part::Text(text.to_string()));
                }
            }
            _ => return None,
        }
    }
    parts
        .iter()
        .any(|part| matches!(part, Part::Number(_)))
        .then_some(parts)
}
