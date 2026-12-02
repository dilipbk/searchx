//! The rewrite step in front of the engine: it turns a Query into the expression
//! the engine should evaluate, fixing what the engine reads differently from a
//! person.

use crate::gate::is_function;
use crate::tokens::{Kind, Token};

/// A token the rewrite step owns, so it can change and insert them.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Piece {
    kind: Kind,
    text: String,
}

impl Piece {
    fn symbol(text: &str) -> Piece {
        Piece {
            kind: Kind::Symbol,
            text: text.to_string(),
        }
    }

    fn is(&self, symbol: &str) -> bool {
        self.kind == Kind::Symbol && self.text == symbol
    }
}

/// The expression the engine should evaluate for these tokens.
pub(crate) fn rewrite(tokens: &[Token]) -> String {
    let mut pieces: Vec<Piece> = tokens
        .iter()
        .map(|token| Piece {
            kind: token.kind,
            text: token.text.to_string(),
        })
        .collect();
    bracket_powered_calls(&mut pieces);
    apply_added_percentages(&mut pieces);
    divide_other_percentages(&mut pieces);
    pieces.iter().map(|piece| piece.text.as_str()).collect()
}

/// Any other percentage is a fraction: `200 * 15%` is 30, where the engine would
/// write 3000%. A `%` followed by an operand is left alone: `15% of 80` is the
/// engine's own, and `10 % 3` is a remainder.
fn divide_other_percentages(pieces: &mut Vec<Piece>) {
    let mut index = 0;
    while index < pieces.len() {
        if pieces[index].is("%") {
            let followed_by_operand = next_solid(pieces, index + 1).is_some_and(|after| {
                matches!(pieces[after].kind, Kind::Number | Kind::Word) || pieces[after].is("(")
            });
            let first = previous_solid(pieces, index).and_then(|last| {
                if pieces[last].kind == Kind::Number {
                    Some(last)
                } else if pieces[last].is(")") {
                    matching_open(pieces, last)
                } else {
                    None
                }
            });
            if let (false, Some(first)) = (followed_by_operand, first) {
                pieces[index] = Piece::symbol("/100)");
                pieces.insert(first, Piece::symbol("("));
                index += 1;
            }
        }
        index += 1;
    }
}

/// `120 + 15%` means 120 plus 15% of 120, so 138; the engine would read 120.15.
/// The same for `-`. The percentage applies to everything on its left, back to
/// the start of its bracket, so `100 + 10% + 10%` is 121.
fn apply_added_percentages(pieces: &mut Vec<Piece>) {
    let mut index = 0;
    while index < pieces.len() {
        if let Some(added) = added_percentage(pieces, index) {
            let left: String = pieces[added.left.clone()]
                .iter()
                .map(|p| p.text.as_str())
                .collect();
            let percentage: String = pieces[added.percentage.clone()]
                .iter()
                .map(|p| p.text.as_str())
                .collect();
            let replacement = format!(
                "({}) * (1 {} ({})/100)",
                left.trim(),
                added.operator,
                percentage
            );
            let start = added.left.start;
            pieces.splice(
                start..=index,
                [Piece {
                    kind: Kind::Word,
                    text: replacement,
                }],
            );
            index = start;
        }
        index += 1;
    }
}

/// Where the parts of `left ± percentage%` lie, for the `%` at `percent`.
struct AddedPercentage {
    left: std::ops::Range<usize>,
    operator: char,
    percentage: std::ops::Range<usize>,
}

fn added_percentage(pieces: &[Piece], percent: usize) -> Option<AddedPercentage> {
    if !pieces[percent].is("%") {
        return None;
    }
    // The percentage ends its term: nothing but `)`, `+`, `-` or the end follows.
    if let Some(after) = next_solid(pieces, percent + 1) {
        if !(pieces[after].is(")") || pieces[after].is("+") || pieces[after].is("-")) {
            return None;
        }
    }
    let last = previous_solid(pieces, percent)?;
    let first = if pieces[last].kind == Kind::Number {
        last
    } else if pieces[last].is(")") {
        matching_open(pieces, last)?
    } else {
        return None;
    };
    let operator_index = previous_solid(pieces, first)?;
    let operator = match pieces[operator_index].text.as_str() {
        "+" if pieces[operator_index].kind == Kind::Symbol => '+',
        "-" | "−" if pieces[operator_index].kind == Kind::Symbol => '-',
        _ => return None,
    };
    // A binary operator: an operand ends just before it.
    let before = previous_solid(pieces, operator_index)?;
    if pieces[before].is("(") || pieces[before].kind == Kind::Symbol && !pieces[before].is(")") {
        return None;
    }
    Some(AddedPercentage {
        left: group_start(pieces, operator_index)..operator_index,
        operator,
        percentage: first..last + 1,
    })
}

/// The index just after the unclosed `(` that encloses `index`, or 0.
fn group_start(pieces: &[Piece], index: usize) -> usize {
    let mut depth = 0usize;
    for i in (0..index).rev() {
        if pieces[i].is(")") {
            depth += 1;
        } else if pieces[i].is("(") {
            if depth == 0 {
                return i + 1;
            }
            depth -= 1;
        }
    }
    0
}

/// The index of the last piece before `before` that is not white space.
fn previous_solid(pieces: &[Piece], before: usize) -> Option<usize> {
    (0..before).rev().find(|&i| pieces[i].kind != Kind::Space)
}

/// The index of the `(` that the `)` at `close` closes.
fn matching_open(pieces: &[Piece], close: usize) -> Option<usize> {
    let mut depth = 0usize;
    for i in (0..=close).rev() {
        if pieces[i].is(")") {
            depth += 1;
        } else if pieces[i].is("(") {
            depth -= 1;
            if depth == 0 {
                return Some(i);
            }
        }
    }
    None
}

/// `sin(x)^2` means `(sin(x))^2`; the engine would read `sin((x)^2)`.
fn bracket_powered_calls(pieces: &mut Vec<Piece>) {
    let mut index = 0;
    while index < pieces.len() {
        if pieces[index].kind == Kind::Word && is_function(&pieces[index].text) {
            if let Some(open) = next_solid(pieces, index + 1).filter(|&i| pieces[i].is("(")) {
                if let Some(close) = matching_close(pieces, open) {
                    if next_solid(pieces, close + 1).is_some_and(|i| starts_power(pieces, i)) {
                        pieces.insert(close + 1, Piece::symbol(")"));
                        pieces.insert(index, Piece::symbol("("));
                        index += 1;
                    }
                }
            }
        }
        index += 1;
    }
}

/// True when a power operator, `^` or `**`, starts at `index`.
fn starts_power(pieces: &[Piece], index: usize) -> bool {
    pieces[index].is("^")
        || (pieces[index].is("*") && pieces.get(index + 1).is_some_and(|p| p.is("*")))
}

/// The index of the first piece at or after `from` that is not white space.
fn next_solid(pieces: &[Piece], from: usize) -> Option<usize> {
    (from..pieces.len()).find(|&i| pieces[i].kind != Kind::Space)
}

/// The index of the `)` that closes the `(` at `open`.
fn matching_close(pieces: &[Piece], open: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (index, piece) in pieces.iter().enumerate().skip(open) {
        if piece.is("(") {
            depth += 1;
        } else if piece.is(")") {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}
