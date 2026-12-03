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
        let first_characters = text.char_indices().map(|(at, _)| at).take(4);
        let initials_mask = (1u64 << (8 * first_characters.clone().count())) - 1;
        Some(Self {
            initials: fold::initials_key(text.as_bytes(), first_characters),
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

    /// The characters of every Query word appear in the name in order.
    pub fn is_in_order_in(&self, name: &str) -> bool {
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
