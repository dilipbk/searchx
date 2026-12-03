//! Scopes: a filter written as `/name` at the start of a Query that narrows
//! what is searched. Which Scope a Query starts with is chosen here, from a
//! table of each Scope's name and aliases.
//!
//! There is one Scope so far, the clipboard history; piece 5 adds the others
//! (`/file`, `/folder`, `/app`, `/settings`, ...) to [`SCOPES`] and shows a
//! chosen Scope as a chip.

/// A Scope a Query can be narrowed to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    /// The clipboard history: its entries instead of apps, files and folders.
    Clipboard,
}

/// A Scope with the name and aliases it is typed as, all in lower case.
struct Named<S> {
    scope: S,
    name: &'static str,
    aliases: &'static [&'static str],
}

impl<S> Named<S> {
    /// The Scope's name, then its aliases.
    fn spellings(&self) -> impl Iterator<Item = &'static str> + '_ {
        std::iter::once(self.name).chain(self.aliases.iter().copied())
    }
}

/// Every Scope.
const SCOPES: &[Named<Scope>] = &[Named {
    scope: Scope::Clipboard,
    name: "clipboard",
    aliases: &["clip", "cb"],
}];

/// The Scope a Query starts with, if any.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Chosen<'q, S = Scope> {
    /// An ordinary Query, narrowed to no Scope.
    None,
    /// The Query is narrowed to `scope`, and `words`, what follows the first
    /// space, filter within it.
    One { scope: S, words: &'q str },
}

/// The Scope `query` starts with, if any.
pub(crate) fn choose(query: &str) -> Chosen<'_> {
    choose_from(SCOPES, query)
}

fn choose_from<'q, S: Copy>(scopes: &[Named<S>], query: &'q str) -> Chosen<'q, S> {
    let Some(rest) = query.trim_start().strip_prefix('/') else {
        return Chosen::None;
    };
    let (typed, words) = match rest.find(char::is_whitespace) {
        Some(space) => (&rest[..space], rest[space..].trim_start()),
        None => (rest, ""),
    };
    if typed.is_empty() {
        return Chosen::None;
    }
    let typed = typed.to_lowercase();
    match scopes
        .iter()
        .find(|named| named.spellings().any(|s| s == typed))
    {
        Some(named) => Chosen::One {
            scope: named.scope,
            words,
        },
        None => Chosen::None,
    }
}
