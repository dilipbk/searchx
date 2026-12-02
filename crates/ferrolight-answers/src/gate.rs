//! The gate in front of the engine: a Query is evaluated only when it contains an
//! operator between operands, a function applied to an argument, a factorial or a
//! conversion, and a number or a function call. A unit counts inside such a Query
//! (`5 km to miles`, `3 m * 4 m`) but not alone (`3d`, `5 km`). The engine alone is
//! no guide, because it happily evaluates a lone number, a date or `3d`.
//!
//! After the engine, an answer that merely repeats the Query is dropped too.

use crate::tokens::{self, Kind, Token};

/// Symbols that combine the operands on either side of them.
/// `x` is one only between numbers, where the lexer makes it a symbol.
const BINARY_OPERATORS: &[char] = &['+', '-', '−', '*', '×', 'x', 'X', '/', '÷', '^', '%'];

/// Functions the engine knows, by the names a person types.
pub(crate) const FUNCTIONS: &[&str] = &[
    "abs", "acos", "acosh", "asin", "asinh", "atan", "atanh", "cbrt", "ceil", "cos", "cosh", "exp",
    "floor", "ln", "log", "log10", "log2", "round", "sin", "sinh", "sqrt", "tan", "tanh",
];

/// Words that combine the operands on either side of them: conversions such as
/// `5 km to miles`, `15% of 80` and the remainder `10 mod 3`.
const WORD_OPERATORS: &[&str] = &["to", "in", "as", "of", "mod"];

/// True when the Query, split into these tokens, asks for a calculation.
pub(crate) fn is_calculation(query: &str, tokens: &[Token]) -> bool {
    if looks_like_a_date(query) || looks_like_a_phone_number(query) {
        return false;
    }
    if tokens.iter().any(is_a_variable) {
        return false;
    }
    let calls_a_function = (0..tokens.len()).any(|index| is_function_call(tokens, index));
    // Words alone are not a calculation, even when every one of them is a unit
    // ("day to day") or a constant: a number or a function call is needed.
    let has_a_number = tokens.iter().any(|token| token.kind == Kind::Number);
    if !calls_a_function && !has_a_number {
        return false;
    }
    calls_a_function
        || (0..tokens.len())
            .any(|index| is_binary_operator(tokens, index) || is_factorial(tokens, index))
}

/// Single letters people type after a number as a unit, as the engine reads
/// them: metre, gram, second, hour, litre, bit and byte, tonne, kelvin, and the
/// temperature scales `c` and `f` (named for the engine by the rewrite step),
/// with newton, joule, watt, volt and ampere. `e` is the constant.
const SINGLE_LETTERS: &[&str] = &[
    "m", "g", "s", "h", "l", "L", "b", "B", "t", "k", "K", "c", "C", "f", "F", "N", "J", "W", "V",
    "A", "e",
];

/// True for a lone letter that is not a unit a person would type: a variable,
/// as `r` in `pi r^2`, which the engine would read as some unit (roentgen) and
/// so answer wrongly.
fn is_a_variable(token: &Token) -> bool {
    token.kind == Kind::Word
        && token.text.len() == 1
        && token.text.bytes().all(|b| b.is_ascii_alphabetic())
        && !SINGLE_LETTERS.contains(&token.text)
}

/// True when an answer, as copied, says no more than the Query or the part of it
/// before a conversion: `255 in decimal` is 255, `5 km to km` is 5 km.
pub(crate) fn merely_repeats(query: &str, tokens: &[Token], answer: &str) -> bool {
    let answer = comparable(answer);
    if answer == comparable(query) {
        return true;
    }
    tokens::conversion(tokens).is_some_and(|index| {
        let left: String = tokens[..index].iter().map(|t| t.text).collect();
        answer == comparable(&left)
    })
}

/// Text with case, white space, thousands commas and brackets ignored.
fn comparable(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, ',' | '_' | '(' | ')'))
        .flat_map(char::to_lowercase)
        .collect()
}

/// True for a date written with digits, whole or half typed: `2026-12-02`,
/// `12/02/2026`, `02.12.26`, `2026-12`, `12-2025`. Read as arithmetic it would
/// be a subtraction or a division.
fn looks_like_a_date(query: &str) -> bool {
    let query = query.trim();
    let Some(separator) = query.chars().find(|c| matches!(c, '-' | '/' | '.')) else {
        return false;
    };
    let groups: Vec<&str> = query.split(separator).collect();
    if !groups.iter().all(|g| g.bytes().all(|b| b.is_ascii_digit())) {
        return false;
    }
    let value = |group: &str| group.parse::<u32>().unwrap_or(0);
    let year = |group: &str| {
        group.len() == 2 || (group.len() == 4 && (1900..2100).contains(&value(group)))
    };
    let month = |group: &str| (1..=12).contains(&value(group));
    let day = |group: &str| (1..=31).contains(&value(group));
    match groups[..] {
        // Year and month, as in 2026-12 or 2026-1 while typing.
        [y, m] if y.len() == 4 && separator == '-' => year(y) && month(m),
        // Month and year, as in 12-2025 or 12/2025.
        [m, y] if y.len() == 4 && separator != '.' => month(m) && year(y),
        // Year, month and day, the day possibly still being typed.
        [y, m, d] if y.len() == 4 => year(y) && month(m) && (d.is_empty() || day(d)),
        // Day, month and year in either order, with a two- or four-digit year.
        [a, b, y] if a.len() <= 2 && b.len() <= 2 => {
            year(y) && day(a) && day(b) && (month(a) || month(b))
        }
        _ => false,
    }
}

/// True for a phone number: an international one starting with `+`, or a local
/// one ending in three digits, a dash and four digits (`555-1234`,
/// `(555) 123-4567`). Read as arithmetic it would be a subtraction.
fn looks_like_a_phone_number(query: &str) -> bool {
    let query = query.trim();
    let (international, rest) = match query.strip_prefix('+') {
        Some(rest) => (true, rest),
        None => (false, query),
    };
    let phone_characters = rest
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, ' ' | '-' | '.' | '(' | ')'));
    let digits = rest.bytes().filter(u8::is_ascii_digit).count();
    if !phone_characters || digits < 7 {
        return false;
    }
    if international {
        return true;
    }
    let groups: Vec<&str> = rest
        .split(|c: char| !c.is_ascii_digit())
        .filter(|group| !group.is_empty())
        .collect();
    match groups[..] {
        [.., three, four] => {
            three.len() == 3 && four.len() == 4 && rest.contains(&format!("{three}-{four}"))
        }
        _ => false,
    }
}

/// True when the token at `index` is a `!` after an operand, as in `5!`.
fn is_factorial(tokens: &[Token], index: usize) -> bool {
    tokens[index].is_symbol('!') && index > 0 && ends_operand(&tokens[index - 1])
}

/// Constants a function may be applied to without brackets, as in `sqrt pi`.
const CONSTANTS: &[&str] = &["pi", "π", "e", "tau", "τ", "phi"];

/// True when the token at `index` names a function and an argument follows it:
/// a bracket, a number or a constant. A word after a function name is more
/// often English ("log in", "abs min") than an argument.
fn is_function_call(tokens: &[Token], index: usize) -> bool {
    let token = tokens[index];
    if token.kind != Kind::Word || !is_function(token.text) {
        return false;
    }
    let after = tokens[index + 1..].iter().find(|t| t.kind != Kind::Space);
    after.is_some_and(|t| {
        t.is_symbol('(')
            || t.kind == Kind::Number
            || (t.kind == Kind::Word && CONSTANTS.contains(&t.text))
    })
}

pub(crate) fn is_function(word: &str) -> bool {
    FUNCTIONS.iter().any(|name| name.eq_ignore_ascii_case(word))
}

/// True for a word that combines the operands either side of it, such as `to`.
pub(crate) fn is_word_operator(word: &str) -> bool {
    WORD_OPERATORS
        .iter()
        .any(|operator| operator.eq_ignore_ascii_case(word))
}

/// True when the token at `index` is an operator with an operand on each side.
fn is_binary_operator(tokens: &[Token], index: usize) -> bool {
    let token = tokens[index];
    let is_operator = match token.kind {
        Kind::Symbol => BINARY_OPERATORS.iter().any(|&op| token.is_symbol(op)),
        Kind::Word => is_word_operator(token.text),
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
        || tokens::currency_symbol(token.text).is_some()
}

fn starts_operand(token: &Token) -> bool {
    matches!(token.kind, Kind::Number | Kind::Word)
        || token.is_symbol('(')
        || token.is_symbol('-')
        || token.is_symbol('+')
        || tokens::currency_symbol(token.text).is_some()
}
