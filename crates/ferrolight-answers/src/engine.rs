//! The calculation engine, `fend-core`, behind one boundary so it could be replaced.
//!
//! Nothing outside this module knows fend exists.

/// Significant figures asked of the engine, more than an answer shows, so that
/// the display rounds once from a precise value.
const PRECISION: &str = "15 sf";

/// Evaluates an expression already prepared by the rewrite step. Returns the
/// number it comes to, as a plain decimal.
pub(crate) fn evaluate(expression: &str) -> Option<String> {
    let mut context = fend_core::Context::new();
    let precise = format!("({expression}) to {PRECISION}");
    let result = fend_core::evaluate(&precise, &mut context).ok()?;
    let mut number = None;
    for span in result.get_main_result_spans() {
        match span.kind() {
            fend_core::SpanKind::Number => number = Some(span.string().to_string()),
            _ if span.string() == "approx. " || span.string().is_empty() => {}
            _ => return None,
        }
    }
    number
}
