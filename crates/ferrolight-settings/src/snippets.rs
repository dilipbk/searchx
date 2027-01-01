//! Snippets: what one may be, filling in its placeholders, and reading and
//! writing them in the settings file (ADR 0021).

use ferrolight_core::same_keyword;
use toml_edit::{ArrayOfTables, DocumentMut, Item, TableLike};

use crate::entries::{self, Parts, Wrong};
use crate::taken::Taken;
use crate::SetError;

/// The list's name in the settings file.
pub(crate) const SNIPPETS: &str = "snippets";

/// The most characters a text can have.
const MOST_CHARACTERS: usize = 10_000;

const DATE: &str = "{date}";
const TIME: &str = "{time}";
const ISO_DATE: &str = "{isodate}";
const CLIPBOARD: &str = "{clipboard}";

/// A text a person saved, to paste by its name, its Keyword or its hotkey.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snippet {
    /// The name shown and searched for, which no other Snippet has: what is
    /// learned about a Snippet is kept by it.
    pub name: String,
    /// What is pasted, with its placeholders as written and `\n` line ends.
    pub text: String,
    /// The one word that finds it at once.
    pub keyword: Option<String>,
    /// The keys that paste it into any app, written as `general.hotkey` is.
    pub hotkey: Option<String>,
}

/// What takes the place of a Snippet's placeholders.
#[derive(Debug, Clone, Copy)]
pub struct Filling<'a> {
    /// Today, as this computer writes a date.
    pub date: &'a str,
    /// Now, as this computer writes a time.
    pub time: &'a str,
    /// Today as `2027-01-01`.
    pub iso_date: &'a str,
    /// The text on the clipboard; `None` leaves `{clipboard}` as written.
    pub clipboard: Option<&'a str>,
}

impl Snippet {
    /// Its text with each placeholder filled in with what `filling` has for it.
    /// What is filled in is not looked at again, a placeholder after a `\`
    /// loses only that, one after `\\` is filled in after a single `\`, as in a
    /// path, and every other brace stays as written.
    pub fn filled(&self, filling: &Filling<'_>) -> String {
        let mut filled = String::with_capacity(self.text.len());
        for piece in pieces(&self.text) {
            filled.push_str(match piece {
                Piece::Text(text) => text,
                Piece::Placeholder(DATE) => filling.date,
                Piece::Placeholder(TIME) => filling.time,
                Piece::Placeholder(ISO_DATE) => filling.iso_date,
                Piece::Placeholder(clipboard) => filling.clipboard.unwrap_or(clipboard),
            });
        }
        filled
    }

    /// Whether `{clipboard}` is in its text, to be filled in.
    pub fn asks_for_clipboard(&self) -> bool {
        pieces(&self.text)
            .iter()
            .any(|piece| matches!(piece, Piece::Placeholder(CLIPBOARD)))
    }
}

/// A part of a text.
enum Piece<'a> {
    Text(&'a str),
    /// One of the four placeholders, as written.
    Placeholder(&'static str),
}

/// `text` in parts: its placeholders and what is between them. Of the `\`s right
/// before one, every two are one, and one left over keeps it from being filled in.
fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    // Where the text not yet given starts, and where a brace is looked for.
    let (mut from, mut at) = (0, 0);
    while let Some(brace) = text[at..].find('{').map(|found| at + found) {
        at = brace + 1;
        let here = |placeholder: &&str| text[brace..].starts_with(*placeholder);
        let Some(placeholder) = [DATE, TIME, ISO_DATE, CLIPBOARD].into_iter().find(here) else {
            continue;
        };
        let end = brace + placeholder.len();
        let before = &text[from..brace];
        let slashes = before.len() - before.trim_end_matches('\\').len();
        pieces.push(Piece::Text(&before[..before.len() - slashes.div_ceil(2)]));
        pieces.push(if slashes.is_multiple_of(2) {
            Piece::Placeholder(placeholder)
        } else {
            Piece::Text(&text[brace..end])
        });
        (from, at) = (end, end);
    }
    pieces.push(Piece::Text(&text[from..]));
    pieces
}

/// `snippet` with its parts written one way, if it can be used beside the
/// `others`, with nothing that is `taken`; or else why not.
fn check<'a>(
    snippet: Snippet,
    mut others: impl Iterator<Item = &'a Snippet>,
    taken: &Taken,
) -> Result<Snippet, String> {
    let name = entries::name(&snippet.name)?;
    if let Some(other) = others.find(|other| same_keyword(&other.name, &name)) {
        return Err(format!("another Snippet is called {}", other.name));
    }
    let text = snippet.text.replace("\r\n", "\n").replace('\r', "\n");
    if text.trim().is_empty() {
        return Err("its text is needed".to_string());
    }
    let characters = text.chars().count();
    if characters > MOST_CHARACTERS {
        return Err(format!(
            "the text can have at most {} characters, and this has {}",
            in_thousands(MOST_CHARACTERS),
            in_thousands(characters)
        ));
    }
    Ok(Snippet {
        name,
        text,
        keyword: taken.free_keyword(snippet.keyword)?,
        hotkey: taken.free_hotkey(snippet.hotkey)?,
    })
}

/// `number` with a comma before every three digits: 10,000.
fn in_thousands(number: usize) -> String {
    let digits = number.to_string();
    let mut written = String::new();
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            written.push(',');
        }
        written.push(digit);
    }
    written
}

/// The names of a Snippet's parts in the settings file.
const PARTS: &[&str] = &["name", "text", "keyword", "hotkey"];

/// The Snippets a settings file lists.
#[derive(Default)]
pub(crate) struct Listed {
    /// Each one that can be used, with its place among all those listed.
    pub usable: Vec<(usize, Snippet)>,
    /// What cannot be used.
    pub wrong: Vec<Wrong>,
}

/// The Snippets listed in `item`, from a file holding `text`, with nothing that
/// is `taken`, which what they have is added to; `None` if it is not a list.
pub(crate) fn read(text: &str, item: &Item, taken: &mut Taken) -> Option<Listed> {
    let mut listed = Listed::default();
    for (at, (line, table)) in entries::each(text, item)?.into_iter().enumerate() {
        let Some(table) = table else {
            listed.wrong.push((line, must_be()));
            continue;
        };
        let takes = "a Snippet has a name, a text, a keyword and a hotkey";
        entries::report_unknown(text, table, PARTS, takes, &mut listed.wrong);
        match read_one(table, &listed, taken) {
            Ok(snippet) => {
                taken.add(
                    &snippet.name,
                    snippet.keyword.as_deref(),
                    snippet.hotkey.as_deref(),
                );
                listed.usable.push((at, snippet));
            }
            Err(reason) => {
                let message = entries::left_out(table, "one Snippet", &reason);
                listed.wrong.push((line, message));
            }
        }
    }
    Some(listed)
}

/// The Snippet in `table`, if it can be used after the ones `listed`.
fn read_one(table: &dyn TableLike, listed: &Listed, taken: &Taken) -> Result<Snippet, String> {
    let part = |name| entries::part(table, name);
    let snippet = Snippet {
        name: part("name")?.unwrap_or_default(),
        text: part("text")?.unwrap_or_default(),
        keyword: part("keyword")?,
        hotkey: part("hotkey")?,
    };
    let others = listed.usable.iter().map(|(_, other)| other);
    check(snippet, others, taken)
}

/// What `snippets` takes, for when it was given something else.
pub(crate) fn must_be() -> String {
    "must be Snippets, each under a line [[snippets]] with a name and a text".to_string()
}

/// `snippet` as it is written in the file.
fn parts(snippet: &Snippet) -> Parts<'_> {
    vec![
        ("name", Some(&snippet.name)),
        ("text", Some(&snippet.text)),
        ("keyword", snippet.keyword.as_deref()),
        ("hotkey", snippet.hotkey.as_deref()),
    ]
}

/// Changes the Snippets in `document`, which has the `current` ones: the one at
/// `at` in `current` becomes `snippet`, or goes away if that is `None`, and with
/// no `at`, `snippet` is added at the end. Only that one's lines change.
/// `before` is what everything read before the Snippets has taken, and `taken`
/// what everything but the one changed has.
pub(crate) fn write(
    document: &mut DocumentMut,
    current: &[Snippet],
    at: Option<usize>,
    snippet: Option<Snippet>,
    mut before: Taken,
    taken: &Taken,
) -> Result<(), SetError> {
    let others = current.iter().enumerate();
    let others = others
        .filter(|(other, _)| Some(*other) != at)
        .map(|(_, other)| other);
    let snippet = snippet
        .map(|snippet| check(snippet, others, taken))
        .transpose()
        .map_err(SetError::Invalid)?;

    let root = document.as_table_mut();
    let listed = root
        .get(SNIPPETS)
        .and_then(|item| read("", item, &mut before));
    if listed.is_none() {
        // What someone wrote there by hand is not written over.
        if root.contains_key(SNIPPETS) {
            let reason = format!("what the file has at {SNIPPETS} {}", must_be());
            return Err(SetError::Invalid(reason));
        }
        root.insert(SNIPPETS, Item::ArrayOfTables(ArrayOfTables::new()));
    }
    let places = listed.map_or_else(Vec::new, |listed| listed.usable);
    let place = at.and_then(|at| places.get(at)).map(|(place, _)| *place);
    let Some(list) = root.get_mut(SNIPPETS) else {
        return Ok(());
    };
    let gone = entries::change(list, place, snippet.as_ref().map(parts));
    entries::keep_comments(document, gone);
    Ok(())
}
