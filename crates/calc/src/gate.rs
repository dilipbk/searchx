//! Decides whether a query is worth evaluating as maths.
//!
//! The rules follow what other launchers converged on after false-positive
//! reports (research addendum, section C8):
//!
//! - the query needs a number (or a constant such as `pi`) *and* an operator,
//!   a function or a conversion, so a bare `42`, `3d` or `5 km` is not shown;
//! - every word must be a known maths word (a function, constant, unit or
//!   keyword), so `1password`, `v1.2.3` and `todo.org` are not shown;
//! - `=` anywhere is rejected, so `NAME=value` strings are not read as
//!   equations;
//! - numbers with more than one dot (`1.2.3`, IP addresses) are rejected;
//! - hyphenated digit groups shaped like dates or phone numbers (`2024-05`,
//!   `12-2025`, `555-1234`) are rejected, while `10-3` still calculates.
//!
//! A leading `=` in the launcher bypasses this gate; see
//! [`crate::Calculator::evaluate`].

/// Returns true when `query` looks like a calculation.
pub fn looks_like_math(query: &str) -> bool {
    let query = query.trim();
    if query.is_empty() || is_date_or_phone_shape(query) {
        return false;
    }
    let Some(tokens) = lex(query) else {
        return false;
    };

    let mut has_value = false;
    let mut has_operator = false;
    let mut prev: Option<&Token> = None;
    for token in &tokens {
        let after_operand = prev.is_some_and(Token::ends_operand);
        match token {
            Token::Number { dots, .. } => {
                if *dots > 1 {
                    return false;
                }
                has_value = true;
            }
            Token::Word { text, after_degree } => {
                let word = text.to_lowercase();
                let word = word.as_str();
                if CONSTANTS.contains(&word) {
                    has_value = true;
                    // `2 pi` is implicit multiplication.
                    if matches!(prev, Some(Token::Number { .. })) {
                        has_operator = true;
                    }
                } else if FUNCTIONS.contains(&word) || KEYWORDS.contains(&word) {
                    has_operator = true;
                } else if UNITS.contains(&word)
                    || BASES.contains(&word)
                    || CURRENCIES.contains(&word)
                {
                    // allowed, but neither a value nor an operator
                } else if *after_degree && DEGREE_UNITS.contains(&word) {
                    // `°C`, `°F`, `°K`
                } else {
                    return false;
                }
            }
            Token::Infix => {
                if after_operand {
                    has_operator = true;
                }
            }
            Token::Postfix => {
                if after_operand {
                    has_operator = true;
                }
            }
            Token::Root => has_operator = true,
            Token::Currency | Token::Degree | Token::Open | Token::Close | Token::Comma => {}
        }
        prev = Some(token);
    }
    has_value && has_operator
}

#[derive(Debug)]
enum Token {
    Number {
        dots: usize,
    },
    Word {
        text: String,
        after_degree: bool,
    },
    /// `+ - * / ^ & | << >>` and their Unicode forms.
    Infix,
    /// `!` and `%`.
    Postfix,
    /// `√`.
    Root,
    /// `$ £ ¥ € ₺`.
    Currency,
    Degree,
    Open,
    Close,
    Comma,
}

impl Token {
    fn ends_operand(&self) -> bool {
        matches!(
            self,
            Token::Number { .. }
                | Token::Word { .. }
                | Token::Close
                | Token::Postfix
                | Token::Degree
                | Token::Currency
        )
    }
}

/// Splits the query into tokens, or returns `None` if it contains a
/// character the gate does not allow (including `=`).
fn lex(query: &str) -> Option<Vec<Token>> {
    let chars: Vec<char> = query.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() || (c == '.' && next.is_some_and(|n| n.is_ascii_digit())) {
            let (len, dots) = lex_number(&chars[i..]);
            tokens.push(Token::Number { dots });
            i += len;
        } else if c.is_alphabetic() {
            let start = i;
            while i < chars.len() && chars[i].is_alphabetic() {
                i += 1;
            }
            let after_degree = start > 0 && chars[start - 1] == '°';
            tokens.push(Token::Word {
                text: chars[start..i].iter().collect(),
                after_degree,
            });
        } else {
            let token = match c {
                '+' | '-' | '−' | '*' | '×' | '/' | '÷' | '^' | '&' | '|' => Token::Infix,
                '<' | '>' if next == Some(c) => {
                    i += 1;
                    Token::Infix
                }
                '!' | '%' => Token::Postfix,
                '√' => Token::Root,
                '$' | '£' | '¥' | '€' | '₺' => Token::Currency,
                '°' => Token::Degree,
                '(' => Token::Open,
                ')' => Token::Close,
                ',' => Token::Comma,
                _ => return None,
            };
            tokens.push(token);
            i += 1;
        }
    }
    Some(tokens)
}

/// Returns the length in chars of the number at the start of `chars`, and how
/// many dots it contains.
fn lex_number(chars: &[char]) -> (usize, usize) {
    let at = |i: usize| chars.get(i).copied();
    // 0x, 0b and 0o literals.
    if at(0) == Some('0') {
        let radix = match at(1) {
            Some('x' | 'X') => Some(16),
            Some('b' | 'B') => Some(2),
            Some('o' | 'O') => Some(8),
            _ => None,
        };
        if let Some(radix) = radix
            && at(2).is_some_and(|c| c.is_digit(radix))
        {
            let mut i = 2;
            while at(i).is_some_and(|c| c.is_digit(radix) || c == '_') {
                i += 1;
            }
            return (i, 0);
        }
    }

    let mut i = 0;
    let mut dots = 0;
    loop {
        match at(i) {
            Some(c) if c.is_ascii_digit() || c == '_' => i += 1,
            // A dot or comma is part of the number only when a digit follows,
            // so `max(1, 2)` keeps its argument separator.
            Some('.') if at(i + 1).is_some_and(|c| c.is_ascii_digit()) => {
                dots += 1;
                i += 1;
            }
            Some(',') if at(i + 1).is_some_and(|c| c.is_ascii_digit()) => i += 1,
            _ => break,
        }
    }
    // Exponent: 1e10, 1e-5, 2.5E+3.
    if matches!(at(i), Some('e' | 'E')) {
        let digits_at = if matches!(at(i + 1), Some('+' | '-')) {
            i + 2
        } else {
            i + 1
        };
        if at(digits_at).is_some_and(|c| c.is_ascii_digit()) {
            i = digits_at;
            while at(i).is_some_and(|c| c.is_ascii_digit()) {
                i += 1;
            }
        }
    }
    (i, dots)
}

/// Hyphen-joined digit groups with no spaces, shaped like a date
/// (`2026-12-02`, `2024-05`, `12-2025`, or `2024-` mid-typing) or a phone
/// number (`555-1234`, `555-123-4567`). Plain subtraction such as `10-3`
/// passes.
fn is_date_or_phone_shape(query: &str) -> bool {
    if !query.contains('-')
        || query.starts_with('-')
        || !query.chars().all(|c| c.is_ascii_digit() || c == '-')
    {
        return false;
    }
    let groups: Vec<usize> = query.split('-').map(str::len).collect();
    match groups[..] {
        [a, b] => (a == 4 && b <= 2) || (a <= 2 && b == 4) || (a == 3 && b == 4),
        _ => groups.len() >= 3,
    }
}

/// Function names. A function counts as an operator.
const FUNCTIONS: &[&str] = &[
    "sin", "cos", "tan", "asin", "acos", "atan", "sinh", "cosh", "tanh", "asinh", "acosh", "atanh",
    "sqrt", "cbrt", "ln", "log", "exp", "abs", "floor", "ceil", "round", "max", "min",
];

/// Keywords that act as operators or conversions.
const KEYWORDS: &[&str] = &["to", "in", "as", "of", "mod", "per", "xor", "and", "or"];

const CONSTANTS: &[&str] = &["pi", "π", "e", "tau", "τ"];

/// Conversion targets such as `255 to hex`.
const BASES: &[&str] = &[
    "hex",
    "hexadecimal",
    "binary",
    "bin",
    "octal",
    "oct",
    "decimal",
    "dec",
];

/// Currency names and the ISO codes the ECB publishes (compared in lower
/// case, as fend accepts `usd`). Codes without a rate pass the gate but fend
/// then fails, so no row is shown.
const CURRENCIES: &[&str] = &[
    "dollar", "dollars", "euro", "euros", "cent", "cents", "aud", "brl", "cad", "chf", "cny",
    "czk", "dkk", "eur", "gbp", "hkd", "huf", "idr", "ils", "inr", "isk", "jpy", "krw", "mxn",
    "myr", "nok", "nzd", "php", "pln", "ron", "sek", "sgd", "thb", "try", "usd", "zar",
];

/// Temperature letters, allowed only straight after `°`.
const DEGREE_UNITS: &[&str] = &["c", "f", "k"];

/// Unit words allowed in a global query, compared in lower case. Kept to
/// common, unambiguous names; anything else needs a leading `=`.
/// Single letters that are also everyday words (`a`, `n`, `v`) are left out.
const UNITS: &[&str] = &[
    // length
    "m",
    "km",
    "cm",
    "mm",
    "um",
    "µm",
    "nm",
    "mi",
    "mile",
    "miles",
    "ft",
    "foot",
    "feet",
    "inch",
    "inches",
    "yd",
    "yard",
    "yards",
    "nmi",
    "meter",
    "meters",
    "metre",
    "metres",
    "kilometer",
    "kilometers",
    "kilometre",
    "kilometres",
    "centimeter",
    "centimeters",
    "centimetre",
    "centimetres",
    "millimeter",
    "millimeters",
    "millimetre",
    "millimetres",
    // mass
    "g",
    "kg",
    "mg",
    "µg",
    "lb",
    "lbs",
    "pound",
    "pounds",
    "oz",
    "ounce",
    "ounces",
    "gram",
    "grams",
    "kilogram",
    "kilograms",
    "tonne",
    "tonnes",
    "ton",
    "tons",
    "stone",
    // time
    "s",
    "sec",
    "secs",
    "second",
    "seconds",
    "ms",
    "µs",
    "ns",
    "min",
    "mins",
    "minute",
    "minutes",
    "h",
    "hr",
    "hrs",
    "hour",
    "hours",
    "day",
    "days",
    "week",
    "weeks",
    "month",
    "months",
    "year",
    "years",
    // volume and area
    "l",
    "ml",
    "liter",
    "liters",
    "litre",
    "litres",
    "gal",
    "gallon",
    "gallons",
    "cup",
    "cups",
    "pint",
    "pints",
    "quart",
    "quarts",
    "tbsp",
    "tsp",
    "acre",
    "acres",
    "hectare",
    "hectares",
    "ha",
    // temperature
    "celsius",
    "fahrenheit",
    "kelvin",
    // speed
    "mph",
    "kph",
    "kmh",
    "knot",
    "knots",
    // data
    "b",
    "kb",
    "mb",
    "gb",
    "tb",
    "pb",
    "kib",
    "mib",
    "gib",
    "tib",
    "byte",
    "bytes",
    "bit",
    "bits",
    "kilobyte",
    "kilobytes",
    "megabyte",
    "megabytes",
    "gigabyte",
    "gigabytes",
    "terabyte",
    "terabytes",
    // energy, power, electricity, frequency, pressure
    "j",
    "kj",
    "cal",
    "kcal",
    "joule",
    "joules",
    "calorie",
    "calories",
    "w",
    "kw",
    "watt",
    "watts",
    "wh",
    "kwh",
    "hp",
    "volt",
    "volts",
    "amp",
    "amps",
    "ohm",
    "ohms",
    "hz",
    "khz",
    "mhz",
    "ghz",
    "pa",
    "kpa",
    "bar",
    "psi",
    "atm",
    "newton",
    "newtons",
    // angles and counts
    "deg",
    "degree",
    "degrees",
    "rad",
    "radian",
    "radians",
    "percent",
    "dozen",
    "thousand",
    "million",
    "billion",
];

#[cfg(test)]
mod tests {
    use super::looks_like_math;

    #[track_caller]
    fn yes(q: &str) {
        assert!(looks_like_math(q), "{q:?} should pass the gate");
    }

    #[track_caller]
    fn no(q: &str) {
        assert!(!looks_like_math(q), "{q:?} should not pass the gate");
    }

    #[test]
    fn needs_an_operator_function_or_conversion() {
        yes("1 + 2");
        yes("1+2");
        yes("3 * 4");
        yes("2^8");
        yes("5!");
        yes("50%");
        yes("5 % 2");
        yes("sqrt(2)");
        yes("sqrt 2");
        yes("5 km to miles");
        yes("15% of 120");
        yes("1 << 4");
        yes("5 & 3");
        yes("2 × 3");
        yes("6 ÷ 4");
        yes("5 − 2");
        no("42");
        no("-5");
        no("3.14");
        no("1e10");
        no("5 km");
        no("pi");
    }

    #[test]
    fn needs_a_number_or_constant() {
        yes("pi * 2");
        yes("2 pi");
        no("+");
        no("sqrt()");
        no("km to miles");
    }

    #[test]
    fn every_word_must_be_a_known_maths_word() {
        yes("ln(10)");
        yes("5ft to m");
        yes("10 lb to kg");
        yes("1 GB to MB");
        yes("100 °F to °C");
        yes("100 fahrenheit to celsius");
        yes("255 to hex");
        yes("2 π * 3");
        no("1password");
        no("v1.2.3");
        no("hello world");
        no("1 + banana");
        no("ασδφ + 1");
        no("todo.org");
        no("model.pt");
        no("5 F");
    }

    #[test]
    fn hex_binary_octal_literals_are_numbers() {
        yes("0xFF + 0b1010");
        yes("0o17 * 2");
        no("0xZZ + 1");
    }

    #[test]
    fn rejects_assignment_and_unknown_symbols() {
        no("SDL_VIDEODRIVER=");
        no("a = 5");
        no("1 + 2 = 3");
        no("1 + 2?");
        no("5:30 + 1");
    }

    #[test]
    fn allows_currencies() {
        yes("10 USD to EUR");
        yes("10 usd to eur");
        yes("100 EUR + 10%");
        yes("£10 to $");
        yes("10 ¥ to €");
        yes("10 dollars to euros");
        yes("10 GBP + 5 EUR");
        no("10 USD");
        no("USD to EUR");
        no("$");
    }

    #[test]
    fn rejects_numbers_with_several_dots() {
        no("1.2.3");
        no("192.168.1.1");
        no("1.2.3 + 1");
    }

    #[test]
    fn rejects_date_and_phone_shapes() {
        no("2026-12-02");
        no("2024-05");
        no("2024-5");
        no("2024-0");
        no("2024-");
        no("12-2025");
        no("555-1234");
        no("555-123-4567");
        no("1-2-3");
        yes("10-3");
        yes("100-50");
        yes("2024 - 5");
        yes("2024-05+1");
    }

    #[test]
    fn allows_thousands_separators_and_function_arguments() {
        yes("1,000 + 1");
        yes("max(1, 2)");
    }

    #[test]
    fn empty_is_not_maths() {
        no("");
        no("   ");
    }
}
