//! A Query split into rough tokens: enough for the gate and the rewrite step to
//! reason about, without parsing the engine's whole grammar.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Digits, possibly with a decimal point, thousands commas, an exponent or a
    /// base prefix: `42`, `1,000.5`, `1e5`, `0xff`.
    Number,
    /// Letters and what may follow them in a name: `pi`, `km`, `report.pdf`.
    Word,
    /// Any other single character: `+`, `(`, `%`, `€`.
    Symbol,
    /// A run of white space.
    Space,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Token<'a> {
    pub(crate) kind: Kind,
    pub(crate) text: &'a str,
}

impl Token<'_> {
    pub(crate) fn is_symbol(&self, symbol: char) -> bool {
        self.kind == Kind::Symbol && self.text.starts_with(symbol)
    }
}

/// Anything with a kind and a text: a token, or a piece the rewrite step owns.
pub(crate) trait Lexeme {
    fn kind(&self) -> Kind;
    fn text(&self) -> &str;
}

impl Lexeme for Token<'_> {
    fn kind(&self) -> Kind {
        self.kind
    }

    fn text(&self) -> &str {
        self.text
    }
}

/// The ISO 4217 code for a currency symbol.
pub(crate) fn currency_symbol(symbol: &str) -> Option<&'static str> {
    Some(match symbol {
        "€" => "EUR",
        "$" => "USD",
        "£" => "GBP",
        "¥" => "JPY",
        "₹" => "INR",
        _ => return None,
    })
}

/// Words that ask for a conversion to the unit or base that follows them.
pub(crate) const CONVERSIONS: &[&str] = &["to", "in", "as"];

/// The index of the word that asks for a conversion, outside any brackets and
/// with something on each side, as `to` in `5 km to miles`.
pub(crate) fn conversion<L: Lexeme>(lexemes: &[L]) -> Option<usize> {
    let solid = |lexeme: &L| lexeme.kind() != Kind::Space;
    let mut depth = 0usize;
    let mut seen_operand = false;
    for (index, lexeme) in lexemes.iter().enumerate() {
        match (lexeme.kind(), lexeme.text()) {
            (Kind::Symbol, "(") => depth += 1,
            (Kind::Symbol, ")") => depth = depth.saturating_sub(1),
            (Kind::Word, word)
                if depth == 0
                    && seen_operand
                    && CONVERSIONS.iter().any(|w| w.eq_ignore_ascii_case(word))
                    && lexemes[index + 1..].iter().any(solid) =>
            {
                return Some(index);
            }
            _ => {}
        }
        seen_operand |= solid(lexeme);
    }
    None
}

/// Splits a Query into tokens. Concatenating their texts gives the Query back.
pub(crate) fn tokens(query: &str) -> Vec<Token<'_>> {
    let mut out = Vec::new();
    let mut rest = query;
    while let Some(first) = rest.chars().next() {
        let (kind, length) = if first.is_ascii_digit()
            || (first == '.' && rest[1..].starts_with(|c: char| c.is_ascii_digit()))
        {
            (Kind::Number, number_length(rest))
        } else if is_times(&out, rest) {
            (Kind::Symbol, 1)
        } else if starts_word(first) {
            (Kind::Word, word_length(rest))
        } else if first.is_whitespace() {
            (Kind::Space, length_while(rest, char::is_whitespace))
        } else {
            (Kind::Symbol, first.len_utf8())
        };
        let (text, after) = rest.split_at(length);
        out.push(Token { kind, text });
        rest = after;
    }
    out
}

/// True when `rest` starts with an `x` that stands for times: between numbers or
/// brackets, as in `3 x 4` or `3x4`. Anywhere else `x` is a letter.
fn is_times(before: &[Token], rest: &str) -> bool {
    let Some(after) = rest.strip_prefix(['x', 'X']) else {
        return false;
    };
    let follows_operand = before
        .iter()
        .rev()
        .find(|token| token.kind != Kind::Space)
        .is_some_and(|token| token.kind == Kind::Number || token.is_symbol(')'));
    let after = after.trim_start();
    let operand_follows = after.starts_with(|c: char| c.is_ascii_digit() || c == '(')
        || (after.starts_with('.') && after[1..].starts_with(|c: char| c.is_ascii_digit()));
    follows_operand && operand_follows
}

fn starts_word(c: char) -> bool {
    c.is_alphabetic() || c == '_' || c == '°'
}

fn length_while(text: &str, keep: impl Fn(char) -> bool) -> usize {
    text.char_indices()
        .find(|&(_, c)| !keep(c))
        .map_or(text.len(), |(index, _)| index)
}

fn number_length(text: &str) -> usize {
    let bytes = text.as_bytes();
    if bytes.len() > 2 && bytes[0] == b'0' {
        let valid: Option<fn(u8) -> bool> = match bytes[1] {
            b'x' | b'X' => Some(|b| b.is_ascii_hexdigit() || b == b'_'),
            b'b' | b'B' => Some(|b| matches!(b, b'0' | b'1' | b'_')),
            b'o' | b'O' => Some(|b| matches!(b, b'0'..=b'7' | b'_')),
            _ => None,
        };
        if let Some(valid) = valid {
            if valid(bytes[2]) {
                let digits = bytes[2..].iter().take_while(|&&b| valid(b)).count();
                return 2 + digits;
            }
        }
    }
    let mut end = 0;
    while end < bytes.len() {
        let b = bytes[end];
        let next_is_digit = bytes.get(end + 1).is_some_and(u8::is_ascii_digit);
        if b.is_ascii_digit() || b == b'_' || ((b == b'.' || b == b',') && next_is_digit) {
            end += 1;
        } else if (b == b'e' || b == b'E') && end > 0 && exponent_follows(&bytes[end + 1..]) {
            end += 1;
            if matches!(bytes[end], b'+' | b'-') {
                end += 1;
            }
        } else {
            break;
        }
    }
    end
}

/// True when `rest` is the digits of an exponent, as after the `e` in `1e5` or
/// `2e-3`, rather than a word such as the `e` in `3e`.
fn exponent_follows(rest: &[u8]) -> bool {
    let digits = match rest.first() {
        Some(b'+' | b'-') => &rest[1..],
        _ => rest,
    };
    digits.first().is_some_and(u8::is_ascii_digit)
        && !digits
            .iter()
            .find(|b| !b.is_ascii_digit())
            .is_some_and(|b| b.is_ascii_alphabetic())
}

fn word_length(text: &str) -> usize {
    let mut end = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((index, c)) = chars.next() {
        let continues = c.is_alphanumeric()
            || c == '_'
            || c == '°'
            || (c == '.'
                && chars
                    .peek()
                    .is_some_and(|&(_, next)| next.is_alphanumeric()));
        if !continues {
            break;
        }
        end = index + c.len_utf8();
    }
    end
}
