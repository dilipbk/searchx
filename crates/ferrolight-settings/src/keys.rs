//! Each setting's key, the kind of value it takes, and reading and writing it
//! in the parsed file.

use toml_edit::{Array, Document, DocumentMut, Item, Table, TableLike};

use crate::items::{self, ITEMS};
use crate::snippets::{self, SNIPPETS};
use crate::taken::Taken;
use crate::{hotkey, line_of, quicklinks, Problem, SetError, Settings, Value};

/// The hotkey that shows and hides Ferrolight.
const HOTKEY: &str = "general.hotkey";
/// The hotkey that shows the clipboard history.
const CLIPBOARD_HOTKEY: &str = "clipboard.hotkey";
/// The hotkey that shows the open windows.
const WINDOWS_HOTKEY: &str = "windows.hotkey";
/// The Quicklinks, which [`quicklinks`] reads and writes: no [`Value`] holds one.
const QUICKLINKS: &str = "web.quicklinks";

/// The dotted key of every setting, in the order the settings file lists them.
pub const KEYS: &[&str] = &[
    HOTKEY,
    "general.theme",
    "general.start_at_login",
    "general.show_preview",
    "files.indexed_folders",
    "files.built_in_drives",
    "files.excluded_folders",
    "clipboard.keep_history",
    "clipboard.keep_days",
    CLIPBOARD_HOTKEY,
    "windows.show_in_search",
    WINDOWS_HOTKEY,
    "web.search_engine",
    "privacy.download_exchange_rates",
];

/// The fewest and most days a clipboard entry can be kept.
const KEEP_DAYS: std::ops::RangeInclusive<u32> = 1..=365;

/// The kind of value a setting takes.
#[derive(Clone, Copy)]
enum Shape {
    /// `true` or `false`.
    Bool,
    /// A number of days in [`KEEP_DAYS`].
    Days,
    /// One of these words, in any case.
    Choice(&'static [&'static str]),
    /// Modifier keys and one key, joined with `+`.
    Hotkey,
    /// As [`Shape::Hotkey`], or empty for none.
    OptionalHotkey,
    /// A list of folders, each `~`, starting with `~/`, or a full path.
    Folders,
}

/// The kind of value the setting `key` takes; `None` if it is not a setting.
fn shape(key: &str) -> Option<Shape> {
    const THEMES: &[&str] = &["system", "light", "dark"];
    const ENGINES: &[&str] = &["google", "duckduckgo", "bing", "brave", "ecosia", "kagi"];
    Some(match key {
        HOTKEY => Shape::Hotkey,
        CLIPBOARD_HOTKEY | WINDOWS_HOTKEY => Shape::OptionalHotkey,
        "general.theme" => Shape::Choice(THEMES),
        "general.start_at_login"
        | "general.show_preview"
        | "files.built_in_drives"
        | "clipboard.keep_history"
        | "windows.show_in_search"
        | "privacy.download_exchange_rates" => Shape::Bool,
        "files.indexed_folders" | "files.excluded_folders" => Shape::Folders,
        "clipboard.keep_days" => Shape::Days,
        "web.search_engine" => Shape::Choice(ENGINES),
        _ => return None,
    })
}

/// Whether `name` is a table that holds settings, such as `general`.
fn is_table(name: &str) -> bool {
    KEYS.iter()
        .any(|key| key.split_once('.').is_some_and(|(table, _)| table == name))
}

/// What a setting of `shape` takes, for when it was given something else.
fn describe(shape: Shape) -> String {
    match shape {
        Shape::Bool => "must be true or false".to_string(),
        Shape::Days => format!(
            "must be a whole number of days from {} to {}",
            KEEP_DAYS.start(),
            KEEP_DAYS.end()
        ),
        Shape::Choice(choices) => format!("must be one of {}", list(choices)),
        Shape::Hotkey | Shape::OptionalHotkey => {
            format!("must be text such as \"{}\"", hotkey::default_hotkey())
        }
        Shape::Folders => "must be a list of folders, such as [\"~/Documents\"]".to_string(),
    }
}

/// `items` as a person writes a list: "a, b or c".
fn list(items: &[&str]) -> String {
    match items {
        [] => String::new(),
        [only] => (*only).to_string(),
        [rest @ .., last] => format!("{} or {last}", rest.join(", ")),
    }
}

/// `value` written the one way the setting `key` keeps it, if the setting
/// can take it.
pub(crate) fn check(key: &str, value: Value) -> Result<Value, SetError> {
    let shape = shape(key).ok_or(SetError::UnknownKey)?;
    match (shape, value) {
        (Shape::Bool, value @ Value::Bool(_)) => Ok(value),
        (Shape::Days, Value::Number(days)) if KEEP_DAYS.contains(&days) => Ok(Value::Number(days)),
        (Shape::Days, Value::Number(_)) => Err(SetError::Invalid(describe(shape))),
        (Shape::Choice(choices), Value::Text(text)) => {
            let word = text.trim().to_lowercase();
            match choices.iter().find(|choice| **choice == word) {
                Some(choice) => Ok(Value::Text((*choice).to_string())),
                None => Err(SetError::Invalid(describe(shape))),
            }
        }
        (Shape::OptionalHotkey, Value::Text(text)) if text.trim().is_empty() => {
            Ok(Value::Text(String::new()))
        }
        (Shape::Hotkey | Shape::OptionalHotkey, Value::Text(text)) => hotkey::normalize(&text)
            .map(Value::Text)
            .map_err(SetError::Invalid),
        (Shape::Folders, Value::List(folders)) => {
            for entry in &folders {
                folder(entry).map_err(SetError::Invalid)?;
            }
            Ok(Value::List(folders))
        }
        _ => Err(SetError::WrongType),
    }
}

/// Why the setting `key` cannot take `value`, which [`check`] has checked,
/// beside the other `settings`: two hotkeys cannot be the same keys.
pub(crate) fn clash(key: &str, value: &Value, settings: &Settings) -> Option<String> {
    let mut others = settings.clone();
    match key {
        HOTKEY => others.hotkey.clear(),
        CLIPBOARD_HOTKEY => others.clipboard_hotkey.clear(),
        WINDOWS_HOTKEY => others.windows_hotkey.clear(),
        _ => return None,
    }
    match value {
        Value::Text(keys) => others.taken().clash(keys),
        _ => None,
    }
}

/// Whether `entry` names a folder the same way on any computer: `~` for the
/// home folder, a path inside it starting with `~/`, or a full path on macOS,
/// Linux or Windows.
fn folder(entry: &str) -> Result<(), String> {
    let bytes = entry.as_bytes();
    let windows_drive = bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'\\' | b'/');
    let whole = entry == "~"
        || entry.starts_with("~/")
        || entry.starts_with("~\\")
        || entry.starts_with('/')
        || entry.starts_with("\\\\")
        || windows_drive;
    if whole {
        Ok(())
    } else {
        Err(format!(
            "\"{entry}\" must start with ~ for the home folder, or be a full path"
        ))
    }
}

/// The settings in `document`, and what in it could not be used, in the
/// order of its lines.
pub(crate) fn read(document: &Document<&str>) -> (Settings, Vec<Problem>) {
    let text = document.raw();
    let mut settings = Settings::default();
    let mut problems = Vec::new();
    let mut report = |line: Option<usize>, key: &str, message: String| {
        problems.push(Problem {
            line,
            key: key.to_string(),
            message,
        });
    };
    let root = document.as_table();
    // Read after Ferrolight's own hotkeys, wherever they are in the file.
    let (mut listed_quicklinks, mut listed_items, mut listed_snippets) = (None, None, None);
    for (table_name, item) in root.iter() {
        let line = line_in(text, root, table_name);
        if table_name == ITEMS {
            listed_items = Some((line, item));
            continue;
        }
        if table_name == SNIPPETS {
            listed_snippets = Some((line, item));
            continue;
        }
        if !is_table(table_name) {
            report(
                line,
                table_name,
                "is not a setting Ferrolight knows; it is kept but does nothing".to_string(),
            );
            continue;
        }
        let Some(table) = item.as_table_like() else {
            report(
                line,
                table_name,
                format!("must be a table of settings, written [{table_name}]"),
            );
            continue;
        };
        for (name, item) in table.iter() {
            let key = format!("{table_name}.{name}");
            let line = line_in(text, table, name).or(line);
            if key == QUICKLINKS {
                listed_quicklinks = Some((line, item));
                continue;
            }
            let Some(shape) = shape(&key) else {
                report(
                    line,
                    &key,
                    "is not a setting Ferrolight knows; it is kept but does nothing".to_string(),
                );
                continue;
            };
            if let Shape::Folders = shape {
                match read_folders(text, item) {
                    Some((folders, wrong)) => {
                        for (line, message) in wrong {
                            report(line, &key, message);
                        }
                        settings.assign(&key, Value::List(folders));
                    }
                    None => report(line, &key, describe(shape)),
                }
                continue;
            }
            let checked = match value_of(item) {
                Some(value) => check(&key, value),
                None => Err(SetError::WrongType),
            };
            match checked {
                Ok(value) => settings.assign(&key, value),
                Err(SetError::Invalid(reason)) => report(line, &key, reason),
                Err(_) => report(line, &key, describe(shape)),
            }
        }
    }
    // Checked after all are read, as the file can name them in any order. The
    // one that shows Ferrolight counts first, then the clipboard history's.
    for key in [CLIPBOARD_HOTKEY, WINDOWS_HOTKEY] {
        let keys = settings.get(key).unwrap_or(Value::Text(String::new()));
        let mut first = settings.clone();
        first.windows_hotkey.clear();
        let Some(reason) = clash(key, &keys, &first) else {
            continue;
        };
        let line = key.split_once('.').and_then(|(table, name)| {
            let table = root.get(table).and_then(Item::as_table_like)?;
            line_in(text, table, name)
        });
        report(line, key, reason);
        settings.assign(key, Value::Text(String::new()));
    }
    // Then what counts first when two have the same Keyword or keys.
    let mut taken = Taken::by_ferrolight(&settings);
    if let Some((line, item)) = listed_quicklinks {
        match quicklinks::read(text, item, &mut taken) {
            Some(listed) => {
                for (line, message) in listed.wrong {
                    report(line, QUICKLINKS, message);
                }
                let usable = listed.usable.into_iter();
                settings.quicklinks = usable.map(|(_, link)| link).collect();
            }
            None => report(line, QUICKLINKS, quicklinks::must_be()),
        }
    }
    if let Some((line, item)) = listed_items {
        let mut taken = settings.taken();
        match items::read(text, item, &mut taken) {
            Some(listed) => {
                for (line, message) in listed.wrong {
                    report(line, ITEMS, message);
                }
                settings.items = listed.usable;
            }
            None => report(line, ITEMS, items::must_be()),
        }
    }
    if let Some((line, item)) = listed_snippets {
        match snippets::read(text, item, &mut settings.taken()) {
            Some(listed) => {
                for (line, message) in listed.wrong {
                    report(line, SNIPPETS, message);
                }
                let usable = listed.usable.into_iter();
                settings.snippets = usable.map(|(_, snippet)| snippet).collect();
            }
            None => report(line, SNIPPETS, snippets::must_be()),
        }
    }
    problems.sort_by_key(|problem| problem.line.unwrap_or(usize::MAX));
    (settings, problems)
}

/// The line that `name` in `table` starts on: its key's, or else its value's.
pub(crate) fn line_in(text: &str, table: &dyn TableLike, name: &str) -> Option<usize> {
    let (key, item) = table.get_key_value(name)?;
    key.span()
        .or_else(|| item.span())
        .map(|span| line_of(text, span.start))
}

/// The folders listed in `item`, leaving out each one that cannot be used,
/// which is given with its line and why; `None` if `item` is not a list.
#[allow(clippy::type_complexity)]
fn read_folders(text: &str, item: &Item) -> Option<(Vec<String>, Vec<(Option<usize>, String)>)> {
    let array = item.as_array()?;
    let mut folders = Vec::new();
    let mut wrong = Vec::new();
    for entry in array.iter() {
        let line = entry.span().map(|span| line_of(text, span.start));
        match entry.as_str() {
            Some(path) => match folder(path) {
                Ok(()) => folders.push(path.to_string()),
                Err(reason) => wrong.push((line, reason)),
            },
            None => wrong.push((line, "each folder must be text in quotes".to_string())),
        }
    }
    Some((folders, wrong))
}

/// The value in `item` as one of [`Value`]'s kinds, if it is one of them.
/// A whole number outside what a [`Value::Number`] holds becomes the nearest
/// one it does, which no setting takes.
fn value_of(item: &Item) -> Option<Value> {
    let value = item.as_value()?;
    if let Some(on) = value.as_bool() {
        return Some(Value::Bool(on));
    }
    if let Some(number) = value.as_integer() {
        return Some(Value::Number(number.clamp(0, i64::from(u32::MAX)) as u32));
    }
    if let Some(text) = value.as_str() {
        return Some(Value::Text(text.to_string()));
    }
    None
}

/// Sets the setting `key` in `document` to `value`, which [`check`] has
/// checked. An existing value is replaced keeping the spaces and comment
/// around it; a missing one is added to the end of its table, and a missing
/// table to the end of the file.
pub(crate) fn write(document: &mut DocumentMut, key: &str, value: &Value) {
    let Some((table_name, name)) = key.split_once('.') else {
        return;
    };
    let root = document.as_table_mut();
    if !root.get(table_name).is_some_and(Item::is_table_like) {
        root.insert(table_name, Item::Table(Table::new()));
    }
    let Some(table) = root.get_mut(table_name).and_then(Item::as_table_like_mut) else {
        return;
    };
    let new = match value {
        Value::Bool(on) => toml_edit::Value::from(*on),
        Value::Number(number) => toml_edit::Value::from(i64::from(*number)),
        Value::Text(text) => toml_edit::Value::from(text.as_str()),
        Value::List(items) => {
            toml_edit::Value::Array(items.iter().map(String::as_str).collect::<Array>())
        }
    };
    put(table, name, new);
}

/// Sets `name` in `table` to `new`, keeping the spaces and comment around the
/// value it replaces.
pub(crate) fn put(table: &mut dyn TableLike, name: &str, mut new: toml_edit::Value) {
    match table.get_mut(name) {
        Some(item) => {
            if let Some(old) = item.as_value() {
                *new.decor_mut() = old.decor().clone();
            }
            *item = Item::Value(new);
        }
        None => {
            table.insert(name, Item::Value(new));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{SearchEngine, Theme};

    #[test]
    fn every_key_has_a_shape_and_every_choice_names_a_value() {
        for key in KEYS {
            assert!(shape(key).is_some(), "{key}");
        }
        let Some(Shape::Choice(themes)) = shape("general.theme") else {
            panic!("the theme is a choice");
        };
        let themes: Vec<_> = themes.iter().map(|key| Theme::from_key(key)).collect();
        assert_eq!(themes, Theme::ALL.map(Some));
        let Some(Shape::Choice(engines)) = shape("web.search_engine") else {
            panic!("the search engine is a choice");
        };
        let engines: Vec<_> = engines
            .iter()
            .map(|key| SearchEngine::from_key(key))
            .collect();
        assert_eq!(engines, SearchEngine::ALL.map(Some));
    }

    #[test]
    fn lists_read_as_a_person_writes_them() {
        assert_eq!(list(&["a"]), "a");
        assert_eq!(list(&["a", "b"]), "a or b");
        assert_eq!(list(&["a", "b", "c"]), "a, b or c");
    }
}
