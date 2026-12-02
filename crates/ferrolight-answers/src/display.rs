//! How a number is written: shown to be read, copied to be pasted.

use crate::engine::Part;

/// The most significant digits an answer shows.
const SIGNIFICANT_DIGITS: usize = 10;

/// A number written two ways.
pub(crate) struct Written {
    pub(crate) shown: String,
    pub(crate) copied: String,
}

/// Writes what an expression came to: each number by the rule below, and the
/// text around it, such as a unit, as the engine wrote it. A number in another
/// base is written as the engine gave its digits, after the base's prefix.
pub(crate) fn value(parts: &[Part], base: Option<u32>) -> Option<Written> {
    let mut written = Written {
        shown: String::new(),
        copied: String::new(),
    };
    for part in parts {
        match part {
            Part::Number(number) => {
                let number = match base {
                    None => decimal(number)?,
                    Some(base) => in_base(number, base),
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

/// Writes a plain decimal such as `-1234.5678`, rounded to at most ten
/// significant digits, without trailing zeros.
fn decimal(text: &str) -> Option<Written> {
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

    let mut exact = true;
    if digits.len() > SIGNIFICANT_DIGITS {
        exact = digits[SIGNIFICANT_DIGITS..].iter().all(|&d| d == b'0');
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
    if !(-6..15).contains(&exponent) || (point > SIGNIFICANT_DIGITS as i64 && !exact) {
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
