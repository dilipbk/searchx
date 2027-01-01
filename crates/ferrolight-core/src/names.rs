//! The names of a set of Items, folded once and kept in columns, ready to be
//! scanned for a Query.
//!
//! Each entry's name and its folded form sit next to each other in one text
//! buffer, beside a mask of the characters it holds, its first bytes, its pairs of
//! adjacent bytes, the first byte of each of its first words, the characters
//! that start its words, which characters come soon after which, and the
//! offsets where its words start. An entry can be renamed
//! or removed in place: its old text is left behind as garbage until the owner
//! compacts the store, so entry numbers stay stable in between.

use crate::files::FILE_KEY;
use crate::fold;
use crate::query::LOOSE_GAP;

/// An entry whose name starts with a dot: found only by a Query that does too.
pub(crate) const HIDDEN: u8 = 1;
/// An entry that was removed; it never matches.
pub(crate) const DEAD: u8 = 1 << 1;
/// A folder (in the file index).
pub(crate) const FOLDER: u8 = 1 << 2;
/// A root of the file index: a place in the file system that holds Items. It is
/// a folder Item itself only with [`FOLDER`] too; without it, it never matches.
pub(crate) const ROOT: u8 = 1 << 3;
/// An entry whose folded name is its name, byte for byte, so it is stored once.
const FOLDED_IS_NAME: u8 = 1 << 4;

/// Whether an entry with `flags` is an Item: not removed, nor only a root.
pub(crate) fn is_item(flags: u8) -> bool {
    flags & DEAD == 0 && flags & (ROOT | FOLDER) != ROOT
}

/// The bits of an entry's flags that hold its class: in the file index, the
/// type of file its name says it is, worked out from the name's extension
/// whenever the name is written; among the apps, whether it is an app, a
/// settings page, a Command, a Snippet or a Quicklink, fixed when it is added.
pub(crate) const CLASS: u8 = 0b111 << 5;
/// A file or folder whose name says nothing of its type.
pub(crate) const OTHER: u8 = 0;
pub(crate) const VIDEO: u8 = 1 << 5;
pub(crate) const IMAGE: u8 = 2 << 5;
pub(crate) const AUDIO: u8 = 3 << 5;
pub(crate) const DOCUMENT: u8 = 4 << 5;
/// A settings page, among the apps.
pub(crate) const SETTINGS_PAGE: u8 = 5 << 5;
/// An app, among the apps.
pub(crate) const APP: u8 = 6 << 5;
/// A Command, among the apps.
pub(crate) const COMMAND: u8 = 7 << 5;
/// A Quicklink, among the apps. All eight classes are taken, so it shares one
/// with the videos, which are only among the files: each store has a [`Filter`]
/// of its own, and nothing compares a class of one with a class of the other.
///
/// [`Filter`]: crate::Filter
pub(crate) const QUICKLINK: u8 = VIDEO;
/// A Snippet, among the apps, which shares a class as [`QUICKLINK`] does.
pub(crate) const SNIPPET: u8 = IMAGE;

/// The extensions, in lower case, that make a file a video, an image, a sound
/// or a document. Ambiguous ones are left out: `.ts` is as often TypeScript as
/// a video stream.
const VIDEO_EXTENSIONS: &[&str] = &[
    "3gp", "avi", "flv", "m2ts", "m4v", "mkv", "mov", "mp4", "mpeg", "mpg", "mts", "ogv", "vob",
    "webm", "wmv",
];
const IMAGE_EXTENSIONS: &[&str] = &[
    "arw", "avif", "bmp", "cr2", "cr3", "dng", "gif", "heic", "heif", "ico", "jpeg", "jpg", "nef",
    "png", "psd", "raw", "svg", "tif", "tiff", "webp",
];
const AUDIO_EXTENSIONS: &[&str] = &[
    "aac", "aif", "aiff", "caf", "flac", "m4a", "mid", "midi", "mp3", "oga", "ogg", "opus", "wav",
    "wma",
];
const DOCUMENT_EXTENSIONS: &[&str] = &[
    "csv", "doc", "docx", "epub", "key", "keynote", "markdown", "md", "numbers", "odp", "ods",
    "odt", "pages", "pdf", "ppt", "pptx", "rtf", "tsv", "txt", "xls", "xlsx",
];

/// The class a folded name's extension gives a file: the part after its last
/// dot, when that dot is not its first character.
pub(crate) fn class_of(folded: &[u8]) -> u8 {
    let Some(dot) = folded.iter().rposition(|&byte| byte == b'.') else {
        return OTHER;
    };
    if dot == 0 {
        return OTHER;
    }
    let Ok(extension) = std::str::from_utf8(&folded[dot + 1..]) else {
        return OTHER;
    };
    for (extensions, class) in [
        (VIDEO_EXTENSIONS, VIDEO),
        (IMAGE_EXTENSIONS, IMAGE),
        (AUDIO_EXTENSIONS, AUDIO),
        (DOCUMENT_EXTENSIONS, DOCUMENT),
    ] {
        if extensions.contains(&extension) {
            return class;
        }
    }
    OTHER
}

#[derive(Debug, Default)]
pub(crate) struct Names {
    /// Every name followed by its folded form, one entry after another.
    text: String,
    /// Entry `i`'s name is `text[at[i]..at[i] + name_len[i]]`; its folded form
    /// follows directly and is `folded_len[i]` bytes long, unless it is the same
    /// text as the name ([`FOLDED_IS_NAME`]).
    at: Vec<u32>,
    name_len: Vec<u32>,
    folded_len: Vec<u32>,
    /// Which characters occur in each folded name; zero for an entry that never matches.
    pub masks: Vec<u64>,
    /// The number of characters in each folded name.
    pub lengths: Vec<u32>,
    /// The first eight bytes of each folded name, zero-padded; see [`fold::prefix_key`].
    pub prefixes: Vec<u64>,
    /// Which pairs of adjacent bytes occur in each folded name; see [`fold::pair_mask`].
    pub pairs: Vec<u64>,
    /// The first byte of each of the first four words of each folded name, so most
    /// names are ruled out of an Initials match without reading their text; see
    /// [`fold::initials_key`].
    pub initials: Vec<u32>,
    /// Which characters start each folded name's words, as [`fold::character_bit`]s.
    pub word_initials: Vec<u64>,
    /// Which characters come soon after which in each folded name; see
    /// [`fold::near_pairs`]. With [`Names::word_initials`], most names are ruled
    /// out of a Loose match without reading their text.
    pub near_pairs: Vec<u64>,
    /// Each entry's place within a Tier before its length is considered: lower first.
    pub keys: Vec<u64>,
    /// [`HIDDEN`], [`DEAD`], [`FOLDER`] and [`ROOT`].
    pub flags: Vec<u8>,
    /// Where each name's words start, in bytes from the start of its folded name.
    /// A word starting beyond the first 64 KiB of a name is not recorded.
    word_starts: Vec<u16>,
    /// Entry `i`'s word starts are `word_starts[word_at[i]..][..word_count[i]]`.
    word_at: Vec<u32>,
    word_count: Vec<u16>,
    /// Word starts as folding finds them, before they are stored.
    scratch: Vec<u32>,
    /// Bytes of `text` and entries of `word_starts` no entry uses any more.
    garbage_text: usize,
    garbage_words: usize,
}

impl Names {
    pub fn len(&self) -> usize {
        self.masks.len()
    }

    /// Adds an entry and returns its number.
    pub fn push(&mut self, name: &str, key: u64, flags: u8) -> u32 {
        let index = fold::offset(self.len());
        push(&mut self.at, 0);
        push(&mut self.name_len, 0);
        push(&mut self.folded_len, 0);
        push(&mut self.masks, 0);
        push(&mut self.lengths, 0);
        push(&mut self.prefixes, 0);
        push(&mut self.pairs, 0);
        push(&mut self.initials, 0);
        push(&mut self.word_initials, 0);
        push(&mut self.near_pairs, 0);
        push(&mut self.keys, key);
        push(&mut self.flags, flags);
        push(&mut self.word_at, 0);
        push(&mut self.word_count, 0);
        self.write(index as usize, name);
        index
    }

    /// Gives entry `index` a new name, leaving its old text behind as garbage.
    pub fn rename(&mut self, index: usize, name: &str) {
        self.garbage_text += self.stored_bytes(index);
        self.garbage_words += self.word_count[index] as usize;
        self.write(index, name);
    }

    /// The bytes of text entry `index` takes.
    fn stored_bytes(&self, index: usize) -> usize {
        if self.flags[index] & FOLDED_IS_NAME != 0 {
            self.name_len[index] as usize
        } else {
            (self.name_len[index] + self.folded_len[index]) as usize
        }
    }

    /// Writes `name` and its folded form at the end of the text, for entry `index`.
    fn write(&mut self, index: usize, name: &str) {
        let at = self.text.len();
        if self.text.capacity() - at < 4 * name.len() {
            // Grow by an eighth at a time: the index is large and grows slowly.
            self.text
                .reserve_exact((self.text.len() / 8).max(4 * name.len()).max(4096));
        }
        self.text.push_str(name);
        self.scratch.clear();
        let folded = fold::fold_into(name, &mut self.text, &mut self.scratch);
        let folded_text = &self.text.as_bytes()[at + name.len()..];
        self.prefixes[index] = fold::prefix_key(folded_text);
        self.pairs[index] = fold::pair_mask(folded_text);
        self.folded_len[index] = fold::offset(folded_text.len());
        // The class of what is among the apps is fixed; a file's follows its name.
        if self.keys[index] & FILE_KEY != 0 {
            self.flags[index] = (self.flags[index] & !CLASS) | class_of(folded_text);
        }
        if folded_text == name.as_bytes() {
            self.text.truncate(at + name.len());
            self.flags[index] |= FOLDED_IS_NAME;
        } else {
            self.flags[index] &= !FOLDED_IS_NAME;
        }
        self.at[index] = fold::offset(at);
        self.name_len[index] = fold::offset(name.len());
        let word_at = self.word_starts.len();
        for &start in &self.scratch {
            if let Ok(start) = u16::try_from(start) {
                push(&mut self.word_starts, start);
            }
        }
        self.masks[index] = if is_item(self.flags[index]) {
            folded.mask
        } else {
            0
        };
        self.lengths[index] = folded.chars;
        self.word_at[index] = fold::offset(word_at);
        // At most one word starts in every two bytes of the first 64 KiB.
        self.word_count[index] = (self.word_starts.len() - word_at) as u16;
        if name.starts_with('.') {
            self.flags[index] |= HIDDEN;
        } else {
            self.flags[index] &= !HIDDEN;
        }
        // From the word starts as stored, which are the ones an Initials match uses.
        let initials = fold::initials_key(
            self.folded(index).as_bytes(),
            self.word_starts(index)
                .iter()
                .map(|&start| usize::from(start)),
        );
        self.initials[index] = initials;
        let folded = self.folded(index);
        let word_initials = self
            .word_starts(index)
            .iter()
            .filter_map(|&start| folded[usize::from(start)..].chars().next())
            .fold(0, |mask, c| mask | fold::character_bit(c));
        let near_pairs = fold::near_pairs(folded, self.word_starts(index), LOOSE_GAP);
        self.word_initials[index] = word_initials;
        self.near_pairs[index] = near_pairs;
    }

    /// Marks entry `index` removed: it never matches again and its text is garbage.
    pub fn kill(&mut self, index: usize) {
        self.garbage_text += self.stored_bytes(index);
        self.garbage_words += self.word_count[index] as usize;
        self.name_len[index] = 0;
        self.folded_len[index] = 0;
        self.word_count[index] = 0;
        self.masks[index] = 0;
        self.flags[index] |= DEAD;
    }

    pub fn is_dead(&self, index: usize) -> bool {
        self.flags[index] & DEAD != 0
    }

    pub fn name(&self, index: usize) -> &str {
        let at = self.at[index] as usize;
        &self.text[at..at + self.name_len[index] as usize]
    }

    pub fn folded(&self, index: usize) -> &str {
        let mut at = self.at[index] as usize;
        if self.flags[index] & FOLDED_IS_NAME == 0 {
            at += self.name_len[index] as usize;
        }
        &self.text[at..at + self.folded_len[index] as usize]
    }

    pub fn word_starts(&self, index: usize) -> &[u16] {
        let at = self.word_at[index] as usize;
        &self.word_starts[at..at + self.word_count[index] as usize]
    }

    /// Whether removed entries' text is worth reclaiming.
    pub fn has_much_garbage(&self) -> bool {
        self.garbage_text > 1 << 20 && self.garbage_text > self.text.len() / 3
    }

    /// A copy holding only the entries `keep` accepts, in the same order and with
    /// no garbage, and for each old entry its new number (`u32::MAX` if dropped).
    pub fn compacted(&self, keep: impl Fn(usize) -> bool) -> (Names, Vec<u32>) {
        let kept = (0..self.len()).filter(|&i| keep(i)).count();
        let mut new = Names {
            text: String::with_capacity(self.text.len() - self.garbage_text),
            at: Vec::with_capacity(kept),
            name_len: Vec::with_capacity(kept),
            folded_len: Vec::with_capacity(kept),
            masks: Vec::with_capacity(kept),
            lengths: Vec::with_capacity(kept),
            prefixes: Vec::with_capacity(kept),
            pairs: Vec::with_capacity(kept),
            initials: Vec::with_capacity(kept),
            word_initials: Vec::with_capacity(kept),
            near_pairs: Vec::with_capacity(kept),
            keys: Vec::with_capacity(kept),
            flags: Vec::with_capacity(kept),
            word_starts: Vec::with_capacity(self.word_starts.len() - self.garbage_words),
            word_at: Vec::with_capacity(kept),
            word_count: Vec::with_capacity(kept),
            scratch: Vec::new(),
            garbage_text: 0,
            garbage_words: 0,
        };
        let mut numbers = vec![u32::MAX; self.len()];
        for (i, number) in numbers.iter_mut().enumerate() {
            if !keep(i) {
                continue;
            }
            *number = fold::offset(new.len());
            let at = self.at[i] as usize;
            let bytes = self.stored_bytes(i);
            new.at.push(fold::offset(new.text.len()));
            new.text.push_str(&self.text[at..at + bytes]);
            new.word_at.push(fold::offset(new.word_starts.len()));
            new.word_starts.extend_from_slice(self.word_starts(i));
            new.name_len.push(self.name_len[i]);
            new.folded_len.push(self.folded_len[i]);
            new.masks.push(self.masks[i]);
            new.lengths.push(self.lengths[i]);
            new.prefixes.push(self.prefixes[i]);
            new.pairs.push(self.pairs[i]);
            new.initials.push(self.initials[i]);
            new.word_initials.push(self.word_initials[i]);
            new.near_pairs.push(self.near_pairs[i]);
            new.keys.push(self.keys[i]);
            new.flags.push(self.flags[i]);
            new.word_count.push(self.word_count[i]);
        }
        (new, numbers)
    }

    /// Gives back memory reserved for growth, as after a bulk load.
    pub fn shrink_to_fit(&mut self) {
        self.text.shrink_to_fit();
        self.at.shrink_to_fit();
        self.name_len.shrink_to_fit();
        self.folded_len.shrink_to_fit();
        self.masks.shrink_to_fit();
        self.lengths.shrink_to_fit();
        self.prefixes.shrink_to_fit();
        self.pairs.shrink_to_fit();
        self.initials.shrink_to_fit();
        self.word_initials.shrink_to_fit();
        self.near_pairs.shrink_to_fit();
        self.keys.shrink_to_fit();
        self.flags.shrink_to_fit();
        self.word_starts.shrink_to_fit();
        self.word_at.shrink_to_fit();
        self.word_count.shrink_to_fit();
    }
}

/// Pushes `value`, growing `column` by an eighth when full rather than doubling
/// it, so a large index keeps little room it does not use.
pub(crate) fn push<T>(column: &mut Vec<T>, value: T) {
    if column.len() == column.capacity() {
        column.reserve_exact((column.len() / 8).max(64));
    }
    column.push(value);
}

#[cfg(test)]
mod tests {
    use super::Names;

    fn initials_of(name: &str) -> [u8; 4] {
        let mut names = Names::default();
        let entry = names.push(name, 0, 0) as usize;
        names.initials[entry].to_le_bytes()
    }

    #[test]
    fn an_entrys_initials_are_the_first_byte_of_each_of_its_first_four_folded_words() {
        assert_eq!(initials_of("Visual Studio Code"), *b"vsc\0");
        assert_eq!(initials_of("Alpha Beta Charlie Delta Echo"), *b"abcd");
        assert_eq!(initials_of("GitHubDesktop2024"), *b"ghd2");
        assert_eq!(initials_of("Écran Partagé"), *b"ep\0\0");
        // न and द both start with the byte 0xE0 in UTF-8.
        assert_eq!(initials_of("नमस्ते दुनिया"), [0xE0, 0xE0, 0, 0]);
        assert_eq!(initials_of("--"), [0; 4]);
    }
}
