//! A Query folded once, ready to be matched against many folded names.

use memchr::memmem::Finder;

use crate::fold;

pub(crate) struct FoldedQuery {
    /// The folded Query, its words separated by one space.
    pub text: String,
    /// Which characters the Query needs a name to hold.
    pub mask: u64,
    /// The first eight bytes of the Query as a [`fold::prefix_key`], and which of its bits matter.
    pub prefix: u64,
    pub prefix_mask: u64,
    /// Which pairs of adjacent bytes occur within the Query's words; see [`fold::pair_mask`].
    pub pairs: u64,
    /// The first byte of each of the Query's first four characters, as a name's
    /// initials hold them if it starts them, and which of its bits matter; see
    /// [`fold::initials_key`].
    initials: u32,
    initials_mask: u32,
    /// The first character of each Query word, as [`fold::character_bit`]s.
    first_characters: u64,
    /// The first letter of each Query word that must start a word of the name
    /// for a Loose match, as [`fold::character_bit`]s.
    loose_initials: u64,
    /// For each pair of adjacent letters or digits in a Query word, its
    /// [`fold::near_pair_bit`] and the second one's [`fold::character_bit`].
    loose_pairs: Vec<(u64, u64)>,
    words: Vec<String>,
    finders: Vec<Finder<'static>>,
    /// Whether the Query is all ASCII, so it can be matched byte by byte.
    ascii: bool,
    /// Whether the Query starts with a dot, so names that do are found too.
    pub starts_with_dot: bool,
}

impl FoldedQuery {
    /// Folds `query`, or `None` when it has nothing to match.
    pub fn new(query: &str) -> Option<Self> {
        let text = fold::fold_query(query);
        if text.is_empty() {
            return None;
        }
        let words: Vec<String> = text.split(' ').map(str::to_owned).collect();
        let finders = words
            .iter()
            .map(|word| Finder::new(word.as_bytes()).into_owned())
            .collect();
        let mask = text
            .chars()
            .fold(0, |mask, c| mask | fold::character_bit(c));
        let prefix_mask = fold::prefix_key_mask(text.len());
        let first_four = text.char_indices().map(|(at, _)| at).take(4);
        let initials_mask = (1u64 << (8 * first_four.clone().count())) - 1;
        let mut first_characters = 0;
        let mut loose_initials = 0;
        let mut loose_pairs = Vec::new();
        for word in &words {
            let mut chars = word.chars();
            let Some(first) = chars.next() else {
                continue;
            };
            first_characters |= fold::character_bit(first);
            if first.is_alphanumeric() {
                loose_initials |= fold::character_bit(first);
            }
            let mut previous = first;
            for c in chars {
                // Only pairs of letters and digits are kept in a name's mask.
                if previous.is_alphanumeric() && c.is_alphanumeric() {
                    let pair = (fold::near_pair_bit(previous, c), fold::character_bit(c));
                    if !loose_pairs.contains(&pair) {
                        loose_pairs.push(pair);
                    }
                }
                previous = c;
            }
        }
        Some(Self {
            first_characters,
            loose_initials,
            loose_pairs,
            initials: fold::initials_key(text.as_bytes(), first_four),
            initials_mask: initials_mask as u32,
            prefix: fold::prefix_key(text.as_bytes()) & prefix_mask,
            prefix_mask,
            pairs: words
                .iter()
                .fold(0, |pairs, word| pairs | fold::pair_mask(word.as_bytes())),
            ascii: text.is_ascii(),
            starts_with_dot: text.starts_with('.'),
            text,
            mask,
            words,
            finders,
        })
    }

    /// Whether every Query word can start a word of a name whose
    /// [`Names::word_initials`] is `word_initials`: a quick test that rules out
    /// most names, which [`FoldedQuery::starts_words_of`] then confirms.
    ///
    /// [`Names::word_initials`]: crate::names::Names::word_initials
    pub fn may_start_words(&self, word_initials: u64) -> bool {
        word_initials & self.first_characters == self.first_characters
    }

    /// Every Query word starts some word of the name.
    pub fn starts_words_of(&self, name: &str, word_starts: &[u16]) -> bool {
        let name = name.as_bytes();
        self.words.iter().all(|word| {
            let word = word.as_bytes();
            word_starts.iter().any(|&start| {
                let start = start as usize;
                name[start] == word[0] && name[start..].starts_with(word)
            })
        })
    }

    /// Whether a name whose [`fold::initials_key`] is `initials` can start with the
    /// Query's initials: a quick test that rules out most names, which
    /// [`FoldedQuery::starts_initials_of`] then confirms.
    pub fn may_start_initials(&self, initials: u32) -> bool {
        initials & self.initials_mask == self.initials
    }

    /// The Query starts the string made of the first letter of each word of the name.
    pub fn starts_initials_of(&self, name: &str, word_starts: &[u16]) -> bool {
        if self.ascii {
            // An ASCII byte never occurs inside a multi-byte character, so bytes are safe here.
            let query = self.text.as_bytes();
            query.len() <= word_starts.len()
                && query
                    .iter()
                    .zip(word_starts)
                    .all(|(&c, &start)| name.as_bytes()[start as usize] == c)
        } else {
            let mut initials = word_starts
                .iter()
                .map(|&start| name[start as usize..].chars().next());
            self.text
                .chars()
                .all(|c| initials.next().is_some_and(|initial| initial == Some(c)))
        }
    }

    /// Every Query word appears contiguously inside the name.
    pub fn is_inside(&self, name: &str) -> bool {
        self.finders
            .iter()
            .all(|finder| finder.find(name.as_bytes()).is_some())
    }

    /// Whether a name whose [`Names::word_initials`] and [`Names::near_pairs`]
    /// are `word_initials` and `near_pairs` can be a Loose match: a quick test
    /// that rules out most names, which [`FoldedQuery::abbreviates`] then
    /// confirms.
    ///
    /// [`Names::word_initials`]: crate::names::Names::word_initials
    /// [`Names::near_pairs`]: crate::names::Names::near_pairs
    pub fn may_abbreviate(&self, word_initials: u64, near_pairs: u64) -> bool {
        word_initials & self.loose_initials == self.loose_initials
            && self
                .loose_pairs
                .iter()
                .all(|&(pair, second)| near_pairs & pair != 0 || word_initials & second != 0)
    }

    /// Every Query word, in any order, abbreviates part of the name: its first
    /// letter starts a word of the name, and each next letter comes at most
    /// [`LOOSE_GAP`] letters after the one before it or starts a later word.
    ///
    /// A word whose first letter is not a letter or digit, such as ".gtgnr", may
    /// start anywhere, since no word of the name starts with one.
    pub fn abbreviates(&self, name: &str, word_starts: &[u16]) -> bool {
        // Most names a scan tests lack the letters in order, which is quick to see.
        if !self.is_in_order_in(name) {
            return false;
        }
        let (mut reach, mut next) = (Vec::new(), Vec::new());
        if self.ascii {
            // An ASCII byte never occurs inside a multi-byte character, so bytes are safe here.
            self.words.iter().all(|word| {
                let word = word.as_bytes();
                let anywhere = !word[0].is_ascii_alphanumeric();
                let name = name.as_bytes();
                abbreviates_word(word, name, word_starts, anywhere, &mut reach, &mut next)
            })
        } else {
            let mut starts = word_starts.iter().peekable();
            let mut char_starts = Vec::with_capacity(word_starts.len());
            let mut chars = Vec::with_capacity(name.len());
            for (at, (byte, c)) in name.char_indices().enumerate() {
                if starts.next_if(|&&start| start as usize == byte).is_some() {
                    // A character is at least one byte, so its index fits where its offset did.
                    char_starts.push(at as u16);
                }
                chars.push(c);
            }
            self.words.iter().all(|word| {
                let word: Vec<char> = word.chars().collect();
                let anywhere = !word[0].is_alphanumeric();
                abbreviates_word(&word, &chars, &char_starts, anywhere, &mut reach, &mut next)
            })
        }
    }

    /// The characters of every Query word appear in the name in order.
    fn is_in_order_in(&self, name: &str) -> bool {
        self.words.iter().all(|word| {
            if self.ascii {
                // An ASCII byte never occurs inside a multi-byte character, so bytes are safe here.
                let mut rest = name.as_bytes();
                word.bytes().all(|b| match memchr::memchr(b, rest) {
                    Some(at) => {
                        rest = &rest[at + 1..];
                        true
                    }
                    None => false,
                })
            } else {
                let mut rest = name.chars();
                word.chars().all(|c| rest.any(|n| n == c))
            }
        })
    }
}

/// The most letters a Loose match may skip between two letters of a Query word,
/// unless the next letter starts a word of the name.
pub(crate) const LOOSE_GAP: usize = 3;

/// Whether `word` abbreviates part of `name`, as [`FoldedQuery::abbreviates`]
/// describes, where `starts` are the indices in `name` at which its words start.
///
/// Every place each letter of the word can be matched at is followed at once,
/// in order, so no choice made early on is ever undone. `reach` and `next` are
/// scratch space, kept by the caller so they are allocated only once per name.
fn abbreviates_word<T: Copy + PartialEq>(
    word: &[T],
    name: &[T],
    starts: &[u16],
    anywhere: bool,
    reach: &mut Vec<usize>,
    next: &mut Vec<usize>,
) -> bool {
    let first_letter = word[0];
    reach.clear();
    if anywhere {
        reach.extend((0..name.len()).filter(|&at| name[at] == first_letter));
    } else {
        reach.extend(
            starts
                .iter()
                .map(|&start| start as usize)
                .filter(|&at| name[at] == first_letter),
        );
    }
    for &letter in &word[1..] {
        let Some(&first) = reach.first() else {
            return false;
        };
        next.clear();
        // The earliest place reached that the next letter may still be close to.
        let mut near = 0;
        for at in first + 1..name.len() {
            while near < reach.len() && reach[near] + LOOSE_GAP + 1 < at {
                near += 1;
            }
            if near == reach.len() {
                // Too far from every place reached: only the starts of words are left.
                let from = starts.partition_point(|&start| (start as usize) < at);
                next.extend(
                    starts[from..]
                        .iter()
                        .map(|&start| start as usize)
                        .filter(|&start| name[start] == letter),
                );
                break;
            }
            if name[at] == letter
                && (reach[near] < at
                    || u16::try_from(at).is_ok_and(|at| starts.binary_search(&at).is_ok()))
            {
                next.push(at);
            }
        }
        std::mem::swap(reach, next);
    }
    !reach.is_empty()
}

#[cfg(test)]
mod tests {
    use super::FoldedQuery;
    use crate::names::Names;

    /// SplitMix64: a small fixed-seed generator, so every run tests the same names.
    struct Generator(u64);

    impl Generator {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        fn below(&mut self, n: usize) -> usize {
            (self.next() % n as u64) as usize
        }
    }

    /// Characters a name is made of: few letters, so that Query words often
    /// match; separators, camelCase, digits, a dot, accents and Devanagari.
    const PIECES: &[&str] = &[
        "a", "b", "c", "d", "e", "r", "s", "A", "B", "S", "1", "2", " ", "-", "_", ".", "é", "É",
        "न", "म", "स्", "ते", "ß",
    ];

    fn random_name(generator: &mut Generator) -> String {
        let length = 1 + generator.below(24);
        (0..length)
            .map(|_| PIECES[generator.below(PIECES.len())])
            .collect()
    }

    /// One to three words, each either letters picked in order from `name`
    /// (folded), so that many are matches, or random pieces.
    fn random_query(generator: &mut Generator, folded: &str) -> String {
        let chars: Vec<char> = folded.chars().filter(|c| !c.is_whitespace()).collect();
        let words = 1 + generator.below(3);
        let mut query = Vec::new();
        for _ in 0..words {
            let word: String = if generator.below(3) > 0 && !chars.is_empty() {
                let mut at = generator.below(chars.len());
                let mut word = String::new();
                for _ in 0..1 + generator.below(5) {
                    if at >= chars.len() {
                        break;
                    }
                    word.push(chars[at]);
                    at += 1 + generator.below(6);
                }
                word
            } else {
                random_name(generator).replace(' ', "")
            };
            if !word.is_empty() {
                query.push(word);
            }
        }
        query.join(" ")
    }

    #[test]
    fn the_quick_tests_never_rule_out_a_match() {
        let mut generator = Generator(0x1005E);
        let mut names = Names::default();
        let (mut matches, mut ruled_out) = (0, 0);
        let (mut word_matches, mut words_ruled_out) = (0, 0);
        for _ in 0..200_000 {
            let entry = names.push(&random_name(&mut generator), 0, 0) as usize;
            let folded = names.folded(entry).to_owned();
            let Some(query) = FoldedQuery::new(&random_query(&mut generator, &folded)) else {
                continue;
            };
            let abbreviates = query.abbreviates(&folded, names.word_starts(entry));
            let may = query.may_abbreviate(names.word_initials[entry], names.near_pairs[entry]);
            assert!(
                may || !abbreviates,
                "{:?} abbreviates {:?}, but the quick test rules it out",
                query.text,
                names.name(entry)
            );
            matches += usize::from(abbreviates);
            ruled_out += usize::from(!may);
            let starts_words = query.starts_words_of(&folded, names.word_starts(entry));
            let may = query.may_start_words(names.word_initials[entry]);
            assert!(
                may || !starts_words,
                "{:?} starts words of {:?}, but the quick test rules it out",
                query.text,
                names.name(entry)
            );
            word_matches += usize::from(starts_words);
            words_ruled_out += usize::from(!may);
        }
        // The tests are worth something only if they see both kinds of name.
        assert!(matches > 10_000, "{matches} matches");
        assert!(ruled_out > 10_000, "{ruled_out} ruled out");
        assert!(word_matches > 10_000, "{word_matches} word matches");
        assert!(words_ruled_out > 10_000, "{words_ruled_out} ruled out");
    }

    #[test]
    fn a_name_lacking_a_word_that_starts_with_the_first_letter_is_ruled_out() {
        let mut names = Names::default();
        let taxes = names.push("Quarterly Taxes", 0, 0) as usize;
        let gitignore = names.push(".gitignore", 0, 0) as usize;
        let may = |query: &str, entry: usize| {
            FoldedQuery::new(query)
                .unwrap()
                .may_abbreviate(names.word_initials[entry], names.near_pairs[entry])
        };
        assert!(may("qrtrly", taxes));
        assert!(may("txs qrt", taxes));
        // "a" starts no word of the name.
        assert!(!may("artly", taxes));
        // No word starts with "y", and it comes long after the "q".
        assert!(!may("qy", taxes));
        // A word starting with punctuation may start anywhere.
        assert!(may(".gtgnr", gitignore));
    }
}
