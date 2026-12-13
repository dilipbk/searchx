//! Correction: a spelling of the Query searched for in its place when the
//! typed one finds nothing solid (ADR 0009). The spellings come from a short
//! list of words, so each is compared with the typed word in full.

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
pub(crate) fn distance(a: &[char], b: &[char], limit: usize) -> Option<usize> {
    if a.len().abs_diff(b.len()) > limit {
        return None;
    }
    let width = b.len() + 1;
    let mut edits = vec![0; (a.len() + 1) * width];
    for (i, row) in edits.chunks_mut(width).enumerate() {
        row[0] = i;
    }
    for (j, cell) in edits[..width].iter_mut().enumerate() {
        *cell = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let changed = usize::from(a[i - 1] != b[j - 1]);
            let mut best = (edits[(i - 1) * width + j] + 1)
                .min(edits[i * width + j - 1] + 1)
                .min(edits[(i - 1) * width + j - 1] + changed);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                best = best.min(edits[(i - 2) * width + j - 2] + 1);
            }
            edits[i * width + j] = best;
        }
    }
    let total = edits[a.len() * width + b.len()];
    (total <= limit).then_some(total)
}

/// `words`, the folded Query's words, with the one that begins no word of
/// `vocabulary` replaced by the closest word there, joined by spaces; `None`
/// when no word or more than one is unknown, or nothing is close enough. Each
/// word of `vocabulary` comes with the Frecency of the Item it names (0 for
/// none): the fewest edits win, then the highest Frecency, then the first in
/// alphabetical order.
pub(crate) fn correct(words: &[&str], vocabulary: &[(String, f64)]) -> Option<String> {
    let known = |word: &str| vocabulary.iter().any(|(known, _)| known.starts_with(word));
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
    let (_, _, spelling) = vocabulary
        .iter()
        .filter_map(|(spelling, frecency)| {
            let spelling_chars: Vec<char> = spelling.chars().collect();
            let edits = distance(&typed, &spelling_chars, limit)?;
            Some((edits, *frecency, spelling.as_str()))
        })
        .min_by(|a, b| {
            a.0.cmp(&b.0)
                .then(b.1.total_cmp(&a.1))
                .then_with(|| a.2.cmp(b.2))
        })?;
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
    use super::{correct, distance};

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
        let vocabulary = [("visual".to_string(), 0.0), ("studio".to_string(), 0.0)];
        assert_eq!(
            correct(&["visul", "studio"], &vocabulary).as_deref(),
            Some("visual studio")
        );
        assert_eq!(correct(&["visul", "stdio"], &vocabulary), None);
        assert_eq!(correct(&["visual", "stud"], &vocabulary), None);
    }
}
