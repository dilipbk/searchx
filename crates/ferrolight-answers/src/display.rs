//! How a number is written: shown to be read, copied to be pasted.

use crate::engine::Part;

/// The most significant digits an answer shows.
const SIGNIFICANT_DIGITS: usize = 10;

/// A number written two ways.
pub(crate) struct Written {
    pub(crate) shown: String,
    pub(crate) copied: String,
}

/// How the numbers in an answer are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Style {
    /// At most ten significant digits, or every digit of an exact integer of up
    /// to fifteen digits.
    Decimal {
        /// True when the engine did not round the numbers.
        exact: bool,
    },
    /// The engine's digits in another base, after the base's prefix.
    Base(u32),
    /// An amount of money, to the cent.
    Money,
}

/// Writes what an expression came to: each number in the given style, and the
/// text around it, such as a unit, as the engine wrote it.
pub(crate) fn value(parts: &[Part], style: Style) -> Option<Written> {
    let mut written = Written {
        shown: String::new(),
        copied: String::new(),
    };
    for part in parts {
        match part {
            Part::Number(number) => {
                let number = match style {
                    Style::Decimal { exact } => decimal(number, exact)?,
                    Style::Base(base) => in_base(number, base),
                    Style::Money => money(number)?,
                };
                written.shown.push_str(&number.shown);
                written.copied.push_str(&number.copied);
            }
            Part::Text(text) => {
                written.shown.push_str(text);
                written.copied.push_str(text);
            }
        }
    }
    Some(written)
}

/// Writes digits in another base, with the prefix that names the base where
/// there is one: `0x` for hexadecimal, `0b` for binary and `0o` for octal.
fn in_base(digits: &str, base: u32) -> Written {
    let prefix = match base {
        16 => "0x",
        2 => "0b",
        8 => "0o",
        _ => "",
    };
    let (sign, digits) = match digits.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", digits),
    };
    let text = format!("{sign}{prefix}{digits}");
    Written {
        shown: text.clone(),
        copied: text,
    }
}

/// Writes an amount of money to the cent, both decimal places kept (`80.00`), as
/// money is written. An amount under a cent keeps the decimal rule instead.
fn money(text: &str) -> Option<Written> {
    let (negative, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (integer, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    if integer.is_empty() || !(integer.bytes().chain(fraction.bytes())).all(|b| b.is_ascii_digit())
    {
        return None;
    }
    let mut cents: Vec<u8> = integer
        .bytes()
        .chain(fraction.bytes().chain(std::iter::repeat(b'0')).take(2))
        .collect();
    if cents.iter().all(|&digit| digit == b'0') {
        return decimal(text, false);
    }
    if fraction
        .as_bytes()
        .get(2)
        .is_some_and(|&digit| digit >= b'5')
        && carry(&mut cents)
    {
        // All nines: `carry` left 1 and zeros, one digit short.
        cents.push(b'0');
    }
    let cents = String::from_utf8(cents).ok()?;
    let (whole, hundredths) = cents.split_at(cents.len() - 2);
    let whole = whole.trim_start_matches('0');
    let whole = if whole.is_empty() { "0" } else { whole };
    let sign = if negative { "-" } else { "" };
    Some(Written {
        shown: format!("{sign}{}.{hundredths}", grouped(whole)),
        copied: format!("{sign}{whole}.{hundredths}"),
    })
}

/// The most digits of an exact integer written in full.
const INTEGER_DIGITS: usize = 15;

/// Writes a plain decimal such as `-1234.5678`, rounded to at most ten
/// significant digits, without trailing zeros. An integer the engine did not
/// round (`exact`) is written in full up to fifteen digits.
fn decimal(text: &str, exact: bool) -> Option<Written> {
    let (negative, unsigned) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let (integer, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    if integer.is_empty() || !integer.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let whole = integer.trim_start_matches('0');
    if exact
        && !whole.is_empty()
        && whole.len() <= INTEGER_DIGITS
        && fraction.bytes().all(|b| b == b'0')
    {
        let sign = if negative { "-" } else { "" };
        return Some(Written {
            shown: format!("{sign}{}", grouped(whole)),
            copied: format!("{sign}{whole}"),
        });
    }

    // The value is 0.<digits> × 10^point.
    let mut digits: Vec<u8> = integer.bytes().chain(fraction.bytes()).collect();
    let mut point = integer.len() as i64;
    let leading_zeros = digits.iter().take_while(|&&d| d == b'0').count();
    digits.drain(..leading_zeros);
    point -= leading_zeros as i64;
    if digits.is_empty() {
        return Some(Written {
            shown: "0".to_string(),
            copied: "0".to_string(),
        });
    }

    // True when rounding dropped only zeros.
    let mut lossless = true;
    if digits.len() > SIGNIFICANT_DIGITS {
        lossless = digits[SIGNIFICANT_DIGITS..].iter().all(|&d| d == b'0');
        let round_up = digits[SIGNIFICANT_DIGITS] >= b'5';
        digits.truncate(SIGNIFICANT_DIGITS);
        if round_up && carry(&mut digits) {
            point += 1;
        }
    }
    while digits.len() > 1 && digits.last() == Some(&b'0') {
        digits.pop();
    }

    let digits = String::from_utf8(digits).ok()?;
    let sign = if negative { "-" } else { "" };
    // Written in full, a number this large or small is hard to read, and a
    // rounded one longer than ten digits would show zeros that are not its own.
    let exponent = point - 1;
    if !(-6..15).contains(&exponent) || (point > SIGNIFICANT_DIGITS as i64 && !lossless) {
        let (first, rest) = digits.split_at(1);
        let dot = if rest.is_empty() { "" } else { "." };
        let text = format!("{sign}{first}{dot}{rest}e{exponent}");
        return Some(Written {
            shown: text.clone(),
            copied: text,
        });
    }
    let (whole, fraction) = if point <= 0 {
        (
            "0".to_string(),
            format!("{}{digits}", "0".repeat(point.unsigned_abs() as usize)),
        )
    } else if point as usize >= digits.len() {
        (
            format!("{digits}{}", "0".repeat(point as usize - digits.len())),
            String::new(),
        )
    } else {
        let (whole, fraction) = digits.split_at(point as usize);
        (whole.to_string(), fraction.to_string())
    };
    let dot = if fraction.is_empty() { "" } else { "." };
    Some(Written {
        shown: format!("{sign}{}{dot}{fraction}", grouped(&whole)),
        copied: format!("{sign}{whole}{dot}{fraction}"),
    })
}

/// Adds one to the last digit. Returns true when the carry ran off the front,
/// leaving `1` followed by zeros.
fn carry(digits: &mut [u8]) -> bool {
    for digit in digits.iter_mut().rev() {
        if *digit == b'9' {
            *digit = b'0';
        } else {
            *digit += 1;
            return false;
        }
    }
    digits[0] = b'1';
    true
}

/// Puts a comma between each group of three digits, counting from the right.
fn grouped(integer: &str) -> String {
    let mut out = String::with_capacity(integer.len() + integer.len() / 3);
    for (index, digit) in integer.chars().enumerate() {
        if index > 0 && (integer.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}
