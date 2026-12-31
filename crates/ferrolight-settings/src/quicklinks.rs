//! Quicklinks: what one may be, the six that come with Ferrolight, and
//! reading and writing them in the settings file (ADR 0019).

use toml_edit::{DocumentMut, Item, Table, TableLike};

use crate::entries::{self, Parts, Wrong};
use crate::taken::Taken;
use crate::SetError;

/// What the words typed after the Keyword take the place of in an address.
const WORDS: &str = "{query}";

/// Schemes that open a file or run a script or a program, not a site or an app.
const REFUSED: &[&str] = &[
    "file",
    "javascript",
    "vbscript",
    "data",
    "shell",
    "ms-msdt",
    "search-ms",
    "search",
    // Can stand before any other address, as in url:file:///x.
    "url",
];

/// A named address that a person opens by its name or its Keyword.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quicklink {
    /// The name shown and searched for, such as "Google".
    pub name: String,
    /// The one word that finds it at once, such as "g"; one that takes words
    /// always has it.
    pub keyword: Option<String>,
    /// The site or app link it opens, with `{query}` where the words go.
    pub address: String,
    /// The keys that open it from any app, or show its Keyword in the search
    /// field when it takes words; written as `general.hotkey` is.
    pub hotkey: Option<String>,
}

impl Quicklink {
    /// Whether its address asks for words, typed after its Keyword.
    pub fn takes_words(&self) -> bool {
        self.address.contains(WORDS)
    }

    /// The address to open, with `words` encoded in each place that asks for
    /// them, so that nothing in them can change the rest of the address.
    pub fn address_for(&self, words: &str) -> String {
        let mut encoded = String::with_capacity(words.len());
        for byte in words.bytes() {
            if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
                encoded.push(char::from(byte));
            } else {
                encoded.push_str(&format!("%{byte:02X}"));
            }
        }
        self.address.replace(WORDS, &encoded)
    }

    /// Where it goes, as shown to a person: the site's name without "www.",
    /// or an app link's scheme, such as `obsidian:`.
    pub fn site(&self) -> &str {
        let Some((scheme, rest)) = self.address.split_once(':') else {
            return &self.address;
        };
        match site_part(scheme, rest) {
            Some(site) => {
                let host = after_sign_in(site);
                match host.get(..4) {
                    Some(www) if www.eq_ignore_ascii_case("www.") => &host[4..],
                    _ => host,
                }
            }
            None => &self.address[..=scheme.len()],
        }
    }
}

/// The part of a web address that names the site, with any name to sign in
/// with and port; `None` for an app link. A browser reads `\` as `/`.
fn site_part<'a>(scheme: &str, rest: &'a str) -> Option<&'a str> {
    if !scheme.eq_ignore_ascii_case("https") && !scheme.eq_ignore_ascii_case("http") {
        return None;
    }
    let rest = rest.strip_prefix("//").unwrap_or("");
    let end = rest.find(['/', '\\', '?', '#']).unwrap_or(rest.len());
    Some(&rest[..end])
}

/// The site in `part`, which can have a name to sign in with before an `@`.
fn after_sign_in(part: &str) -> &str {
    part.rsplit_once('@').map_or(part, |(_, site)| site)
}

/// The Quicklinks of a settings file that lists none.
pub(crate) fn built_in() -> Vec<Quicklink> {
    [
        ("Google", "g", "https://www.google.com/search?q={query}"),
        ("DuckDuckGo", "ddg", "https://duckduckgo.com/?q={query}"),
        (
            "YouTube",
            "yt",
            "https://www.youtube.com/results?search_query={query}",
        ),
        (
            "Wikipedia",
            "w",
            "https://en.wikipedia.org/w/index.php?search={query}",
        ),
        ("GitHub", "gh", "https://github.com/search?q={query}"),
        (
            "Google Maps",
            "maps",
            "https://www.google.com/maps/search/?api=1&query={query}",
        ),
    ]
    .map(|(name, keyword, address)| Quicklink {
        name: name.to_string(),
        keyword: Some(keyword.to_string()),
        address: address.to_string(),
        hotkey: None,
    })
    .into()
}

/// `link` without the space around its parts, if it can be used beside the
/// `others`, with nothing that is `taken`; or else why not.
fn check<'a>(
    link: Quicklink,
    mut others: impl Iterator<Item = &'a Quicklink>,
    taken: &Taken,
) -> Result<Quicklink, String> {
    let name = entries::name(&link.name)?;
    let address = link.address.trim().to_string();
    check_address(&address)?;
    // What is learned about a Quicklink is kept by its address.
    if let Some(other) = others.find(|other| other.address == address) {
        return Err(format!("the address is already used by {}", other.name));
    }
    let link = Quicklink {
        name,
        keyword: taken.free_keyword(link.keyword)?,
        address,
        hotkey: taken.free_hotkey(link.hotkey)?,
    };
    if link.takes_words() && link.keyword.is_none() {
        return Err(format!(
            "a keyword is needed, as {WORDS} in the address is what is typed after it"
        ));
    }
    Ok(link)
}

/// Why `address` cannot be opened, if it cannot.
fn check_address(address: &str) -> Result<(), String> {
    if address.contains(|c: char| c.is_whitespace() || c.is_control()) {
        return Err("the address cannot have spaces in it; write a space as %20".to_string());
    }
    // One letter is a Windows drive, not a scheme.
    let parts = address.split_once(':').filter(|(scheme, _)| {
        scheme.len() >= 2
            && scheme.starts_with(|c: char| c.is_ascii_alphabetic())
            && scheme
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"+-.".contains(&byte))
    });
    let Some((scheme, rest)) = parts else {
        return Err(
            "the address must start with https:// or an app's own link, such as obsidian://"
                .to_string(),
        );
    };
    let lower = scheme.to_ascii_lowercase();
    if REFUSED.contains(&lower.as_str()) {
        return Err(format!(
            "an address starting with {lower}: is not a site or an app, so it cannot be opened"
        ));
    }
    if let Some(part) = site_part(scheme, rest) {
        // It ends the name of the site in a browser, but not on macOS.
        if rest.contains('\\') {
            return Err("the address cannot have \\ in it; write it as %5C".to_string());
        }
        if part.contains(WORDS) {
            return Err(format!("{WORDS} cannot be in the name of the site"));
        }
        let site = after_sign_in(part);
        if site.is_empty() || site.starts_with(':') {
            return Err("the address must name a site, such as https://example.com".to_string());
        }
    }
    Ok(())
}

/// The names of a Quicklink's parts in the settings file.
const PARTS: &[&str] = &["name", "keyword", "address", "hotkey"];

/// The Quicklinks a settings file lists.
#[derive(Default)]
pub(crate) struct Listed {
    /// Each one that can be used, with its place among all those listed.
    pub usable: Vec<(usize, Quicklink)>,
    /// What cannot be used.
    pub wrong: Vec<Wrong>,
}

/// The Quicklinks listed in `item`, from a file holding `text`, with nothing
/// that is `taken`, which what they have is added to; `None` if it is not a list.
pub(crate) fn read(text: &str, item: &Item, taken: &mut Taken) -> Option<Listed> {
    let mut listed = Listed::default();
    for (at, (line, table)) in entries::each(text, item)?.into_iter().enumerate() {
        let Some(table) = table else {
            listed.wrong.push((line, must_be()));
            continue;
        };
        let takes = "a Quicklink has a name, a keyword, an address and a hotkey";
        entries::report_unknown(text, table, PARTS, takes, &mut listed.wrong);
        match read_one(table, &listed, taken) {
            Ok(link) => {
                taken.add(&link.name, link.keyword.as_deref(), link.hotkey.as_deref());
                listed.usable.push((at, link));
            }
            Err(reason) => {
                let message = entries::left_out(table, "one Quicklink", &reason);
                listed.wrong.push((line, message));
            }
        }
    }
    Some(listed)
}

/// The Quicklink in `table`, if it can be used after the ones `listed`.
fn read_one(table: &dyn TableLike, listed: &Listed, taken: &Taken) -> Result<Quicklink, String> {
    let part = |name| entries::part(table, name);
    let link = Quicklink {
        name: part("name")?.unwrap_or_default(),
        keyword: part("keyword")?,
        address: part("address")?.unwrap_or_default(),
        hotkey: part("hotkey")?,
    };
    check(link, listed.usable.iter().map(|(_, link)| link), taken)
}

/// What `web.quicklinks` takes, for when it was given something else.
pub(crate) fn must_be() -> String {
    "must be Quicklinks, each under a line [[web.quicklinks]] with a name and an address"
        .to_string()
}

/// `link` as it is written in the file.
fn parts(link: &Quicklink) -> Parts<'_> {
    vec![
        ("name", Some(&link.name)),
        ("keyword", link.keyword.as_deref()),
        ("address", Some(&link.address)),
        ("hotkey", link.hotkey.as_deref()),
    ]
}

/// Changes the Quicklinks in `document`, which has the `current` ones: the one
/// at `at` in `current` becomes `link`, or goes away if that is `None`, and
/// with no `at`, `link` is added at the end. Only that one's lines change,
/// except that a file listing none gets the whole list. `own` is what Ferrolight
/// itself has taken, and `taken` what everything but the one changed has.
pub(crate) fn write(
    document: &mut DocumentMut,
    current: &[Quicklink],
    at: Option<usize>,
    link: Option<Quicklink>,
    mut own: Taken,
    taken: &Taken,
) -> Result<(), SetError> {
    let others = current.iter().enumerate();
    let others = others
        .filter(|(other, _)| Some(*other) != at)
        .map(|(_, other)| other);
    let link = link
        .map(|link| check(link, others, taken))
        .transpose()
        .map_err(SetError::Invalid)?;

    let root = document.as_table_mut();
    if !root.get("web").is_some_and(Item::is_table_like) {
        let mut web = Table::new();
        web.set_implicit(true);
        root.insert("web", Item::Table(web));
    }
    let Some(web) = root.get_mut("web") else {
        return Ok(());
    };
    // `[[web.quicklinks]]` cannot follow a table written in one line or with dots.
    let in_tables = web.as_table().is_some_and(|web| !web.is_dotted());
    let Some(web) = web.as_table_like_mut() else {
        return Ok(());
    };
    let places: Vec<usize> = match web
        .get("quicklinks")
        .and_then(|item| read("", item, &mut own))
    {
        Some(listed) => listed.usable.into_iter().map(|(place, _)| place).collect(),
        None => {
            let current: Vec<_> = current.iter().map(parts).collect();
            web.insert("quicklinks", entries::list(&current, in_tables));
            (0..current.len()).collect()
        }
    };
    let place = at.and_then(|at| places.get(at).copied());
    let Some(item) = web.get_mut("quicklinks") else {
        return Ok(());
    };
    let gone = entries::change(item, place, link.as_ref().map(parts));
    // With no list at all the ones that come with Ferrolight are back.
    if item
        .as_array_of_tables()
        .is_some_and(|tables| tables.is_empty())
    {
        *item = entries::list(&[], in_tables);
    }
    entries::keep_comments(document, gone);
    Ok(())
}
