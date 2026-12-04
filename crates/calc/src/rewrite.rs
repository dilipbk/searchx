//! Rewrites a query so fend-core evaluates it the way launcher users expect.
//!
//! Two fend-core behaviours surprise launcher users (research addendum, C3):
//!
//! - **Percent.** fend treats `%` as the number 0.01, so `120 + 15%` is
//!   120.15. Calculators such as qalc, kalker and Soulver give 138. The fend
//!   issues asking for this (#264, #379) are open with no maintainer
//!   commitment. We rewrite a `± N%` term in a sum to apply to the running
//!   total: `120 + 15%` → `(120) * (1 + 15/100)`. Any other `N%` becomes
//!   `(N/100)`, so `120 * 15%` is 18 instead of `1800%`. `15% of 120` and
//!   the modulo `5 % 2` are left for fend.
//! - **Function powers.** fend parses `sin(x)^2` as `sin(x^2)` (issue #76,
//!   open since 2021). We wrap the call: `(sin(x))^2`.
//!
//! Parenthesised groups are rewritten from the inside out. If the
//! parentheses do not balance (the user is mid-typing), only the Unicode
//! operators are normalised.

/// Returns the expression to hand to fend-core.
pub fn rewrite(query: &str) -> String {
    let normalised: String = query
        .chars()
        .map(|c| match c {
            '×' => '*',
            '÷' => '/',
            '−' => '-',
            c => c,
        })
        .collect();
    if !parens_balance(&normalised) || normalised.chars().any(is_placeholder) {
        return normalised;
    }
    let mut groups = Vec::new();
    rewrite_balanced(&normalised, &mut groups)
}

fn parens_balance(s: &str) -> bool {
    let mut depth = 0usize;
    for c in s.chars() {
        match c {
            '(' => depth += 1,
            ')' => match depth.checked_sub(1) {
                Some(d) => depth = d,
                None => return false,
            },
            _ => {}
        }
    }
    depth == 0
}

// Each parenthesised group is replaced by one private-use character while its
// level is rewritten, so the level can be handled as a flat string. `groups`
// holds the final text of each placeholder, parentheses included.
const PLACEHOLDER_BASE: u32 = 0xE000;
const PLACEHOLDER_LIMIT: u32 = 0xF8FF;

fn is_placeholder(c: char) -> bool {
    (PLACEHOLDER_BASE..=PLACEHOLDER_LIMIT).contains(&(c as u32))
}

fn placeholder(groups: &mut Vec<String>, text: String) -> char {
    let index = u32::try_from(groups.len()).expect("too many groups");
    groups.push(text);
    char::from_u32(PLACEHOLDER_BASE + index)
        .filter(|c| is_placeholder(*c))
        .expect("too many groups")
}

fn expand(level: &str, groups: &[String]) -> String {
    let mut out = String::with_capacity(level.len());
    for c in level.chars() {
        if is_placeholder(c) {
            out.push_str(&groups[(c as u32 - PLACEHOLDER_BASE) as usize]);
        } else {
            out.push(c);
        }
    }
    out
}

/// Rewrites a string whose parentheses balance and returns the final text.
fn rewrite_balanced(s: &str, groups: &mut Vec<String>) -> String {
    // Collapse each top-level group into a placeholder, rewriting its inside.
    let mut level = String::with_capacity(s.len());
    let mut depth = 0;
    let mut inner_start = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => {
                if depth == 0 {
                    inner_start = i + 1;
                }
                depth += 1;
            }
            ')' => {
                depth -= 1;
                if depth == 0 {
                    let inner = rewrite_balanced(&s[inner_start..i], groups);
                    level.push(placeholder(groups, format!("({inner})")));
                }
            }
            c if depth == 0 => level.push(c),
            _ => {}
        }
    }

    let level = wrap_function_powers(&level, groups);
    let level = split_arguments(&level)
        .into_iter()
        .map(fold_percent_terms)
        .collect::<Vec<_>>()
        .join(",");
    let level = percents_to_hundredths(&level);
    expand(&level, groups)
}

/// `sin<P>^2` → `<Q>^2`, where `Q` is `(sin<P>)`.
fn wrap_function_powers(level: &str, groups: &mut Vec<String>) -> String {
    let chars: Vec<char> = level.chars().collect();
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    for (i, &c) in chars.iter().enumerate() {
        if is_placeholder(c) && followed_by_power(&chars[i + 1..]) {
            // The identifier is the run of letters, digits and `_` before the
            // group, minus any leading digits (`2log(8)` → `log`).
            let mut start = out.len();
            while start > 0 && (out[start - 1].is_alphanumeric() || out[start - 1] == '_') {
                start -= 1;
            }
            while start < out.len() && out[start].is_ascii_digit() {
                start += 1;
            }
            if start < out.len() && out[start].is_alphabetic() {
                let ident: String = out.drain(start..).collect();
                let text = format!("({ident}{})", expand(&c.to_string(), groups));
                out.push(placeholder(groups, text));
                continue;
            }
        }
        out.push(c);
    }
    out.into_iter().collect()
}

fn followed_by_power(rest: &[char]) -> bool {
    let rest: String = rest.iter().collect();
    let rest = rest.trim_start();
    rest.starts_with('^') || rest.starts_with("**")
}

/// Splits a level at argument commas, keeping thousands separators
/// (`1,000`) inside numbers.
fn split_arguments(level: &str) -> Vec<&str> {
    let bytes = level.as_bytes();
    let mut parts = Vec::new();
    let mut start = 0;
    for (i, &b) in bytes.iter().enumerate() {
        if b == b',' {
            let digit_before = i > 0 && bytes[i - 1].is_ascii_digit();
            let digit_after = bytes.get(i + 1).is_some_and(u8::is_ascii_digit);
            if !(digit_before && digit_after) {
                parts.push(&level[start..i]);
                start = i + 1;
            }
        }
    }
    parts.push(&level[start..]);
    parts
}

/// Operators that bind more loosely than `+` and `-` in fend. If one is
/// present, folding the sum would change the meaning, so we skip it.
const LOOSER_THAN_SUM: &[&str] = &["<<", ">>", "&", "|", "=", ";", ":", "\\"];
const LOOSER_THAN_SUM_WORDS: &[&str] = &["xor", "and", "or", "choose", "permute"];

/// `a + N% - M% ...` → `((a) * (1 + N/100)) * (1 - M/100)`.
fn fold_percent_terms(segment: &str) -> String {
    let lower = segment.to_lowercase();
    if LOOSER_THAN_SUM.iter().any(|op| segment.contains(op))
        || lower
            .split(|c: char| !c.is_alphanumeric())
            .any(|w| LOOSER_THAN_SUM_WORDS.contains(&w))
    {
        return segment.to_owned();
    }

    // Only the part before a conversion takes part in the sum.
    let split_at = [" to ", " as "]
        .iter()
        .filter_map(|kw| lower.find(kw))
        .min();
    let (sum, conversion) = match split_at {
        Some(i) => segment.split_at(i),
        None => (segment, ""),
    };

    let terms = split_sum(sum);
    if !terms
        .iter()
        .skip(1)
        .any(|(_, t)| percent_number(t).is_some())
    {
        return segment.to_owned();
    }

    let mut acc = terms[0].1.trim().to_owned();
    for (op, term) in &terms[1..] {
        acc = match percent_number(term) {
            Some(n) => format!("({acc}) * (1 {op} {n}/100)"),
            None => format!("{acc} {op} {}", term.trim()),
        };
    }

    let lead = &sum[..sum.len() - sum.trim_start().len()];
    let trail = if conversion.is_empty() {
        &sum[sum.trim_end().len()..]
    } else {
        ""
    };
    format!("{lead}{acc}{trail}{conversion}")
}

/// Splits at binary `+` and `-`. The first term has no operator (`' '`).
fn split_sum(s: &str) -> Vec<(char, &str)> {
    let chars: Vec<(usize, char)> = s.char_indices().collect();
    let mut terms = Vec::new();
    let mut op = ' ';
    let mut start = 0;
    for (k, &(i, c)) in chars.iter().enumerate() {
        if c != '+' && c != '-' {
            continue;
        }
        // Binary only if an operand comes before it (`-5` is unary).
        let before = chars[..k]
            .iter()
            .rev()
            .map(|&(_, c)| c)
            .find(|c| !c.is_whitespace());
        let is_binary = before.is_some_and(|b| {
            b.is_alphanumeric() || is_placeholder(b) || matches!(b, '%' | '!' | '.' | '°')
        });
        // Exponent: the `-` in `1e-5`.
        let is_exponent = k >= 2
            && matches!(chars[k - 1].1, 'e' | 'E')
            && chars[k - 2].1.is_ascii_digit()
            && chars.get(k + 1).is_some_and(|&(_, c)| c.is_ascii_digit());
        if is_binary && !is_exponent {
            terms.push((op, &s[start..i]));
            op = c;
            start = i + c.len_utf8();
        }
    }
    terms.push((op, &s[start..]));
    terms
}

/// `"15%"`, `" 2.5 % "` → `Some("15")`, `Some("2.5")`.
fn percent_number(term: &str) -> Option<&str> {
    let number = term.trim().strip_suffix('%')?.trim_end();
    let is_number = number.chars().any(|c| c.is_ascii_digit())
        && number
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '_'));
    is_number.then_some(number)
}

/// `N%` used as a postfix percent → `(N/100)`. Leaves `N% of x` (fend
/// handles it) and the modulo `a % b` alone.
fn percents_to_hundredths(level: &str) -> String {
    let chars: Vec<char> = level.chars().collect();
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    for (i, &c) in chars.iter().enumerate() {
        if c == '%' && is_postfix_percent(&chars[i + 1..]) {
            let mut end = out.len();
            while end > 0 && out[end - 1].is_whitespace() {
                end -= 1;
            }
            let mut start = end;
            while start > 0
                && (out[start - 1].is_ascii_digit() || matches!(out[start - 1], '.' | ',' | '_'))
            {
                start -= 1;
            }
            let number: String = out[start..end].iter().collect();
            let attached_to_word = start > 0 && out[start - 1].is_alphanumeric();
            if number.chars().any(|c| c.is_ascii_digit()) && !attached_to_word {
                out.truncate(start);
                out.extend(format!("({number}/100)").chars());
                continue;
            }
        }
        out.push(c);
    }
    out.into_iter().collect()
}

fn is_postfix_percent(rest: &[char]) -> bool {
    let rest: String = rest.iter().collect();
    let rest = rest.trim_start();
    match rest.chars().next() {
        None => true,
        Some('+' | '-' | '*' | '/' | '^' | ',' | ')') => true,
        Some(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::rewrite;

    #[track_caller]
    fn becomes(input: &str, expected: &str) {
        assert_eq!(rewrite(input), expected, "input {input:?}");
    }

    #[track_caller]
    fn unchanged(input: &str) {
        becomes(input, input);
    }

    #[test]
    fn normalises_unicode_operators() {
        becomes("2 × 3", "2 * 3");
        becomes("6 ÷ 4", "6 / 4");
        becomes("5 − 2", "5 - 2");
    }

    #[test]
    fn trailing_percent_term_applies_to_the_running_total() {
        becomes("120 + 15%", "(120) * (1 + 15/100)");
        becomes("120 - 15%", "(120) * (1 - 15/100)");
        becomes("120+15%", "(120) * (1 + 15/100)");
        becomes("120 + 15 %", "(120) * (1 + 15/100)");
        becomes("100 + 10% + 10%", "((100) * (1 + 10/100)) * (1 + 10/100)");
        becomes("120 + 15% + 3", "(120) * (1 + 15/100) + 3");
        becomes("50 kg + 10%", "(50 kg) * (1 + 10/100)");
        becomes("-100 + 10%", "(-100) * (1 + 10/100)");
        becomes("1,000 + 2.5%", "(1,000) * (1 + 2.5/100)");
    }

    #[test]
    fn percent_inside_parentheses() {
        becomes("(100 + 10%) * 2", "((100) * (1 + 10/100)) * 2");
        becomes("max(100 + 10%, 5)", "max((100) * (1 + 10/100), 5)");
    }

    #[test]
    fn other_percents_become_hundredths() {
        becomes("120 * 15%", "120 * (15/100)");
        becomes("50%", "(50/100)");
        becomes("10% * 5", "(10/100) * 5");
        becomes("15% + 120", "(15/100) + 120");
    }

    #[test]
    fn leaves_modulo_and_of_alone() {
        unchanged("5 % 2");
        unchanged("15% of 120");
        unchanged("120 + 15% of 40");
    }

    #[test]
    fn percent_rewrite_respects_conversions() {
        becomes("100 + 10% to hex", "(100) * (1 + 10/100) to hex");
    }

    #[test]
    fn skips_percent_folding_next_to_lower_precedence_operators() {
        // `+` binds tighter than `<<` in fend, so folding would be wrong.
        becomes("1 << 2 + 10%", "1 << 2 + (10/100)");
    }

    #[test]
    fn function_power_binds_to_the_call() {
        becomes("sin(pi/4)^2", "(sin(pi/4))^2");
        becomes("sin(x) ^ 2", "(sin(x)) ^ 2");
        becomes("sqrt(2)**2", "(sqrt(2))**2");
        becomes("sin(pi/4)^2 + cos(pi/4)^2", "(sin(pi/4))^2 + (cos(pi/4))^2");
        becomes("2 * log(8)^2", "2 * (log(8))^2");
        unchanged("(sin(pi/4))^2");
        unchanged("sin(pi/4)");
        unchanged("(2)^2");
    }

    #[test]
    fn nested_function_power() {
        becomes("sqrt(sin(1)^2)", "sqrt((sin(1))^2)");
    }

    #[test]
    fn unbalanced_parentheses_are_left_alone() {
        unchanged("(1 + 2");
        unchanged("sin(pi");
        unchanged("1 + 2)");
    }

    #[test]
    fn plain_expressions_are_unchanged() {
        unchanged("1 + 2");
        unchanged("5 km to miles");
        unchanged("1e-5 + 1");
        unchanged("0xFF + 0b1010");
    }
}
