//! The gate in front of the engine: a Query is evaluated only when it contains an
//! operator, a function, a unit or a conversion. The engine alone is no guide,
//! because it happily evaluates a lone number, a date or `3d`.

use crate::tokens::{Kind, Token};

/// Symbols that combine the operands on either side of them.
const BINARY_OPERATORS: &[char] = &['+', '-', '−', '*', '×', '/', '÷', '^', '%'];

/// True when the tokens ask for a calculation.
pub(crate) fn is_calculation(tokens: &[Token]) -> bool {
    (0..tokens.len()).any(|index| is_binary_operator(tokens, index))
}

/// True when the token at `index` is an operator with an operand on each side.
fn is_binary_operator(tokens: &[Token], index: usize) -> bool {
    let token = tokens[index];
    if token.kind != Kind::Symbol || !BINARY_OPERATORS.iter().any(|&op| token.is_symbol(op)) {
        return false;
    }
    let before = tokens[..index].iter().rev().find(|t| t.kind != Kind::Space);
    let after = tokens[index + 1..].iter().find(|t| t.kind != Kind::Space);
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
