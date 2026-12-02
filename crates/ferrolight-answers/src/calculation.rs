//! Calculations and conversions: the gate, then the rewrite step, then the
//! engine, then the display rule.

use std::time::{Duration, Instant};

use crate::tokens::{self, Kind, Token};
use crate::{display, engine, gate, rewrite, InstantAnswer};

/// How long the engine may work on one Query before it is given up. `answer`
/// runs on every keystroke; anything slower is not an Instant Answer. Measured
/// on a monotonic clock, which tells elapsed time only: the date and time an
/// answer may depend on comes from the context.
const BUDGET: Duration = Duration::from_millis(50);

/// The answer to a calculation, or, while it is still being typed, to its
/// longest complete beginning.
pub(crate) fn answer(query: &str) -> Option<InstantAnswer> {
    let deadline = Instant::now() + BUDGET;
    let tokens = tokens::tokens(query);
    if let Some(answer) = evaluate(query, &tokens, deadline) {
        return Some(answer);
    }
    let complete = complete_beginning(&tokens);
    if complete.len() == tokens.len() {
        return None;
    }
    let beginning: String = complete.iter().map(|token| token.text).collect();
    evaluate(&beginning, complete, deadline)
}

fn evaluate(query: &str, tokens: &[Token], deadline: Instant) -> Option<InstantAnswer> {
    if !gate::is_calculation(query, tokens) {
        return None;
    }
    let expression = rewrite::rewrite(tokens);
    let value = engine::evaluate(&expression.text, deadline)?;
    let written = display::value(&value, expression.base)?;
    if gate::merely_repeats(query, tokens, &written.copied) {
        return None;
    }
    Some(InstantAnswer {
        shown: written.shown,
        copied: written.copied,
        note: None,
    })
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
        Kind::Word => {
            gate::is_function(token.text)
                || ["to", "in", "as", "of", "mod"]
                    .iter()
                    .any(|word| word.eq_ignore_ascii_case(token.text))
        }
        Kind::Number => false,
    }
}
