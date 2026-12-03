//! Folding text and Queries into the form they are matched in.
//!
//! Folding applies compatibility decomposition, drops Latin-style combining
//! diacritics and lowercases, so case, accents and full-width forms are
//! ignored. It is the rule the core folds names by.

use unicode_normalization::UnicodeNormalization;

/// Appends the folded form of `text` to `folded`.
pub(crate) fn fold_into(text: &str, folded: &mut String) {
    if text.is_ascii() {
        folded.push_str(&text.to_ascii_lowercase());
        return;
    }
    for c in text.chars() {
        if c.is_ascii() {
            folded.push(c.to_ascii_lowercase());
            continue;
        }
        for decomposed in std::iter::once(c).nfkd() {
            for lower in decomposed.to_lowercase() {
                if !is_diacritic(lower) {
                    folded.push(lower);
                }
            }
        }
    }
}

/// The folded words of a Query.
pub(crate) fn query_words(query: &str) -> Vec<String> {
    let mut folded = String::with_capacity(query.len());
    fold_into(query, &mut folded);
    folded.split_whitespace().map(str::to_owned).collect()
}

/// Whether a character is a Latin-style combining diacritic, which folding drops.
///
/// Script-internal marks such as Indic vowel signs are kept: they change the letter.
fn is_diacritic(c: char) -> bool {
    matches!(
        c,
        '\u{0300}'..='\u{036F}'
            | '\u{1AB0}'..='\u{1AFF}'
            | '\u{1DC0}'..='\u{1DFF}'
            | '\u{20D0}'..='\u{20FF}'
            | '\u{FE20}'..='\u{FE2F}'
    )
}
