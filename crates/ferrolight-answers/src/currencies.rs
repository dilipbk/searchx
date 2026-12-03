//! Currencies however people write them: an ISO code (`npr`), a symbol (`₹`,
//! `$`, `रु`), an abbreviation (`nrs`, `rs.`, `us$`), a name in the singular or
//! plural, with or without its country (`rupees`, `nepali rupees`, `us dollar`),
//! or the country or its people alone (`nepal`, `japanese`).
//!
//! Before the gate, a Query's tokens are read for currencies where one can
//! stand: right after an amount (`100 nepalese rupees`), right before one
//! (`usd 100`, `$100`, `Rs.100`) and after the conversion word (`to nrs`,
//! `in nepal`). There, each becomes its ISO 4217 code, after the amount, as the
//! engine reads money: `$100 in rupees` becomes `100 USD in NPR` on a computer
//! set to Nepal. Anywhere else a word is left alone, and so is a name followed
//! by another word (`5 us gallons`). An ISO code is left as it is typed, for
//! the engine, except before an amount, where it moves after it.
//!
//! The ways of writing each currency are generated from CLDR into
//! `currency_names`, which lists every name several currencies share with its
//! default. Such a name ("rupees", "dollars", "$") means the currency of the
//! computer's region when that region uses one of them, and otherwise the
//! default: the answer shows the ISO code, so the reading is visible.

use crate::currency_names::{MAX_WORDS, NAMES, TERRITORIES};
use crate::gate::is_word_operator;
use crate::source::CURRENCIES;
use crate::tokens::{self, Kind, Token};

/// Symbols that separate the words of a name, as in `Bosnia-Herzegovina`.
const SEPARATORS: &[&str] = &[
    "-", "\u{2010}", "\u{2011}", "\u{2012}", "\u{2013}", "\u{2014}",
];

/// Symbols left out of a name, joining what is either side: the full stop of
/// an abbreviation (`rs.`, `u.s.`) and an apostrophe (`Côte d’Ivoire`).
const DROPPED: &[&str] = &[".", "'", "\u{2019}"];

/// Symbols an operand can start after: an operator or an opening bracket.
const OPERAND_STARTS: &[&str] = &["+", "-", "\u{2212}", "*", "×", "/", "÷", "^", "(", ",", "="];

/// The tokens with each currency written where one can stand replaced by its
/// ISO 4217 code, put after its amount. A name several currencies share is
/// read as the one `region` (an ISO 3166 code such as `NP`) uses, if any.
pub(crate) fn read<'q>(tokens: &[Token<'q>], region: Option<&str>) -> Vec<Token<'q>> {
    let target = tokens::conversion(tokens).and_then(|index| next_solid(tokens, index + 1));
    let mut read = Vec::with_capacity(tokens.len());
    let mut index = 0;
    while index < tokens.len() {
        if let Some((amount, code, next)) = before_amount(tokens, index, region) {
            read.extend([amount, space(), word(code)]);
            index = next;
            continue;
        }
        if follows_amount(tokens, index) || Some(index) == target {
            if let Some((end, code)) = standing_alone(tokens, index, region) {
                read.push(word(code));
                index = end;
                continue;
            }
        }
        read.push(tokens[index]);
        index += 1;
    }
    read
}

/// True for a symbol that stands for a currency, such as `€` or `₹`.
pub(crate) fn is_symbol(text: &str) -> bool {
    !text.chars().any(char::is_alphanumeric) && find(text).0.is_some()
}

fn word(code: &'static str) -> Token<'static> {
    Token {
        kind: Kind::Word,
        text: code,
    }
}

fn space() -> Token<'static> {
    Token {
        kind: Kind::Space,
        text: " ",
    }
}

/// A currency written at `start` just before an amount, as in `usd 100`,
/// `$100` or `Rs.100`: the amount, the currency's code and the index after the
/// amount. Only where an operand starts: at the start, or after an operator,
/// an opening bracket or a word such as `to`.
fn before_amount<'q>(
    tokens: &[Token<'q>],
    start: usize,
    region: Option<&str>,
) -> Option<(Token<'q>, &'static str, usize)> {
    let starts_operand = match previous_solid(tokens, start) {
        None => true,
        Some(before) => {
            let token = tokens[before];
            match token.kind {
                Kind::Symbol => OPERAND_STARTS.contains(&token.text),
                Kind::Word => is_word_operator(token.text),
                _ => false,
            }
        }
    };
    if !starts_operand {
        return None;
    }
    if let Some((amount, codes)) = glued(tokens[start]) {
        return Some((amount, resolve(codes, region), start + 1));
    }
    let mut names = phrases(tokens, start);
    if tokens[start].kind == Kind::Word {
        names.extend(code(tokens[start].text).map(|codes| (start + 1, codes)));
    }
    names.sort_by_key(|&(end, _)| end);
    names.into_iter().rev().find_map(|(end, codes)| {
        let spaced = tokens.get(end).is_some_and(|t| t.kind == Kind::Space);
        let at = if spaced { end + 1 } else { end };
        let amount = *tokens.get(at).filter(|t| t.kind == Kind::Number)?;
        Some((amount, resolve(codes, region), at + 1))
    })
}

/// A currency and an amount the lexer read as one word, as `Rs100`, `npr100`
/// or `Rs.100` (it reads digits after letters, and a full stop between them,
/// as part of a name such as `mp3` or `report.pdf`): the amount, and the
/// currencies the word before it may mean.
fn glued<'q>(token: Token<'q>) -> Option<(Token<'q>, &'static [&'static str])> {
    if token.kind != Kind::Word {
        return None;
    }
    let at = token.text.find(|c: char| c.is_ascii_digit())?;
    let (name, amount) = token.text.split_at(at);
    let name = name.strip_suffix('.').unwrap_or(name);
    let digits = |text: &str| !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let is_amount = match amount.split_once('.') {
        Some((whole, fraction)) => digits(whole) && digits(fraction),
        None => digits(amount),
    };
    if !is_amount {
        return None;
    }
    let mut written = String::new();
    push_word(name, &mut written);
    let codes = find(&written).0.or_else(|| code(name))?;
    let amount = Token {
        kind: Kind::Number,
        text: amount,
    };
    Some((amount, codes))
}

/// The currency whose ISO 4217 code `text` is, in any case.
fn code(text: &str) -> Option<&'static [&'static str]> {
    CURRENCIES
        .iter()
        .find(|code| code.eq_ignore_ascii_case(text))
        .map(std::slice::from_ref)
}

/// True when the token at `index` comes right after an amount, as `usd` in
/// `100 usd` or `100usd`.
fn follows_amount(tokens: &[Token], index: usize) -> bool {
    let number = |at: usize| tokens.get(at).is_some_and(|t| t.kind == Kind::Number);
    match index {
        0 => false,
        1 => number(0),
        _ => number(index - 1) || (tokens[index - 1].kind == Kind::Space && number(index - 2)),
    }
}

/// The longest currency name starting at `start` that ends where a currency
/// can end: at the end, or before a symbol or a word such as `to`. Returns the
/// index after it and its code.
fn standing_alone(
    tokens: &[Token],
    start: usize,
    region: Option<&str>,
) -> Option<(usize, &'static str)> {
    phrases(tokens, start)
        .into_iter()
        .rev()
        .find(|&(end, _)| {
            next_solid(tokens, end).is_none_or(|after| {
                tokens[after].kind != Kind::Word || is_word_operator(tokens[after].text)
            })
        })
        .map(|(end, codes)| (end, resolve(codes, region)))
}

/// Every currency name in [`NAMES`] that the tokens from `start` spell, shortest
/// first, each with the index after it and the currencies it may mean. A name is
/// built from the tokens as the generator writes the names: in lower case, words
/// one space apart, `&` as the word "and", a hyphen or dash as a space, and full
/// stops and apostrophes dropped.
fn phrases(tokens: &[Token], start: usize) -> Vec<(usize, &'static [&'static str])> {
    let mut found = Vec::new();
    let mut name = String::new();
    let mut words = 1;
    // Whether white space or a separator came since the last part of the name.
    let mut apart = false;
    // Whether no longer name starts with this one, so that only a full stop
    // may follow it, as in `rs.`.
    let mut complete = false;
    for (index, token) in tokens.iter().enumerate().skip(start) {
        let text = token.text;
        let dropped = token.kind == Kind::Symbol && DROPPED.contains(&text);
        if token.kind == Kind::Number || (complete && !dropped) {
            break;
        }
        match token.kind {
            Kind::Space => apart = true,
            Kind::Symbol if SEPARATORS.contains(&text) => apart = true,
            Kind::Symbol if dropped => {
                if let (Some(codes), _) = find(&name) {
                    found.push((index + 1, codes));
                }
                if complete {
                    break;
                }
            }
            _ => {
                let and = text == "&";
                if !name.is_empty() && (apart || and) {
                    name.push(' ');
                    words += 1;
                }
                if words > MAX_WORDS {
                    break;
                }
                if and {
                    name.push_str("and");
                } else {
                    push_word(text, &mut name);
                }
                apart = and;
                let (codes, longer) = find(&name);
                if let Some(codes) = codes {
                    found.push((index + 1, codes));
                }
                complete = !longer;
            }
        }
        if name.is_empty() {
            // A name starts with a word or a symbol, never white space, a
            // separator or a full stop.
            break;
        }
    }
    found
}

/// Appends a word or symbol of a name to `name` as [`NAMES`] writes it: in
/// lower case, without the full stops a word may hold (`u.s`).
fn push_word(text: &str, name: &mut String) {
    name.extend(
        text.chars()
            .filter(|&c| c != '.')
            .flat_map(char::to_lowercase),
    );
}

/// The currencies `name` may mean, if it is in [`NAMES`], and whether a longer
/// name starts with it.
fn find(name: &str) -> (Option<&'static [&'static str]>, bool) {
    let at = NAMES.partition_point(|&(key, _)| key < name);
    let exact = NAMES
        .get(at)
        .filter(|&&(key, _)| key == name)
        .map(|&(_, codes)| codes);
    let next = at + usize::from(exact.is_some());
    let longer = NAMES
        .get(next)
        .is_some_and(|&(key, _)| key.starts_with(name));
    (exact, longer)
}

/// The one of `codes` the region uses, if it uses any; otherwise the first,
/// the default.
fn resolve(codes: &'static [&'static str], region: Option<&str>) -> &'static str {
    if let [only] = codes {
        return only;
    }
    let used = region.and_then(|region| {
        let region = region.to_ascii_uppercase();
        TERRITORIES
            .binary_search_by(|&(code, _)| code.cmp(region.as_str()))
            .ok()
            .map(|at| TERRITORIES[at].1)
    });
    used.into_iter()
        .flatten()
        .find(|code| codes.contains(code))
        .copied()
        .unwrap_or(codes[0])
}

fn previous_solid(tokens: &[Token], before: usize) -> Option<usize> {
    (0..before).rev().find(|&i| tokens[i].kind != Kind::Space)
}

fn next_solid(tokens: &[Token], from: usize) -> Option<usize> {
    (from..tokens.len()).find(|&i| tokens[i].kind != Kind::Space)
}
