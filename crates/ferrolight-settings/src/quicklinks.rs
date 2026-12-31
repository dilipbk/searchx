//! Quicklinks: what one may be, the six that come with Ferrolight, and
//! reading and writing them in the settings file (ADR 0019).

use ferrolight_core::same_keyword;
use toml_edit::visit_mut::{visit_table_mut, VisitMut};
use toml_edit::{
    Array, ArrayOfTables, Decor, DocumentMut, InlineTable, Item, RawString, Table, TableLike,
};

use crate::keys::{line_in, put};
use crate::{line_of, SetError};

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
    })
    .into()
}

/// `link` without the space around its parts, if it can be used beside the
/// `others`; or else why not.
fn check<'a>(
    link: Quicklink,
    mut others: impl Iterator<Item = &'a Quicklink> + Clone,
) -> Result<Quicklink, String> {
    let link = Quicklink {
        name: link.name.trim().to_string(),
        keyword: link
            .keyword
            .map(|keyword| keyword.trim().to_string())
            .filter(|keyword| !keyword.is_empty()),
        address: link.address.trim().to_string(),
    };
    if link.name.is_empty() {
        return Err("a name is needed".to_string());
    }
    if link.name.contains(char::is_control) {
        return Err("the name must be on one line".to_string());
    }
    check_address(&link.address)?;
    // What is learned about a Quicklink is kept by its address.
    let mut same = others.clone().filter(|other| other.address == link.address);
    if let Some(other) = same.next() {
        return Err(format!("the address is already used by {}", other.name));
    }
    let Some(keyword) = &link.keyword else {
        if link.takes_words() {
            return Err(format!(
                "a keyword is needed, as {WORDS} in the address is what is typed after it"
            ));
        }
        return Ok(link);
    };
    if !keyword.starts_with(char::is_alphabetic)
        || keyword.contains(|c: char| c.is_whitespace() || c.is_control())
    {
        return Err("the keyword must be one word that starts with a letter".to_string());
    }
    let taken = others.find(|other| {
        let theirs = other.keyword.as_ref();
        theirs.is_some_and(|theirs| same_keyword(theirs, keyword))
    });
    match taken {
        Some(other) => Err(format!(
            "the keyword {keyword} is already used by {}",
            other.name
        )),
        None => Ok(link),
    }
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

/// The Quicklinks a settings file lists.
#[derive(Default)]
pub(crate) struct Listed {
    /// Each one that can be used, with its place among all those listed.
    pub usable: Vec<(usize, Quicklink)>,
    /// What cannot be used: its line and why.
    pub wrong: Vec<(Option<usize>, String)>,
}

/// The Quicklinks listed in `item`, from a file holding `text`; `None` if it
/// is not a list.
pub(crate) fn read(text: &str, item: &Item) -> Option<Listed> {
    let mut listed = Listed::default();
    match item {
        Item::ArrayOfTables(tables) => {
            for (at, table) in tables.iter().enumerate() {
                let line = table.span().map(|span| line_of(text, span.start));
                read_one(text, at, table, line, &mut listed);
            }
        }
        Item::Value(toml_edit::Value::Array(array)) => {
            for (at, value) in array.iter().enumerate() {
                let line = value.span().map(|span| line_of(text, span.start));
                match value.as_inline_table() {
                    Some(table) => read_one(text, at, table, line, &mut listed),
                    None => listed.wrong.push((line, must_be())),
                }
            }
        }
        _ => return None,
    }
    Some(listed)
}

/// What `web.quicklinks` takes, for when it was given something else.
pub(crate) fn must_be() -> String {
    "must be Quicklinks, each under a line [[web.quicklinks]] with a name and an address"
        .to_string()
}

/// Adds the Quicklink in `table`, the one at `at` in the file, to `listed`.
fn read_one(
    text: &str,
    at: usize,
    table: &dyn TableLike,
    line: Option<usize>,
    listed: &mut Listed,
) {
    for (name, _) in table.iter() {
        if !["name", "keyword", "address"].contains(&name) {
            let message = format!(
                "does not take {name}; it is kept but does nothing (a Quicklink has a name, \
                 a keyword and an address)"
            );
            listed.wrong.push((line_in(text, table, name), message));
        }
    }
    let part = |name: &str| match table.get(name) {
        Some(item) => match item.as_str() {
            Some(part) => Ok(Some(part.to_string())),
            None => Err(format!("its {name} must be text in quotes")),
        },
        None => Ok(None),
    };
    let link = (|| {
        let link = Quicklink {
            name: part("name")?.unwrap_or_default(),
            keyword: part("keyword")?,
            address: part("address")?.unwrap_or_default(),
        };
        check(link, listed.usable.iter().map(|(_, link)| link))
    })();
    match link {
        Ok(link) => listed.usable.push((at, link)),
        Err(reason) => {
            let which = match table.get("name").and_then(Item::as_str) {
                Some(name) if !name.trim().is_empty() => format!("\"{}\"", name.trim()),
                _ => "one Quicklink".to_string(),
            };
            let message = format!("{which} is left out: {reason}");
            listed.wrong.push((line, message));
        }
    }
}

/// Changes the Quicklinks in `document`, which has the `current` ones: the one
/// at `at` in `current` becomes `link`, or goes away if that is `None`, and
/// with no `at`, `link` is added at the end. Only that one's lines change,
/// except that a file listing none gets the whole list.
pub(crate) fn write(
    document: &mut DocumentMut,
    current: &[Quicklink],
    at: Option<usize>,
    link: Option<Quicklink>,
) -> Result<(), SetError> {
    let others = current.iter().enumerate();
    let others = others
        .filter(|(other, _)| Some(*other) != at)
        .map(|(_, other)| other);
    let link = link
        .map(|link| check(link, others))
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

    let places: Vec<usize> = match web.get("quicklinks").and_then(|item| read("", item)) {
        Some(listed) => listed.usable.into_iter().map(|(place, _)| place).collect(),
        None => {
            web.insert("quicklinks", list(current, in_tables));
            (0..current.len()).collect()
        }
    };
    let place = at.and_then(|at| places.get(at).copied());
    let Some(item) = web.get_mut("quicklinks") else {
        return Ok(());
    };
    // The comments above a table that goes, and its place in the file.
    let mut above = None;
    match (place, link) {
        (Some(place), Some(link)) => {
            let table: Option<&mut dyn TableLike> = match item {
                Item::ArrayOfTables(tables) => tables.get_mut(place).map(|table| table as _),
                item => item
                    .as_array_mut()
                    .and_then(|array| array.get_mut(place)?.as_inline_table_mut())
                    .map(|table| table as _),
            };
            if let Some(table) = table {
                fill(table, &link);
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
                above = tables.get(place).map(|table| {
                    let comments = text_of(table.decor().prefix()).to_string();
                    (table.position(), comments)
                });
                tables.remove(place);
                // With no list at all the ones that come with Ferrolight are back.
                if tables.is_empty() {
                    *item = list(&[], in_tables);
                }
            }
        }
        (None, Some(link)) => {
            if let Some(tables) = item.as_array_of_tables_mut() {
                let mut table = Table::new();
                fill(&mut table, &link);
                tables.push(table);
            } else if let Some(array) = item.as_array_mut() {
                let mut table = InlineTable::new();
                fill(&mut table, &link);
                array.push(table);
            }
        }
        (None, None) => {}
    }
    if let Some((at, comments)) = above.filter(|(_, comments)| comments.contains('#')) {
        put_above_next(document, at, &comments);
    }
    Ok(())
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

/// `links` as the value of `quicklinks`: each under its own `[[...]]` line if
/// `in_tables`, or else in one line. None is always `[]`.
fn list(links: &[Quicklink], in_tables: bool) -> Item {
    if in_tables && !links.is_empty() {
        let mut tables = ArrayOfTables::new();
        for link in links {
            let mut table = Table::new();
            fill(&mut table, link);
            tables.push(table);
        }
        return Item::ArrayOfTables(tables);
    }
    let mut array = Array::new();
    for link in links {
        let mut table = InlineTable::new();
        fill(&mut table, link);
        array.push(table);
    }
    Item::Value(array.into())
}

/// Writes `link` in `table`, leaving a part that is the same as it is written.
fn fill(table: &mut dyn TableLike, link: &Quicklink) {
    let parts = [
        ("name", Some(&link.name)),
        ("keyword", link.keyword.as_ref()),
        ("address", Some(&link.address)),
    ];
    for (name, part) in parts {
        let Some(part) = part else {
            table.remove(name);
            continue;
        };
        let written = table.get(name).and_then(Item::as_str);
        if written.map(str::trim) != Some(part) {
            put(table, name, part.as_str().into());
        }
    }
}
