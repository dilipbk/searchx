//! The calculation engine, `fend-core`, behind one boundary so it could be replaced.
//!
//! Nothing outside this module knows fend exists.

/// Evaluates an expression already prepared by the rewrite step.
pub(crate) fn evaluate(expression: &str) -> Option<String> {
    let mut context = fend_core::Context::new();
    let result = fend_core::evaluate(expression, &mut context).ok()?;
    Some(result.get_main_result().to_string())
}
