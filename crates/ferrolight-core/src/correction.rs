//! Correction: a spelling of the Query searched for in its place when the
//! typed one finds nothing solid (ADR 0009). The spellings come from a short
//! list of words, so each is compared with the typed word in full.

use std::collections::HashMap;

/// The edits a typed word of `length` characters may be from a spelling: none
/// for 1 to 3 characters, which have too many neighbours; one for 4 to 7; two
/// for 8 or more.
fn edits_allowed(length: usize) -> usize {
    match length {
        0..=3 => 0,
        4..=7 => 1,
        _ => 2,
    }
}

/// The edits that turn `a` into `b`, each a letter added, removed, changed, or
/// swapped with the one beside it (optimal string alignment); `None` when more
/// than `limit`.
#[cfg(test)]
pub(crate) fn distance(a: &[char], b: &[char], limit: usize) -> Option<usize> {
    distance_in(a, b, limit, &mut Vec::new())
}

/// [`distance`], with `edits` as scratch space, kept by the caller so it is
/// allocated only once for many words.
fn distance_in(a: &[char], b: &[char], limit: usize, edits: &mut Vec<usize>) -> Option<usize> {
    if a.len().abs_diff(b.len()) > limit {
        return None;
    }
    let width = b.len() + 1;
    edits.clear();
    edits.resize((a.len() + 1) * width, 0);
    for (i, row) in edits.chunks_mut(width).enumerate() {
        row[0] = i;
    }
    for (j, cell) in edits[..width].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        let mut row_best = usize::MAX;
        for j in 1..=b.len() {
            let changed = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (edits[(i - 1) * width + j] + 1)
                .min(edits[i * width + j - 1] + 1)
                .min(edits[(i - 1) * width + j - 1] + changed);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(edits[(i - 2) * width + j - 2] + 1);
            }
            edits[i * width + j] = best;
            row_best = row_best.min(best);
        }
        // Every way through the table crosses each row, and a swap reaches
        // back at most one row: once two rows in a row are over the limit,
        // so is the end.
        if i > 1 && row_best.min(row_minimum(edits, i - 1, width)) > limit {
            return None;
        }
    }
    let total = edits[a.len() * width + b.len()];
    (total <= limit).then_some(total)
}

/// The fewest edits in row `i` of the table [`distance_in`] fills.
fn row_minimum(edits: &[usize], i: usize, width: usize) -> usize {
    edits[i * width..(i + 1) * width]
        .iter()
        .copied()
        .min()
        .unwrap_or(usize::MAX)
}

/// The words Correction may choose from, each once, with the highest
/// Frecency of the Items whose names hold it (0 for none).
#[derive(Default)]
pub(crate) struct Vocabulary {
    words: HashMap<Box<str>, f64>,
}

impl Vocabulary {
    /// Adds the [`words`] of a folded name, or of a past Query, whose Item has
    /// `frecency`.
    pub fn add(&mut self, folded: &str, frecency: f64) {
        for word in words(folded) {
            match self.words.get_mut(word) {
                Some(highest) => *highest = highest.max(frecency),
                None => {
                    self.words.insert(word.into(), frecency);
                }
            }
        }
    }
}

/// `words`, the folded Query's words, with the one that begins no word of
/// `vocabulary` replaced by the closest word there, joined by spaces; `None`
/// when no word or more than one is unknown, or nothing is close enough. The
/// fewest edits win, then the highest Frecency, then the first in
/// alphabetical order.
pub(crate) fn correct(words: &[&str], vocabulary: &Vocabulary) -> Option<String> {
    let known = |word: &str| vocabulary.words.keys().any(|known| known.starts_with(word));
    let mut unknown = words.iter().enumerate().filter(|(_, word)| !known(word));
    let (at, word) = unknown.next()?;
    if unknown.next().is_some() {
        return None;
    }
    let typed: Vec<char> = word.chars().collect();
    let limit = edits_allowed(typed.len());
    if limit == 0 {
        return None;
    }
    let (mut spelling_chars, mut edits) = (Vec::new(), Vec::new());
    let mut best: Option<(usize, f64, &str)> = None;
    for (spelling, &frecency) in &vocabulary.words {
        // A character is one to four bytes, so a spelling with too few or too
        // many bytes has too few or too many characters, without counting them.
        if spelling.len() + limit < typed.len() || spelling.len() > 4 * (typed.len() + limit) {
            continue;
        }
        spelling_chars.clear();
        spelling_chars.extend(spelling.chars());
        let Some(found) = distance_in(&typed, &spelling_chars, limit, &mut edits) else {
            continue;
        };
        let better = best.is_none_or(|(edits, highest, first)| {
            found
                .cmp(&edits)
                .then(highest.total_cmp(&frecency))
                .then_with(|| (**spelling).cmp(first))
                .is_lt()
        });
        if better {
            best = Some((found, frecency, spelling));
        }
    }
    let (_, _, spelling) = best?;
    let mut corrected = words.to_vec();
    corrected[at] = spelling;
    Some(corrected.join(" "))
}

/// The words of a folded name, as Correction compares them: split at spaces
/// and ASCII punctuation, so marks within a word of any script stay in it.
pub(crate) fn words(folded: &str) -> impl Iterator<Item = &str> {
    folded
        .split(|c: char| c.is_whitespace() || c.is_ascii_punctuation())
        .filter(|word| !word.is_empty())
}

#[cfg(test)]
mod tests {
    use super::{correct, distance, Vocabulary};

    fn vocabulary(words: &[(&str, f64)]) -> Vocabulary {
        let mut vocabulary = Vocabulary::default();
        for &(word, frecency) in words {
            vocabulary.add(word, frecency);
        }
        vocabulary
    }

    fn edits(a: &str, b: &str) -> Option<usize> {
        let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
        distance(&a, &b, 2)
    }

    #[test]
    fn counts_added_removed_changed_and_swapped_letters() {
        assert_eq!(edits("chrome", "chrome"), Some(0));
        assert_eq!(edits("chrme", "chrome"), Some(1));
        assert_eq!(edits("chrome", "chrme"), Some(1));
        assert_eq!(edits("chime", "chrme"), Some(1));
        assert_eq!(edits("calcualtor", "calculator"), Some(1));
        assert_eq!(edits("calcualtr", "calculator"), Some(2));
        assert_eq!(edits("safari", "notes"), None);
        assert_eq!(edits("कैलकुलेटर", "कैलकुलटर"), Some(1));
    }

    #[test]
    fn corrects_only_the_one_unknown_word() {
        let vocabulary = vocabulary(&[("visual", 0.0), ("studio", 0.0)]);
        assert_eq!(
            correct(&["visul", "studio"], &vocabulary).as_deref(),
            Some("visual studio")
        );
        assert_eq!(correct(&["visul", "stdio"], &vocabulary), None);
        assert_eq!(correct(&["visual", "stud"], &vocabulary), None);
    }

    #[test]
    fn a_word_listed_more_than_once_counts_with_its_highest_frecency() {
        let vocabulary = vocabulary(&[
            ("chrome", 1.0),
            ("chrume", 2.0),
            ("chrome", 3.0),
            ("chrome", 0.0),
        ]);
        assert_eq!(correct(&["chrxme"], &vocabulary).as_deref(), Some("chrome"));
    }

    #[test]
    fn the_fewest_edits_win_then_the_highest_frecency_then_alphabetical_order() {
        let vocabulary = vocabulary(&[
            ("notes", 5.0),
            ("nodes", 0.0),
            ("mates", 0.0),
            ("motes", 0.0),
        ]);
        // Fewer edits beat Frecency: "nodes" is one edit from "nodex", "notes" two.
        assert_eq!(correct(&["nodex"], &vocabulary).as_deref(), Some("nodes"));
        // Then Frecency: "notes" and "motes" are both one edit from "xotes".
        assert_eq!(correct(&["xotes"], &vocabulary).as_deref(), Some("notes"));
        // Then alphabetical order: "mates" and "motes" are both one edit from
        // "mtes", and neither has Frecency.
        assert_eq!(correct(&["mtes"], &vocabulary).as_deref(), Some("mates"));
    }
}
