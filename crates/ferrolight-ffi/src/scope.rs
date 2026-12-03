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
    /// What was typed fits these Scopes equally well, in the table's order.
    /// Piece 5 offers them as Suggestions to pick from; until then the Query is
    /// an ordinary one. With one Scope in the table this cannot happen yet.
    Several(Vec<S>),
}

/// The Scope `query` starts with, if any.
///
/// A Query starts with a Scope when, after any spaces, it is `/` and then
/// letters up to the first space or its end; the words after that space filter
/// within the Scope. The letters choose a Scope, ignoring case, by the first of
/// these that some Scope fits:
///
/// 1. they are exactly a Scope's name or one of its aliases;
/// 2. they begin a Scope's name or alias, and no other Scope's;
/// 3. they appear in order in a Scope's name, and in no other Scope's name.
///
/// When several Scopes fit at the first step any does, they are all returned.
/// When none fits at any step, the Query is ordinary, so a path such as
/// `/usr/local` is searched as typed.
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
    for step in [Step::Exactly, Step::Beginning, Step::InOrder] {
        let fitting: Vec<S> = scopes
            .iter()
            .filter(|named| step.fits(&typed, named))
            .map(|named| named.scope)
            .collect();
        match fitting.as_slice() {
            [] => continue,
            [scope] => {
                return Chosen::One {
                    scope: *scope,
                    words,
                }
            }
            _ => return Chosen::Several(fitting),
        }
    }
    Chosen::None
}

/// The ways letters typed after `/` can fit a Scope, tried in this order.
#[derive(Clone, Copy)]
enum Step {
    /// They are exactly its name or an alias.
    Exactly,
    /// They begin its name or an alias.
    Beginning,
    /// They appear in order in its name.
    InOrder,
}

impl Step {
    /// Whether `typed`, in lower case, fits `named` this way.
    fn fits<S>(self, typed: &str, named: &Named<S>) -> bool {
        match self {
            Step::Exactly => named.spellings().any(|spelling| spelling == typed),
            Step::Beginning => named
                .spellings()
                .any(|spelling| spelling.starts_with(typed)),
            Step::InOrder => in_order(typed, named.name),
        }
    }
}

/// Whether every character of `typed` appears in `name`, in the same order.
fn in_order(typed: &str, name: &str) -> bool {
    let mut name = name.chars();
    typed.chars().all(|wanted| name.any(|c| c == wanted))
}

#[cfg(test)]
mod tests {
    use super::{choose_from, Chosen, Named};

    /// A table with more Scopes than the app has yet, named by text, as piece 5
    /// might fill it: two that start alike, and one whose name begins another's.
    const TABLE: &[Named<&str>] = &[
        Named {
            scope: "file",
            name: "file",
            aliases: &[],
        },
        Named {
            scope: "folder",
            name: "folder",
            aliases: &["dir"],
        },
        Named {
            scope: "doc",
            name: "doc",
            aliases: &[],
        },
        Named {
            scope: "docker",
            name: "docker",
            aliases: &["dk"],
        },
    ];

    fn chosen(query: &str) -> Chosen<'_, &'static str> {
        choose_from(TABLE, query)
    }

    fn one<'q>(scope: &'static str, words: &'q str) -> Chosen<'q, &'static str> {
        Chosen::One { scope, words }
    }

    #[test]
    fn an_exact_name_or_alias_wins_over_a_name_it_begins() {
        assert_eq!(chosen("/doc"), one("doc", ""));
        assert_eq!(chosen("/DIR notes"), one("folder", "notes"));
        assert_eq!(chosen("/dk"), one("docker", ""));
    }

    #[test]
    fn a_beginning_only_one_scope_starts_with_chooses_it() {
        assert_eq!(chosen("/fi"), one("file", ""));
        assert_eq!(chosen("/fo taxes"), one("folder", "taxes"));
        assert_eq!(chosen("/di"), one("folder", ""));
        assert_eq!(chosen("/dock"), one("docker", ""));
    }

    #[test]
    fn a_beginning_several_scopes_start_with_chooses_none_of_them_yet() {
        assert_eq!(chosen("/f"), Chosen::Several(vec!["file", "folder"]));
        assert_eq!(
            chosen("/d"),
            Chosen::Several(vec!["folder", "doc", "docker"])
        );
    }

    #[test]
    fn letters_in_order_in_only_one_scopes_name_choose_it() {
        assert_eq!(chosen("/fdr"), one("folder", ""));
        assert_eq!(chosen("/dckr"), one("docker", ""));
        assert_eq!(chosen("/fle"), Chosen::Several(vec!["file", "folder"]));
    }

    #[test]
    fn what_fits_no_scope_is_an_ordinary_query() {
        for query in ["/x", "/usr/local", "/", "/ file", "file", "/files", "/fx"] {
            assert_eq!(chosen(query), Chosen::None, "{query:?}");
        }
    }
}
