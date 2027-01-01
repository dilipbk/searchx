//! Folding names and Queries into the form they are matched in.
//!
//! Folding applies compatibility decomposition, drops Latin-style combining
//! diacritics and lowercases, so case, accents and full-width forms are ignored.

use unicode_normalization::char::is_combining_mark;
use unicode_normalization::UnicodeNormalization;

/// What folding learned about one name, besides its folded text.
pub(crate) struct Folded {
    /// Which characters occur in the folded text; see [`character_bit`].
    pub mask: u64,
    /// The number of characters in the folded text.
    pub chars: u32,
}

/// Appends the folded form of `name` to `text`, and to `word_starts` the byte
/// offsets in it (counted from where this name begins) at which its words start.
///
/// A word starts at the first alphanumeric character of the name or after any
/// other character (a script's own combining marks, such as a virama, stay inside
/// the word), at a lower-to-upper camelCase hump, and where digits follow a letter.
/// Word starts are found on the original name, because folding loses camelCase.
pub(crate) fn fold_into(name: &str, text: &mut String, word_starts: &mut Vec<u32>) -> Folded {
    let begin = text.len();
    let mut mask = 0;
    let mut chars = 0;
    let mut previous: Option<char> = None;
    for c in name.chars() {
        if is_diacritic(c) {
            continue;
        }
        let starts_word = c.is_alphanumeric()
            && match previous {
                None => true,
                Some(p) => {
                    !(p.is_alphanumeric() || is_combining_mark(p))
                        || (p.is_lowercase() && c.is_uppercase())
                        || (p.is_alphabetic() && c.is_numeric())
                }
            };
        if starts_word {
            word_starts.push(offset(text.len() - begin));
        }
        let mut push = |folded: char| {
            text.push(folded);
            mask |= character_bit(folded);
            chars += 1;
        };
        if c.is_ascii() {
            push(c.to_ascii_lowercase());
        } else {
            for decomposed in std::iter::once(c).nfkd() {
                for lower in decomposed.to_lowercase() {
                    if !is_diacritic(lower) {
                        push(lower);
                    }
                }
            }
        }
        previous = Some(c);
    }
    Folded { mask, chars }
}

/// Folds a Query: its folded words, each separated by one space.
pub(crate) fn fold_query(query: &str) -> String {
    let mut text = String::with_capacity(query.len());
    fold_into(query, &mut text, &mut Vec::new());
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether every word of `query` is somewhere in `text`, ignoring case and
/// accents; false for no words.
pub fn has_words(text: &str, query: &str) -> bool {
    let (text, query) = (fold_query(text), fold_query(query));
    !query.is_empty() && query.split(' ').all(|word| text.contains(word))
}

/// A 64-bit "which characters occur" mask: one bit per ASCII letter and digit,
/// and hashed buckets for every other character. Whitespace sets no bit.
pub(crate) fn character_bit(c: char) -> u64 {
    match c {
        'a'..='z' => 1 << (c as u32 - 'a' as u32),
        '0'..='9' => 1 << (26 + c as u32 - '0' as u32),
        c if c.is_whitespace() => 0,
        c => 1 << (36 + ((c as u32).wrapping_mul(0x9E37_79B1) >> 16) % 28),
    }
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

/// A byte offset into the folded text, which the core keeps in 32 bits.
pub(crate) fn offset(bytes: usize) -> u32 {
    u32::try_from(bytes).expect("the folded names of a Core fit in 4 GiB")
}

/// The first eight bytes of a folded name, zero-padded, as one number.
pub(crate) fn prefix_key(folded: &[u8]) -> u64 {
    let mut key = [0; 8];
    let n = folded.len().min(8);
    key[..n].copy_from_slice(&folded[..n]);
    u64::from_le_bytes(key)
}

/// Which bits of a [`prefix_key`] a prefix of `len` bytes decides.
pub(crate) fn prefix_key_mask(len: usize) -> u64 {
    match len {
        0 => 0,
        1..=7 => (1 << (8 * len)) - 1,
        _ => u64::MAX,
    }
}

/// The byte at each of the first four `starts` in `folded`, zero-padded, as one
/// number: for a name, the first byte of each of its first four words.
pub(crate) fn initials_key(folded: &[u8], starts: impl IntoIterator<Item = usize>) -> u32 {
    let mut key = [0; 4];
    for (byte, start) in key.iter_mut().zip(starts) {
        *byte = folded.get(start).copied().unwrap_or(0);
    }
    u32::from_le_bytes(key)
}

/// The bit of a [`near_pairs`] mask that holds `second` coming soon after `first`.
pub(crate) fn near_pair_bit(first: char, second: char) -> u64 {
    let pair = u64::from(first) << 21 | u64::from(second);
    1 << (pair.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 58)
}

/// A 64-bit "which letters come soon after which" mask, hashed into buckets:
/// a bit for each pair of letters or digits of the folded name where the
/// second comes one to `gap + 1` characters after the first. A Loose match
/// needs every such pair of adjacent characters of a Query word to be one,
/// unless the second starts a word of the name.
///
/// So a pair is left out when its second character starts a word, at
/// `word_starts` (byte offsets, in order), since that already lets it through:
/// fewer bits set rule out more names.
pub(crate) fn near_pairs(folded: &str, word_starts: &[u16], gap: usize) -> u64 {
    let mut starts = word_starts
        .iter()
        .map(|&start| usize::from(start))
        .peekable();
    let chars: Vec<(char, bool)> = folded
        .char_indices()
        .map(|(at, c)| (c, starts.next_if_eq(&at).is_some()))
        .collect();
    let mut mask = 0;
    for (at, &(first, _)) in chars.iter().enumerate() {
        if !first.is_alphanumeric() {
            continue;
        }
        for &(second, starts_word) in chars.iter().skip(at + 1).take(gap + 1) {
            if !starts_word && second.is_alphanumeric() {
                mask |= near_pair_bit(first, second);
            }
        }
    }
    mask
}

/// A 64-bit "which pairs of adjacent bytes occur" mask, hashed into buckets.
/// A text that contains another holds all of its pairs.
pub(crate) fn pair_mask(folded: &[u8]) -> u64 {
    folded.windows(2).fold(0, |mask, pair| {
        let pair = u32::from(pair[0]) << 8 | u32::from(pair[1]);
        mask | 1 << (pair.wrapping_mul(0x9E37_79B1) >> 26)
    })
}
