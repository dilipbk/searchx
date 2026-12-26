//! The parts of a text that the Preview draws in the colours of code: its
//! comments, strings, numbers and keywords (ADR 0018).
//!
//! One scanner reads every language, in one pass. It knows how a language
//! writes comments and which words are its own, never its grammar, so it can be
//! wrong; where it is in doubt it leaves the text as it is.

use std::ops::Range;

/// What a part of a text is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeKind {
    Comment,
    String,
    Number,
    Keyword,
}

/// A part of a text, in UTF-16 units, as both interfaces count text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CodePart {
    pub start: u32,
    pub length: u32,
    pub kind: CodeKind,
}

/// How a language is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Language {
    /// `//` and `/* */`, as C, Go, Java, JavaScript, Swift.
    Slashes,
    /// As `Slashes`, where `'` holds one character and names lifetimes.
    Rust,
    /// JSON and style sheets: comments as `Slashes`, no keywords.
    Style,
    /// `#`, as Python, Ruby and shells.
    Hashes,
    /// Settings files: comments as `Hashes`, no keywords.
    Config,
    /// `--`, as Lua and Haskell.
    Dashes,
    Sql,
    Markup,
    /// Copied code that says nothing of its language: only the comments that
    /// are certain.
    Unknown,
}

use Language::*;

/// The language of the file `name`, with or without its folder, by its
/// extension, or by its whole name when it has none, as "Makefile"; `None` if it
/// is not known to be code.
fn language(name: &str) -> Option<Language> {
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let name = name.to_lowercase();
    Some(match name.rsplit('.').next().unwrap_or_default() {
        "c" | "cc" | "cpp" | "cs" | "cts" | "cxx" | "dart" | "go" | "gradle" | "groovy" | "h"
        | "hpp" | "java" | "js" | "jsx" | "kt" | "kts" | "m" | "mjs" | "mm" | "mts" | "php"
        | "proto" | "scala" | "swift" | "ts" | "tsx" | "zig" => Slashes,
        "rs" => Rust,
        "css" | "json" | "json5" | "jsonc" | "less" | "scss" => Style,
        "bash" | "bash_profile" | "bashrc" | "cmake" | "dockerfile" | "ex" | "exs" | "fish"
        | "gemfile" | "jl" | "makefile" | "mk" | "nix" | "pl" | "profile" | "ps1" | "psm1"
        | "py" | "pyi" | "r" | "rakefile" | "rb" | "sh" | "tcl" | "zsh" | "zshenv" | "zshrc" => {
            Hashes
        }
        "cfg" | "conf" | "editorconfig" | "env" | "gitconfig" | "gitignore" | "ini"
        | "properties" | "toml" | "yaml" | "yml" => Config,
        "elm" | "hs" | "lua" => Dashes,
        "sql" => Sql,
        "htm" | "html" | "plist" | "svelte" | "vue" | "xaml" | "xhtml" | "xml" | "xsd" => Markup,
        _ => return None,
    })
}

/// The language of copied code, from what only that language writes.
fn guess(text: &str) -> Language {
    let text = text.trim_start();
    let first = text.split(|c: char| !c.is_ascii_alphabetic()).next();
    let first = first.unwrap_or_default().to_ascii_lowercase();
    if text.strip_prefix('<').is_some_and(opens_tag) {
        Markup
    } else if ["alter", "create", "delete", "drop", "insert", "select"].contains(&first.as_str()) {
        Sql
    } else if text.contains("&'") || text.contains("<'") {
        Rust
    } else {
        Unknown
    }
}

/// Whether what follows a `<` makes it the start of a tag.
fn opens_tag(rest: &str) -> bool {
    rest.starts_with(|c: char| c.is_ascii_alphabetic() || matches!(c, '/' | '!' | '?'))
}

/// Words of most languages. Sorted, as they are looked up by halves.
const KEYWORDS: &[&str] = &[
    "abstract",
    "as",
    "async",
    "await",
    "bool",
    "boolean",
    "break",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "def",
    "default",
    "defer",
    "delete",
    "double",
    "elif",
    "else",
    "enum",
    "except",
    "export",
    "extends",
    "extension",
    "finally",
    "float",
    "fn",
    "for",
    "foreach",
    "from",
    "func",
    "function",
    "guard",
    "if",
    "impl",
    "implements",
    "import",
    "in",
    "instanceof",
    "int",
    "interface",
    "is",
    "lambda",
    "let",
    "long",
    "loop",
    "match",
    "mod",
    "mut",
    "namespace",
    "new",
    "operator",
    "override",
    "package",
    "private",
    "protected",
    "protocol",
    "pub",
    "public",
    "raise",
    "readonly",
    "return",
    "self",
    "short",
    "static",
    "struct",
    "super",
    "switch",
    "this",
    "throw",
    "throws",
    "trait",
    "try",
    "type",
    "typedef",
    "typeof",
    "union",
    "unsafe",
    "use",
    "using",
    "val",
    "var",
    "virtual",
    "void",
    "where",
    "while",
    "with",
    "yield",
];

/// Words of Python, Ruby, Lua and shells that others use as names. Sorted.
const SCRIPT_KEYWORDS: &[&str] = &[
    "and", "begin", "del", "do", "done", "elsif", "end", "esac", "fi", "global", "local", "module",
    "not", "or", "pass", "require", "then", "unless", "until",
];

const SQL_KEYWORDS: &[&str] = &[
    "add",
    "all",
    "alter",
    "and",
    "as",
    "asc",
    "begin",
    "between",
    "by",
    "case",
    "commit",
    "constraint",
    "create",
    "cross",
    "default",
    "delete",
    "desc",
    "distinct",
    "drop",
    "else",
    "end",
    "exists",
    "from",
    "full",
    "group",
    "having",
    "if",
    "in",
    "index",
    "inner",
    "insert",
    "into",
    "is",
    "join",
    "key",
    "left",
    "like",
    "limit",
    "not",
    "null",
    "offset",
    "on",
    "or",
    "order",
    "outer",
    "primary",
    "references",
    "returning",
    "right",
    "rollback",
    "select",
    "set",
    "table",
    "then",
    "truncate",
    "union",
    "unique",
    "update",
    "using",
    "values",
    "view",
    "when",
    "where",
    "with",
];

/// The constants every language but markup has a few of. Sorted.
const CONSTANTS: &[&str] = &[
    "False",
    "None",
    "True",
    "false",
    "nil",
    "null",
    "true",
    "undefined",
];

/// The keywords that a colon can follow; any other before one is a name, as in
/// `{ type: 1 }`.
const BEFORE_A_COLON: &[&str] = &[
    "default",
    "else",
    "except",
    "finally",
    "private",
    "protected",
    "public",
    "try",
];

/// What can stand before the quote of a string with nothing between, as in
/// Python's `f'…'`.
const BEFORE_A_QUOTE: &[&str] = &["b", "br", "e", "f", "fr", "l", "n", "r", "rb", "rf", "u"];

/// The parts of `text` drawn in the colours of code, in order, none over
/// another. `file_name` is the file's it was read from, which has none unless
/// its name says it is code; `None` for code that was copied.
pub fn code_parts(text: &str, file_name: Option<&str>) -> Vec<CodePart> {
    let language = match file_name {
        Some(name) => match language(name) {
            Some(language) => language,
            None => return Vec::new(),
        },
        None => guess(text),
    };
    let mut scanner = Scanner {
        text,
        bytes: text.as_bytes(),
        parts: Vec::new(),
        counted: (0, 0),
    };
    match language {
        Markup => scanner.markup(),
        _ => scanner.code(0..text.len(), language),
    }
    scanner.parts
}

struct Scanner<'a> {
    text: &'a str,
    bytes: &'a [u8],
    parts: Vec<CodePart>,
    /// How many UTF-16 units come before the byte at this place.
    counted: (usize, u32),
}

impl Scanner<'_> {
    /// Adds the part at `range`, and returns where it ends.
    fn add(&mut self, range: Range<usize>, kind: CodeKind) -> usize {
        let start = self.units_before(range.start);
        let length = self.units_before(range.end) - start;
        if length > 0 {
            self.parts.push(CodePart {
                start,
                length,
                kind,
            });
        }
        range.end
    }

    /// How many UTF-16 units come before byte `at`, which only ever grows.
    fn units_before(&mut self, at: usize) -> u32 {
        let (from, units) = self.counted;
        let between = &self.text[from..at];
        let more = if between.is_ascii() {
            between.len()
        } else {
            between.encode_utf16().count()
        };
        self.counted = (at, units + more as u32);
        self.counted.1
    }

    /// Where `what` ends when it is next found from byte `from`, or `end`.
    fn after(&self, what: &str, from: usize, end: usize) -> usize {
        let bytes = self.bytes.get(from..end).unwrap_or_default();
        let found = bytes.windows(what.len()).position(|w| w == what.as_bytes());
        found.map_or(end, |found| from + found + what.len())
    }

    /// Where the line that holds byte `from` ends, at most `end`.
    fn line_end(&self, from: usize, end: usize) -> usize {
        let mut line = self.bytes[from..end].iter();
        line.position(|byte| matches!(byte, b'\n' | b'\r'))
            .map_or(end, |found| from + found)
    }

    /// Where the bytes from `from` that `is` holds for end.
    fn run(&self, from: usize, end: usize, is: impl Fn(u8) -> bool) -> usize {
        let mut run = self.bytes[from..end].iter();
        run.position(|&byte| !is(byte))
            .map_or(end, |found| from + found)
    }

    /// Reads the code at `range`.
    fn code(&mut self, range: Range<usize>, language: Language) {
        let end = range.end;
        let mut at = range.start;
        // Up to where each of `"`, `'` and a backtick is known to have no other
        // to end it, so that no text is read twice.
        let mut unpaired = [0; 3];
        while at < end {
            let byte = self.bytes[at];
            at = match byte {
                _ if self.starts_line_comment(at, end, language) => {
                    self.add(at..self.line_end(at, end), CodeKind::Comment)
                }
                b'/' if self.starts_block_comment(at, end, language) => {
                    self.add(at..self.after("*/", at + 2, end), CodeKind::Comment)
                }
                b'"' | b'\'' | b'`' => match self.string(at, end, language, &mut unpaired) {
                    Some(string) => self.add(string, CodeKind::String),
                    None => at + 1,
                },
                // Whatever it escapes starts nothing.
                b'\\' => at + 2,
                b'0'..=b'9' => self.number(at, end),
                _ if is_word(byte) => self.word(at, end, language),
                _ => at + 1,
            };
        }
    }

    /// The byte before `at`; a line break at the start of the text.
    fn before(&self, at: usize) -> u8 {
        at.checked_sub(1).map_or(b'\n', |before| self.bytes[before])
    }

    fn starts_line_comment(&self, at: usize, end: usize, language: Language) -> bool {
        let rest = &self.bytes[at..end];
        let before = self.before(at);
        match rest[0] {
            b'/' if matches!(language, Slashes | Rust | Style | Unknown) => {
                rest.starts_with(b"//") && is_gap(before)
            }
            b'#' if matches!(language, Hashes | Config) => before.is_ascii_whitespace(),
            b'#' if language == Unknown => {
                before.is_ascii_whitespace() && matches!(rest.get(1), Some(b' ' | b'!'))
            }
            b'-' if matches!(language, Dashes | Sql) => rest.starts_with(b"--") && is_gap(before),
            b'-' if language == Unknown => rest.starts_with(b"-- ") && before == b'\n',
            _ => false,
        }
    }

    fn starts_block_comment(&self, at: usize, end: usize, language: Language) -> bool {
        matches!(language, Slashes | Rust | Style | Sql | Unknown)
            && self.bytes[at..end].starts_with(b"/*")
            && is_gap(self.before(at))
    }

    /// The string that the quote at `at` starts, if it starts one.
    fn string(
        &self,
        at: usize,
        end: usize,
        language: Language,
        unpaired: &mut [usize; 3],
    ) -> Option<Range<usize>> {
        let quote = self.bytes[at];
        for three in ["\"\"\"", "'''"] {
            if language != Sql && self.bytes[at..end].starts_with(three.as_bytes()) {
                return Some(at..self.after(three, at + 3, end));
            }
        }
        if language == Rust && quote == b'\'' && self.bytes.get(at + 1) != Some(&b'\\') {
            // One character, or a lifetime.
            let character = self.text[at + 1..end].chars().next()?;
            let last = at + 1 + character.len_utf8();
            return (self.bytes[..end].get(last) == Some(&b'\'')).then_some(at..last + 1);
        }
        let unpaired = &mut unpaired[match quote {
            b'"' => 0,
            b'\'' => 1,
            _ => 2,
        }];
        if at < *unpaired {
            return None;
        }
        let mut next = at + 1;
        while next < end {
            match self.bytes[next] {
                byte if byte == quote => return Some(at..next + 1),
                b'\\' => next += 2,
                // Only a string in backticks goes on in the next line.
                b'\n' | b'\r' if quote != b'`' => break,
                _ => next += 1,
            }
        }
        *unpaired = next;
        None
    }

    /// Reads the number at `at`, which can be no more than a part of something
    /// else, such as a version or a commit; returns where it ends.
    fn number(&mut self, at: usize, end: usize) -> usize {
        let mut last = self.run(at, end, |byte| byte.is_ascii_alphanumeric() || byte == b'_');
        // A point, and not the two of a range.
        if self.bytes[..end].get(last) == Some(&b'.')
            && self.bytes[..end]
                .get(last + 1)
                .is_some_and(u8::is_ascii_digit)
        {
            last = self.run(last + 1, end, |byte| {
                byte.is_ascii_alphanumeric() || byte == b'_'
            });
        }
        let is_part = match self.before(at) {
            b'.' => at < 2 || self.bytes[at - 2] != b'.',
            b'#' => true,
            _ => false,
        };
        let digits = &self.bytes[at..last];
        let is_based = matches!(digits, [b'0', b'x' | b'X' | b'b' | b'B' | b'o', _, ..]);
        // "10px" and "3usize", but not "3f2a9c1".
        let figures = digits
            .iter()
            .position(|byte| byte.is_ascii_alphabetic())
            .unwrap_or(digits.len());
        let has_unit = digits.len() - figures <= 5;
        if !is_part && (is_based || has_unit) {
            self.add(at..last, CodeKind::Number);
        }
        last
    }

    /// Reads the word at `at`; returns where to go on from.
    fn word(&mut self, at: usize, end: usize, language: Language) -> usize {
        let last = self.run(at, end, is_word);
        let bytes = self.bytes;
        let word = std::str::from_utf8(&bytes[at..last]).unwrap_or_default();
        let next = bytes[..end].get(last).copied().unwrap_or(b' ');
        let is_name = matches!(self.before(at), b'.' | b'-' | b'@' | b'\'' | b'/')
            || matches!(next, b'-' | b'=' | b'/')
            || (next == b'.' && !matches!(word, "self" | "super" | "this" | "import"))
            || (next == b':'
                && bytes[..end].get(last + 1) != Some(&b':')
                && !BEFORE_A_COLON.contains(&word));
        if !is_name && is_keyword(word, language) {
            self.add(at..last, CodeKind::Keyword);
        }
        // An apostrophe, as in "don't".
        let is_apostrophe =
            next == b'\'' && !BEFORE_A_QUOTE.contains(&word.to_ascii_lowercase().as_str());
        last + usize::from(is_apostrophe)
    }

    /// Reads markup: the names of its tags, what they say in quotes, its
    /// comments, and the scripts and styles in it. What is between is prose.
    fn markup(&mut self) {
        let end = self.bytes.len();
        let mut at = 0;
        while at < end {
            if self.bytes[at..].starts_with(b"<!--") {
                at = self.add(at..self.after("-->", at + 4, end), CodeKind::Comment);
                continue;
            }
            if self.bytes[at] != b'<' || !opens_tag(&self.text[at + 1..]) {
                at += 1;
                continue;
            }
            let name = self.run(at + 1, end, |byte| matches!(byte, b'/' | b'!' | b'?'));
            let name_end = self.run(name, end, |byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b':' | b'-' | b'_' | b'.')
            });
            let is_opening = name == at + 1;
            at = self.add(name..name_end, CodeKind::Keyword);
            while at < end && self.bytes[at] != b'>' {
                at = match self.bytes[at] {
                    b'"' => self.add(at..self.after("\"", at + 1, end), CodeKind::String),
                    b'\'' => self.add(at..self.after("'", at + 1, end), CodeKind::String),
                    _ => at + 1,
                };
            }
            let (closing, language) = match &self.bytes[name..name_end] {
                b"script" if is_opening => ("</script", Slashes),
                b"style" if is_opening => ("</style", Style),
                _ => continue,
            };
            let after = self.after(closing, at, end);
            let body_end = if self.bytes[at..after].ends_with(closing.as_bytes()) {
                after - closing.len()
            } else {
                after
            };
            self.code(at..body_end, language);
            at = body_end;
        }
    }
}

/// Whether `byte` is of a word: a letter, a digit, `_`, `$`, or any character
/// that is not ASCII.
fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$') || !byte.is_ascii()
}

/// Whether a comment can start after `byte`. After any other, `//` and `/*` are
/// of an address or a path.
fn is_gap(byte: u8) -> bool {
    byte.is_ascii_whitespace()
        || matches!(
            byte,
            b'(' | b')' | b'{' | b'}' | b'[' | b']' | b',' | b';' | b'>'
        )
}

fn is_keyword(word: &str, language: Language) -> bool {
    let is_in = |words: &[&str]| words.binary_search(&word).is_ok();
    match language {
        Sql => SQL_KEYWORDS
            .binary_search(&word.to_ascii_lowercase().as_str())
            .is_ok(),
        Style | Config | Markup => is_in(CONSTANTS),
        Slashes | Rust => is_in(KEYWORDS) || is_in(CONSTANTS),
        Hashes | Dashes | Unknown => is_in(KEYWORDS) || is_in(SCRIPT_KEYWORDS) || is_in(CONSTANTS),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_sorted() {
        for words in [KEYWORDS, SCRIPT_KEYWORDS, SQL_KEYWORDS, CONSTANTS] {
            assert!(words.is_sorted_by(|a, b| a < b), "{words:?}");
        }
    }
}
