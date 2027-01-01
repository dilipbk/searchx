//! A list of entries in the settings file, each under its own `[[...]]` line or
//! all in one: reading its entries, and changing one while every other line and
//! comment stays as it is. Quicklinks, the Items with a Keyword or a hotkey and
//! Snippets are kept so.

use toml_edit::visit_mut::{visit_table_mut, VisitMut};
use toml_edit::{
    Array, ArrayOfTables, Decor, DocumentMut, InlineTable, Item, RawString, Table, TableLike,
};

use crate::keys::{line_in, put};
use crate::line_of;

/// What cannot be used: its line and why.
pub(crate) type Wrong = (Option<usize>, String);

/// An entry as it is written: each part's name and its text, `None` for a part
/// it does not have.
pub(crate) type Parts<'a> = Vec<(&'static str, Option<&'a str>)>;

/// The comments above an entry taken out of the file, and where it was.
pub(crate) type Gone = Option<(Option<isize>, String)>;

/// Every entry listed in `item`, from a file holding `text`, with its line;
/// `None` for one that is not a table, and for the whole if it is not a list.
#[allow(clippy::type_complexity)]
pub(crate) fn each<'a>(
    text: &str,
    item: &'a Item,
) -> Option<Vec<(Option<usize>, Option<&'a dyn TableLike>)>> {
    // Counted on from the entry before, as a list can be long.
    let (mut from, mut passed) = (0, 0);
    let mut line = |span: Option<std::ops::Range<usize>>| {
        let start = span?.start.min(text.len());
        if start < from {
            (from, passed) = (0, 0);
        }
        passed += line_of(&text[from..], start - from) - 1;
        from = start;
        Some(passed + 1)
    };
    Some(match item {
        Item::ArrayOfTables(tables) => tables
            .iter()
            .map(|table| (line(table.span()), Some(table as &dyn TableLike)))
            .collect(),
        Item::Value(toml_edit::Value::Array(array)) => array
            .iter()
            .map(|value| {
                let table = value.as_inline_table();
                (
                    line(value.span()),
                    table.map(|table| table as &dyn TableLike),
                )
            })
            .collect(),
        _ => return None,
    })
}

/// Adds to `wrong` each name in `table` that is not one of the parts it
/// `takes`, which `says` in words.
pub(crate) fn report_unknown(
    text: &str,
    table: &dyn TableLike,
    takes: &[&str],
    says: &str,
    wrong: &mut Vec<Wrong>,
) {
    for (name, _) in table.iter().filter(|(name, _)| !takes.contains(name)) {
        let message = format!("does not take {name}; it is kept but does nothing ({says})");
        wrong.push((line_in(text, table, name), message));
    }
}

/// The part `name` of the entry in `table`, if it has one, which must be text.
pub(crate) fn part(table: &dyn TableLike, name: &str) -> Result<Option<String>, String> {
    match table.get(name).map(Item::as_str) {
        Some(Some(part)) => Ok(Some(part.to_string())),
        Some(None) => Err(format!("its {name} must be text in quotes")),
        None => Ok(None),
    }
}

/// `name` without the space around it, if it can name an entry.
pub(crate) fn name(name: &str) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("a name is needed".to_string());
    }
    if name.contains(char::is_control) {
        return Err("the name must be on one line".to_string());
    }
    Ok(name.to_string())
}

/// What is said of the entry in `table` that cannot be used for `reason`, `one`
/// being what to call it without a name.
pub(crate) fn left_out(table: &dyn TableLike, one: &str, reason: &str) -> String {
    match table.get("name").and_then(Item::as_str).map(str::trim) {
        Some(name) if !name.is_empty() => format!("\"{name}\" is left out: {reason}"),
        _ => format!("{one} is left out: {reason}"),
    }
}

/// Changes the list in `item`: the entry at `place` becomes `parts`, or goes
/// away if that is `None`, and with no `place`, `parts` are added at the end.
/// Returns what stood above one that went, for [`keep_comments`].
pub(crate) fn change(item: &mut Item, place: Option<usize>, parts: Option<Parts<'_>>) -> Gone {
    match (place, parts) {
        (Some(place), Some(parts)) => {
            let table: Option<&mut dyn TableLike> = match item {
                Item::ArrayOfTables(tables) => tables.get_mut(place).map(|table| table as _),
                item => item
                    .as_array_mut()
                    .and_then(|array| array.get_mut(place)?.as_inline_table_mut())
                    .map(|table| table as _),
            };
            if let Some(table) = table {
                fill(table, &parts);
            }
        }
        (Some(place), None) => {
            if let Some(array) = item.as_array_mut() {
                let gone = array.remove(place);
                let comments = around(gone.decor());
                match array.get_mut(place) {
                    _ if !comments.contains('#') => {}
                    Some(next) => put_above(next.decor_mut(), &comments),
                    None => array.set_trailing(comments + text_of(Some(array.trailing()))),
                }
            } else if let Some(tables) = item.as_array_of_tables_mut() {
                let above = tables.get(place).map(|table| {
                    let comments = text_of(table.decor().prefix()).to_string();
                    (table.position(), comments)
                });
                tables.remove(place);
                return above;
            }
        }
        (None, Some(parts)) => {
            if let Some(tables) = item.as_array_of_tables_mut() {
                let mut table = Table::new();
                fill(&mut table, &parts);
                tables.push(table);
            } else if let Some(array) = item.as_array_mut() {
                let mut table = InlineTable::new();
                fill(&mut table, &parts);
                array.push(table);
            }
        }
        (None, None) => {}
    }
    None
}

/// Puts the comments above an entry that went above what followed it.
pub(crate) fn keep_comments(document: &mut DocumentMut, gone: Gone) {
    if let Some((at, comments)) = gone.filter(|(_, comments)| comments.contains('#')) {
        put_above_next(document, at, &comments);
    }
}

/// What is written as `raw`, empty if there is nothing.
fn text_of(raw: Option<&RawString>) -> &str {
    raw.and_then(RawString::as_str).unwrap_or_default()
}

/// The space and comments around a value.
fn around(decor: &Decor) -> String {
    [text_of(decor.prefix()), text_of(decor.suffix())].concat()
}

/// Puts `comments` before what stands above what `decor` is of.
fn put_above(decor: &mut Decor, comments: &str) {
    let above = [comments, text_of(decor.prefix())].concat();
    decor.set_prefix(above);
}

/// Puts `comments` above the first table after the place `at` in `document`,
/// or at its end if there is none.
fn put_above_next(document: &mut DocumentMut, at: Option<isize>, comments: &str) {
    let mut next = None;
    EachTable(|table: &mut Table| {
        let later = table.position().filter(|_| table.position() > at);
        next = next.into_iter().chain(later).min();
    })
    .visit_document_mut(document);
    if next.is_none() {
        let end = [comments, text_of(Some(document.trailing()))].concat();
        document.set_trailing(end);
        return;
    }
    EachTable(|table: &mut Table| {
        if table.position() == next {
            put_above(table.decor_mut(), comments);
        }
    })
    .visit_document_mut(document);
}

/// Calls what it holds with every table that has a line of its own.
struct EachTable<F>(F);

impl<F: FnMut(&mut Table)> VisitMut for EachTable<F> {
    fn visit_table_mut(&mut self, table: &mut Table) {
        if !table.is_implicit() && !table.is_dotted() {
            (self.0)(table);
        }
        visit_table_mut(self, table);
    }
}

/// `entries` as a list: each under its own `[[...]]` line if `in_tables`, or
/// else in one line. None is always `[]`.
pub(crate) fn list(entries: &[Parts<'_>], in_tables: bool) -> Item {
    if in_tables && !entries.is_empty() {
        let mut tables = ArrayOfTables::new();
        for parts in entries {
            let mut table = Table::new();
            fill(&mut table, parts);
            tables.push(table);
        }
        return Item::ArrayOfTables(tables);
    }
    let mut array = Array::new();
    for parts in entries {
        let mut table = InlineTable::new();
        fill(&mut table, parts);
        array.push(table);
    }
    Item::Value(array.into())
}

/// Writes `parts` in `table`, leaving one that is the same as it is written.
fn fill(table: &mut dyn TableLike, parts: &Parts<'_>) {
    for &(name, part) in parts {
        let Some(part) = part else {
            table.remove(name);
            continue;
        };
        let written = table.get(name).and_then(Item::as_str);
        // A Snippet's text is the one part whose spaces count.
        let same = |written: &str| written == part || (name != "text" && written.trim() == part);
        if !written.is_some_and(same) {
            put(table, name, part.into());
        }
    }
}
