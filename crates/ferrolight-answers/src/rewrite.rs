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
    pieces.iter().map(|piece| piece.text.as_str()).collect()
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
