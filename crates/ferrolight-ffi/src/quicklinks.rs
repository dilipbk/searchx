//! Quicklinks as the boundary shows and records them (ADR 0019): what a row
//! says, what choosing it opens or puts in the search field, and which of them
//! was chosen, without ever keeping the words typed for it.

use ferrolight_core::{same_keyword, split_keyword, SearchResult};
use ferrolight_settings::Quicklink;

/// What the Scope of the Quicklinks shows while there are none.
pub(crate) const NONE_YET: &str = "No Quicklinks yet";
pub(crate) const HOW_TO_ADD_ONE: &str = "Add one in Settings";

/// The Quicklinks of the settings as the core finds them: each known by its
/// address with no words filled in.
pub(crate) fn for_core(links: &[Quicklink]) -> Vec<ferrolight_core::Quicklink> {
    links
        .iter()
        .map(|link| ferrolight_core::Quicklink {
            name: link.name.clone(),
            keyword: link.keyword.clone(),
            locator: link.address.clone(),
            takes_words: link.takes_words(),
        })
        .collect()
}

/// What the row of a Quicklink says, opens and puts in the search field.
#[derive(Default)]
pub(crate) struct RowText {
    /// The words typed for it, shown after its name.
    pub words: String,
    /// Its second line: its site, after its Keyword while no words are typed.
    pub note: String,
    /// The address, with the words in it.
    pub address: String,
    /// What choosing it puts in the search field, while it waits for words;
    /// empty when it opens its address.
    pub fill: String,
    /// The address as the settings have it, without any words.
    pub saved_address: String,
}

/// The text of the row of `found`, a Quicklink.
pub(crate) fn row_text(found: &SearchResult) -> RowText {
    let link = Quicklink {
        name: found.name.clone(),
        keyword: found.keyword.clone(),
        address: found.locator.clone(),
        hotkey: None,
    };
    let site = link.site();
    if let Some(words) = &found.words {
        return RowText {
            words: words.clone(),
            note: site.to_string(),
            address: link.address_for(words),
            fill: String::new(),
            saved_address: link.address,
        };
    }
    let keyword = link.keyword.as_deref();
    RowText {
        words: String::new(),
        note: keyword.map_or_else(|| site.to_string(), |keyword| format!("{keyword} · {site}")),
        fill: keyword
            .filter(|_| link.takes_words())
            .map(|keyword| format!("{keyword} "))
            .unwrap_or_default(),
        address: link.address.clone(),
        saved_address: link.address,
    }
}

/// Which Quicklink a chosen row opened, and how.
pub(crate) enum Opened<'a> {
    /// The one with this address, found without words for it.
    WithoutWords(&'a str),
    /// The one with this address, with words in it that are not to be kept.
    WithWords(&'a str),
}

/// Which of `links` a row found for `typed` (what follows a Scope, if there is
/// one) opened `address` for; none if none of them gives that row.
pub(crate) fn opened<'a>(links: &'a [Quicklink], typed: &str, address: &str) -> Option<Opened<'a>> {
    let (word, words) = split_keyword(typed);
    let with_words = |link: &&Quicklink| {
        let keyword = link.keyword.as_deref();
        link.takes_words()
            && !words.is_empty()
            && keyword.is_some_and(|keyword| same_keyword(keyword, word))
            && link.address_for(words) == address
    };
    // Looked for first: another Quicklink can be saved with those very words in
    // its address, and they are not to be kept then either.
    if let Some(link) = links.iter().find(with_words) {
        return Some(Opened::WithWords(&link.address));
    }
    let link = links.iter().find(|link| link.address == address)?;
    Some(Opened::WithoutWords(&link.address))
}
