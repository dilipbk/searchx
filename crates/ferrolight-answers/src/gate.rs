//! The gate in front of the engine: a Query is evaluated only when it contains an
//! operator, a function, a unit or a conversion. The engine alone is no guide,
//! because it happily evaluates a lone number, a date or `3d`.

use crate::tokens::{Kind, Token};

/// Symbols that combine the operands on either side of them.
const BINARY_OPERATORS: &[char] = &['+', '-', '−', '*', '×', '/', '÷', '^', '%'];

/// Functions the engine knows, by the names a person types.
pub(crate) const FUNCTIONS: &[&str] = &[
    "abs", "acos", "acosh", "asin", "asinh", "atan", "atanh", "cbrt", "ceil", "cos", "cosh", "exp",
    "floor", "ln", "log", "log10", "log2", "round", "sin", "sinh", "sqrt", "tan", "tanh",
];

/// Words that combine the operands on either side of them: conversions such as
/// `5 km to miles`, `15% of 80` and the remainder `10 mod 3`.
const WORD_OPERATORS: &[&str] = &["to", "in", "as", "of", "mod"];

/// True when the tokens ask for a calculation.
pub(crate) fn is_calculation(tokens: &[Token]) -> bool {
    (0..tokens.len()).any(|index| {
        is_binary_operator(tokens, index)
            || is_function_call(tokens, index)
            || is_factorial(tokens, index)
    })
}

/// True when the token at `index` is a `!` after an operand, as in `5!`.
fn is_factorial(tokens: &[Token], index: usize) -> bool {
    tokens[index].is_symbol('!') && index > 0 && ends_operand(&tokens[index - 1])
}

/// True when the token at `index` names a function and an argument follows it.
fn is_function_call(tokens: &[Token], index: usize) -> bool {
    let token = tokens[index];
    if token.kind != Kind::Word || !is_function(token.text) {
        return false;
    }
    let after = tokens[index + 1..].iter().find(|t| t.kind != Kind::Space);
    after.is_some_and(starts_operand)
}

pub(crate) fn is_function(word: &str) -> bool {
    FUNCTIONS.iter().any(|name| name.eq_ignore_ascii_case(word))
}

/// True when the token at `index` is an operator with an operand on each side.
fn is_binary_operator(tokens: &[Token], index: usize) -> bool {
    let token = tokens[index];
    let is_operator = match token.kind {
        Kind::Symbol => BINARY_OPERATORS.iter().any(|&op| token.is_symbol(op)),
        Kind::Word => WORD_OPERATORS
            .iter()
            .any(|op| op.eq_ignore_ascii_case(token.text)),
        _ => false,
    };
    if !is_operator {
        return false;
    }
    let before = tokens[..index].iter().rev().find(|t| t.kind != Kind::Space);
    // `**` is one operator, written as two symbols.
    let after = tokens[index + 1..]
        .iter()
        .find(|t| t.kind != Kind::Space && !(token.is_symbol('*') && t.is_symbol('*')));
    before.is_some_and(ends_operand) && after.is_some_and(starts_operand)
}

fn ends_operand(token: &Token) -> bool {
    matches!(token.kind, Kind::Number | Kind::Word)
        || token.is_symbol(')')
        || token.is_symbol('%')
        || token.is_symbol('!')
}

fn starts_operand(token: &Token) -> bool {
    matches!(token.kind, Kind::Number | Kind::Word)
        || token.is_symbol('(')
        || token.is_symbol('-')
        || token.is_symbol('+')
}
