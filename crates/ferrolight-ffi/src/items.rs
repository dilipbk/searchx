//! The Items with a Keyword or a hotkey as the boundary shows them, and what
//! pressing a hotkey does (ADR 0020).

use ferrolight_core::{Core, Keyword, Kind};
use ferrolight_settings::{ItemKeys, Settings};

/// The Keywords of the settings as the core finds them.
pub(crate) fn for_core(items: &[ItemKeys]) -> Vec<Keyword> {
    items
        .iter()
        .filter_map(|item| {
            Some(Keyword {
                kind: item.kind,
                locator: item.item.clone(),
                keyword: item.keyword.clone()?,
            })
        })
        .collect()
}

/// Whether each of `items` is gone from `core`.
pub(crate) fn gone(core: &Core, items: &[ItemKeys]) -> Vec<bool> {
    let items: Vec<_> = items
        .iter()
        .map(|item| (item.kind, item.item.as_str()))
        .collect();
    core.are_gone(&items)
}

/// What has the keys `hotkey` in `settings`: its Kind, where it is and its name
/// there.
pub(crate) fn pressed<'a>(
    settings: &'a Settings,
    hotkey: &str,
) -> Option<(Kind, &'a str, &'a str)> {
    let has = |theirs: &Option<String>| theirs.as_deref() == Some(hotkey);
    let link = settings.quicklinks.iter().find(|link| has(&link.hotkey));
    if let Some(link) = link {
        return Some((Kind::Quicklink, &link.address, &link.name));
    }
    let snippet = settings.snippets.iter().find(|it| has(&it.hotkey));
    if let Some(snippet) = snippet {
        return Some((Kind::Snippet, &snippet.name, &snippet.name));
    }
    let item = settings.items.iter().find(|item| has(&item.hotkey))?;
    Some((item.kind, &item.item, &item.name))
}

/// What is said of the Item called `name` once it is gone, and why it may be.
pub(crate) fn not_found(kind: Kind, name: &str) -> (String, &'static str) {
    let why = match kind {
        Kind::App | Kind::File | Kind::Folder => {
            "It was moved or removed, or its drive is not connected"
        }
        _ => "This computer does not have it",
    };
    (format!("{name} was not found"), why)
}
