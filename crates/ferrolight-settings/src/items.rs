//! The Items other than Quicklinks and Snippets with a Keyword or a hotkey, read and written
//! in the settings file (ADR 0020).

use ferrolight_core::Kind;
use toml_edit::{ArrayOfTables, DocumentMut, Item, TableLike};

use crate::entries::{self, Parts, Wrong};
use crate::taken::Taken;
use crate::SetError;

/// The list's name in the settings file.
pub(crate) const ITEMS: &str = "items";

/// An app, file, folder, settings page or Command with a Keyword, a hotkey or
/// both. A [`crate::Quicklink`] and a [`crate::Snippet`] have their own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemKeys {
    /// What to call the Item where it is listed, even when it is gone.
    pub name: String,
    pub kind: Kind,
    /// Where the Item is: the locator its Results have.
    pub item: String,
    /// The one word that finds it at once.
    pub keyword: Option<String>,
    /// The keys that open it from any app, written as `general.hotkey` is.
    pub hotkey: Option<String>,
}

impl ItemKeys {
    pub(crate) fn is_for(&self, other: &ItemKeys) -> bool {
        self.kind == other.kind && self.item == other.item
    }
}

/// The names of an entry's parts in the settings file.
const PARTS: &[&str] = &["name", "kind", "item", "keyword", "hotkey"];

/// The entries a settings file lists.
#[derive(Default)]
pub(crate) struct Listed {
    /// Each one that can be used.
    pub usable: Vec<ItemKeys>,
    /// What cannot be used.
    pub wrong: Vec<Wrong>,
}

/// `item` with its parts written one way and nothing that is `taken`; or else
/// why it cannot be used. It can be left with neither a Keyword nor a hotkey.
fn check(item: ItemKeys, taken: &Taken) -> Result<ItemKeys, String> {
    let own = match item.kind {
        Kind::Quicklink => {
            Some("a Quicklink has its keyword and hotkey under its own line [[web.quicklinks]]")
        }
        Kind::Snippet => {
            Some("a Snippet has its keyword and hotkey under its own line [[snippets]]")
        }
        _ => None,
    };
    if let Some(own) = own {
        return Err(own.to_string());
    }
    let name = entries::name(&item.name)?;
    if item.item.trim().is_empty() {
        return Err("its item is needed, which says where it is".to_string());
    }
    Ok(ItemKeys {
        name,
        kind: item.kind,
        item: item.item,
        keyword: taken.free_keyword(item.keyword)?,
        hotkey: taken.free_hotkey(item.hotkey)?,
    })
}

/// The entries listed in `item`, from a file holding `text`, with nothing that
/// is `taken`, which what they have is added to; `None` if it is not a list.
pub(crate) fn read(text: &str, item: &Item, taken: &mut Taken) -> Option<Listed> {
    let mut listed = Listed::default();
    for (line, table) in entries::each(text, item)? {
        let Some(table) = table else {
            listed.wrong.push((line, must_be()));
            continue;
        };
        let takes = "an item has a name, a kind, an item, a keyword and a hotkey";
        entries::report_unknown(text, table, PARTS, takes, &mut listed.wrong);
        match read_one(table, &listed, taken) {
            Ok(item) => {
                taken.add(&item.name, item.keyword.as_deref(), item.hotkey.as_deref());
                listed.usable.push(item);
            }
            Err(reason) => {
                let message = entries::left_out(table, "one item", &reason);
                listed.wrong.push((line, message));
            }
        }
    }
    Some(listed)
}

/// The entry in `table`, if it can be used after the ones `listed`.
fn read_one(table: &dyn TableLike, listed: &Listed, taken: &Taken) -> Result<ItemKeys, String> {
    let part = |name| entries::part(table, name);
    let kind = part("kind")?.and_then(|word| Kind::from_word(word.trim()));
    let item = ItemKeys {
        name: part("name")?.unwrap_or_default(),
        kind: kind.ok_or("its kind must be app, file, folder, settings or command")?,
        item: part("item")?.unwrap_or_default(),
        keyword: part("keyword")?,
        hotkey: part("hotkey")?,
    };
    let item = check(item, taken)?;
    if item.keyword.is_none() && item.hotkey.is_none() {
        return Err("a keyword or a hotkey is needed".to_string());
    }
    if listed.usable.iter().any(|other| other.is_for(&item)) {
        return Err("the same item is listed above already".to_string());
    }
    Ok(item)
}

/// What `items` takes, for when it was given something else.
pub(crate) fn must_be() -> String {
    "must be items, each under a line [[items]] with a name, a kind and an item".to_string()
}

/// `item` as it is written in the file.
fn parts(item: &ItemKeys) -> Parts<'_> {
    vec![
        ("name", Some(&item.name)),
        ("kind", Some(item.kind.word())),
        ("item", Some(&item.item)),
        ("keyword", item.keyword.as_deref()),
        ("hotkey", item.hotkey.as_deref()),
    ]
}

/// Gives the Item of `item` its Keyword and hotkey in `document`, changing only
/// the lines of its entry, or adding one; with neither, its entry goes. One left
/// out for a mistake is its entry too, and any past the first goes. `taken` is
/// what everything but this Item has.
pub(crate) fn write(
    document: &mut DocumentMut,
    item: ItemKeys,
    taken: &Taken,
) -> Result<(), SetError> {
    let item = check(item, taken).map_err(SetError::Invalid)?;
    let is_for_it = |table: &dyn TableLike| {
        let part = |name| table.get(name).and_then(Item::as_str);
        part("kind") == Some(item.kind.word()) && part("item") == Some(&item.item)
    };
    let root = document.as_table_mut();
    let listed = root.get(ITEMS).and_then(|list| entries::each("", list));
    let is_list = listed.is_some();
    let places = listed.into_iter().flatten().enumerate();
    let mut places: Vec<usize> = places
        .filter(|(_, (_, table))| table.is_some_and(is_for_it))
        .map(|(place, _)| place)
        .collect();
    if item.keyword.is_some() || item.hotkey.is_some() {
        if !is_list {
            root.insert(ITEMS, Item::ArrayOfTables(ArrayOfTables::new()));
        }
        let first = (!places.is_empty()).then(|| places.remove(0));
        if let Some(list) = root.get_mut(ITEMS) {
            entries::change(list, first, Some(parts(&item)));
        }
    }
    for place in places.into_iter().rev() {
        let Some(list) = document.get_mut(ITEMS) else {
            break;
        };
        let gone = entries::change(list, Some(place), None);
        entries::keep_comments(document, gone);
    }
    Ok(())
}
