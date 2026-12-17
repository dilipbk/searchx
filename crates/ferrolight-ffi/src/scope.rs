//! Scopes: a filter written as `/name` at the start of a Query that narrows
//! what is searched. Which Scope a Query starts with is chosen here, from a
//! table of each Scope's name and aliases.
//!
//! No alias is a folder found at the root of a Mac or Linux disk (`/users`,
//! `/applications`, `/library`, `/home`): typed with what follows it, such a
//! path is searched as typed.

use ferrolight_core::FileType;

/// A Scope a Query can be narrowed to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Scope {
    /// The clipboard history: its entries instead of apps, files and folders.
    Clipboard,
    /// Apps, settings pages, files or folders, or files of one type.
    Items(ferrolight_core::Scope),
}

/// A Scope with the name and aliases it is typed as, all in lower case, and
/// what it lists, as a Suggestion of it says.
pub(crate) struct Named<S> {
    pub scope: S,
    pub name: &'static str,
    aliases: &'static [&'static str],
    pub label: &'static str,
}

impl<S> Named<S> {
    /// The Scope's name, then its aliases.
    fn spellings(&self) -> impl Iterator<Item = &'static str> + '_ {
        std::iter::once(self.name).chain(self.aliases.iter().copied())
    }
}

/// Every Scope, in the order they are offered when several fit.
pub(crate) const SCOPES: &[Named<Scope>] = &[
    Named {
        scope: Scope::Items(ferrolight_core::Scope::Apps),
        name: "app",
        aliases: &["apps"],
        label: "Apps",
    },
    Named {
        scope: Scope::Items(ferrolight_core::Scope::Files),
        name: "file",
        aliases: &["files"],
        label: "Files",
    },
    Named {
        scope: Scope::Items(ferrolight_core::Scope::Folders),
        name: "folder",
        aliases: &["folders", "dir"],
        label: "Folders",
    },
    Named {
        scope: Scope::Items(ferrolight_core::Scope::FileType(FileType::Document)),
        name: "doc",
        aliases: &["docs", "documents"],
        label: "Documents",
    },
    Named {
        scope: Scope::Items(ferrolight_core::Scope::FileType(FileType::Image)),
        name: "image",
        aliases: &["images", "photos", "pictures"],
        label: "Images",
    },
    Named {
        scope: Scope::Items(ferrolight_core::Scope::FileType(FileType::Video)),
        name: "video",
        aliases: &["videos", "movies"],
        label: "Videos",
    },
    Named {
        scope: Scope::Items(ferrolight_core::Scope::FileType(FileType::Audio)),
        name: "audio",
        aliases: &["music"],
        label: "Audio",
    },
    Named {
        scope: Scope::Items(ferrolight_core::Scope::SettingsPages),
        name: "settings",
        aliases: &["prefs"],
        label: "Settings pages",
    },
    Named {
        scope: Scope::Clipboard,
        name: "clipboard",
        aliases: &["clip", "cb"],
        label: "Clipboard history",
    },
];

/// The name and label of `scope` in [`SCOPES`].
pub(crate) fn named(scope: Scope) -> &'static Named<Scope> {
    SCOPES
        .iter()
        .find(|named| named.scope == scope)
        .expect("every Scope is in the table")
}

/// The Scope a Query starts with, if any.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Chosen<'q, S = Scope> {
    /// An ordinary Query, narrowed to no Scope.
    None,
    /// The Query is narrowed to `scope`, and `words`, what follows the first
    /// space, filter within it.
    One { scope: S, words: &'q str },
    /// What was typed fits these Scopes equally well, in the table's order:
    /// they are offered as Suggestions to pick from, before the Results of the
    /// Query as an ordinary one.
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
/// A `/` alone, with nothing but spaces around it, fits every Scope.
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
        // A slash alone offers every Scope; a slash and then words is ordinary.
        return if words.is_empty() {
            Chosen::Several(scopes.iter().map(|named| named.scope).collect())
        } else {
            Chosen::None
        };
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
    use super::{choose, choose_from, Chosen, Named, Scope, SCOPES};
    use ferrolight_core::FileType;

    /// A table with more Scopes than the app has yet, named by text, as piece 5
    /// might fill it: two that start alike, and one whose name begins another's.
    const TABLE: &[Named<&str>] = &[
        Named {
            scope: "file",
            name: "file",
            aliases: &[],
            label: "",
        },
        Named {
            scope: "folder",
            name: "folder",
            aliases: &["dir"],
            label: "",
        },
        Named {
            scope: "doc",
            name: "doc",
            aliases: &[],
            label: "",
        },
        Named {
            scope: "docker",
            name: "docker",
            aliases: &["dk"],
            label: "",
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
    fn a_slash_alone_offers_every_scope() {
        let every = Chosen::Several(vec!["file", "folder", "doc", "docker"]);
        assert_eq!(chosen("/"), every);
        assert_eq!(chosen("  /  "), every);
    }

    #[test]
    fn letters_in_order_in_only_one_scopes_name_choose_it() {
        assert_eq!(chosen("/fdr"), one("folder", ""));
        assert_eq!(chosen("/dckr"), one("docker", ""));
        assert_eq!(chosen("/fle"), Chosen::Several(vec!["file", "folder"]));
    }

    #[test]
    fn what_fits_no_scope_is_an_ordinary_query() {
        for query in ["/x", "/usr/local", "/ file", "file", "/files", "/fx"] {
            assert_eq!(chosen(query), Chosen::None, "{query:?}");
        }
    }

    fn items(scope: ferrolight_core::Scope, words: &str) -> Chosen<'_> {
        Chosen::One {
            scope: Scope::Items(scope),
            words,
        }
    }

    #[test]
    fn every_scope_of_the_app_is_chosen_by_its_name_aliases_and_beginnings() {
        use ferrolight_core::Scope as Items;
        assert_eq!(choose("/app saf"), items(Items::Apps, "saf"));
        assert_eq!(choose("/ap"), items(Items::Apps, ""));
        assert_eq!(choose("/files tax"), items(Items::Files, "tax"));
        assert_eq!(choose("/dir"), items(Items::Folders, ""));
        assert_eq!(
            choose("/documents"),
            items(Items::FileType(FileType::Document), "")
        );
        assert_eq!(
            choose("/photos beach"),
            items(Items::FileType(FileType::Image), "beach")
        );
        assert_eq!(choose("/v"), items(Items::FileType(FileType::Video), ""));
        assert_eq!(choose("/au"), items(Items::FileType(FileType::Audio), ""));
        assert_eq!(choose("/se wifi"), items(Items::SettingsPages, "wifi"));
        assert_eq!(
            choose("/c invoice"),
            Chosen::One {
                scope: Scope::Clipboard,
                words: "invoice"
            }
        );
    }

    #[test]
    fn beginnings_several_scopes_share_offer_them_all() {
        let several = |query| match choose(query) {
            Chosen::Several(scopes) => scopes
                .into_iter()
                .map(|scope| super::named(scope).name)
                .collect::<Vec<_>>(),
            other => panic!("{query:?} chose {other:?}"),
        };
        assert_eq!(several("/f"), ["file", "folder"]);
        assert_eq!(several("/a"), ["app", "audio"]);
        assert_eq!(several("/d"), ["folder", "doc"]);
        assert_eq!(several("/m"), ["video", "audio"]);
        assert_eq!(several("/p"), ["image", "settings"]);
    }

    #[test]
    fn folders_at_the_root_of_a_disk_are_searched_as_typed() {
        for query in [
            "/users",
            "/Users/me",
            "/applications",
            "/Applications/Safari.app",
            "/library",
            "/home",
            "/usr/local",
            "/etc",
            "/opt",
            "/tmp",
            "/var",
            "/private",
            "/system",
            "/volumes",
        ] {
            assert_eq!(choose(query), Chosen::None, "{query:?}");
        }
        assert!(SCOPES.len() >= 9);
    }
}
