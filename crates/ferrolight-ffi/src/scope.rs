//! Scopes: a filter that narrows what is searched, written as `/name` and a
//! space at the start of a Query. Which Scope a Query is narrowed to, and which
//! are offered while a name is still being typed, with a slash or as a plain
//! word, is decided here, from a table of each Scope's name and aliases.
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
    /// The open windows, by their titles and their apps' names.
    Windows,
    /// Apps, settings pages, Quicklinks, Snippets, files or folders, or files of
    /// one type.
    Items(ferrolight_core::Scope),
}

/// A Scope with the name and aliases it is typed as, all in lower case, and
/// what it lists, as its row says.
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

    /// What would finish `typed` as the Scope's name, or else as the first
    /// alias it begins; empty when it begins neither or is already whole.
    pub fn rest_after(&self, typed: &str) -> &'static str {
        let typed = typed.to_lowercase();
        self.spellings()
            .find_map(|spelling| spelling.strip_prefix(typed.as_str()))
            .unwrap_or_default()
    }
}

/// The fewest letters of a plain word, without a slash, that offer a Scope.
const PLAIN_LETTERS: usize = 3;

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
        scope: Scope::Items(ferrolight_core::Scope::Quicklinks),
        name: "quicklink",
        aliases: &["quicklinks", "ql"],
        label: "Quicklinks",
    },
    Named {
        scope: Scope::Items(ferrolight_core::Scope::Snippets),
        name: "snippet",
        aliases: &["snippets"],
        label: "Snippets",
    },
    Named {
        scope: Scope::Windows,
        name: "window",
        aliases: &["windows"],
        label: "Open windows",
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

/// What a Query says about Scopes.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Chosen<'q, S = Scope> {
    /// An ordinary Query: narrowed to no Scope, and none is offered.
    None,
    /// The Query is narrowed to `scope`, and `words`, what follows the first
    /// space, filter within it.
    One { scope: S, words: &'q str },
    /// The Query is not narrowed: `scopes`, in the table's order, fit what was
    /// typed and are offered as rows before its Results. Entering one keeps
    /// `words`, what follows the name.
    Offered { scopes: Vec<S>, words: &'q str },
}

/// The Scope `query` is narrowed to, or the Scopes it is offered.
///
/// A Query is narrowed to a Scope only once the person says so: after any
/// spaces it is `/`, letters and a space, and the words after that space filter
/// within the Scope. The letters choose the first Scope, ignoring case, that
/// fits at the first of these steps any does:
///
/// 1. they are exactly a Scope's name or one of its aliases;
/// 2. they begin a Scope's name or alias.
///
/// Until that space, the Scopes that fit are only offered, so nothing typed is
/// taken away. Letters that fit neither step but appear in order in a Scope's
/// name are a guess: that Scope is offered, after a space too. A `/` alone, with
/// nothing but spaces around it, offers every Scope.
///
/// A single word without a slash, of at least [`PLAIN_LETTERS`] letters, that
/// fits at either step offers the Scope too.
///
/// When nothing fits, the Query is ordinary, so a path such as `/usr/local` is
/// searched as typed.
pub(crate) fn choose(query: &str) -> Chosen<'_> {
    choose_from(SCOPES, query)
}

fn choose_from<'q, S: Copy>(scopes: &[Named<S>], query: &'q str) -> Chosen<'q, S> {
    let query = query.trim_start();
    let Some(rest) = query.strip_prefix('/') else {
        let word = query.trim_end();
        if word.chars().count() < PLAIN_LETTERS || word.contains(char::is_whitespace) {
            return Chosen::None;
        }
        return match fitting(scopes, word, &[Step::Exactly, Step::Beginning]) {
            fitting if fitting.is_empty() => Chosen::None,
            scopes => Chosen::Offered { scopes, words: "" },
        };
    };
    let (typed, words, ended) = match rest.find(char::is_whitespace) {
        Some(space) => (&rest[..space], rest[space..].trim_start(), true),
        None => (rest, "", false),
    };
    if typed.is_empty() {
        // A slash alone offers every Scope; a slash and then words is ordinary.
        return if words.is_empty() {
            Chosen::Offered {
                scopes: scopes.iter().map(|named| named.scope).collect(),
                words,
            }
        } else {
            Chosen::None
        };
    }
    let named = fitting(scopes, typed, &[Step::Exactly, Step::Beginning]);
    if ended {
        if let Some(&scope) = named.first() {
            return Chosen::One { scope, words };
        }
    }
    let offered = if named.is_empty() {
        fitting(scopes, typed, &[Step::InOrder])
    } else {
        named
    };
    if offered.is_empty() {
        return Chosen::None;
    }
    Chosen::Offered {
        scopes: offered,
        words,
    }
}

/// The `scopes` that `typed` fits, in any case, at the first of `steps` that
/// any does.
fn fitting<S: Copy>(scopes: &[Named<S>], typed: &str, steps: &[Step]) -> Vec<S> {
    let typed = typed.to_lowercase();
    steps
        .iter()
        .map(|step| -> Vec<S> {
            scopes
                .iter()
                .filter(|named| step.fits(&typed, named))
                .map(|named| named.scope)
                .collect()
        })
        .find(|fitting| !fitting.is_empty())
        .unwrap_or_default()
}

/// The ways letters typed can fit a Scope.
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

    fn offered<'q>(scopes: &[&'static str], words: &'q str) -> Chosen<'q, &'static str> {
        Chosen::Offered {
            scopes: scopes.to_vec(),
            words,
        }
    }

    #[test]
    fn an_exact_name_or_alias_wins_over_a_name_it_begins() {
        assert_eq!(chosen("/doc "), one("doc", ""));
        assert_eq!(chosen("/DIR notes"), one("folder", "notes"));
        assert_eq!(chosen("/dk "), one("docker", ""));
        assert_eq!(chosen("/doc"), offered(&["doc"], ""));
    }

    #[test]
    fn a_scope_is_only_offered_until_a_space_ends_its_name() {
        assert_eq!(chosen("/fi"), offered(&["file"], ""));
        assert_eq!(chosen("/fi "), one("file", ""));
        assert_eq!(chosen("/fo taxes"), one("folder", "taxes"));
        assert_eq!(chosen("/dock"), offered(&["docker"], ""));
    }

    #[test]
    fn a_beginning_several_scopes_share_offers_them_and_a_space_takes_the_first() {
        assert_eq!(chosen("/f"), offered(&["file", "folder"], ""));
        assert_eq!(chosen("/d"), offered(&["folder", "doc", "docker"], ""));
        assert_eq!(chosen("/f taxes"), one("file", "taxes"));
    }

    #[test]
    fn a_slash_alone_offers_every_scope() {
        let every = offered(&["file", "folder", "doc", "docker"], "");
        assert_eq!(chosen("/"), every);
        assert_eq!(chosen("  /  "), every);
    }

    #[test]
    fn letters_only_in_order_in_a_name_are_a_guess_offered_and_never_applied() {
        assert_eq!(chosen("/fdr"), offered(&["folder"], ""));
        assert_eq!(chosen("/fdr taxes"), offered(&["folder"], "taxes"));
        assert_eq!(chosen("/fle"), offered(&["file", "folder"], ""));
        assert_eq!(chosen("fdr"), Chosen::None);
    }

    #[test]
    fn a_plain_word_of_three_letters_that_begins_a_name_or_alias_offers_the_scope() {
        assert_eq!(chosen("fol"), offered(&["folder"], ""));
        assert_eq!(chosen(" FOLDER "), offered(&["folder"], ""));
        assert_eq!(chosen("dir"), offered(&["folder"], ""));
        assert_eq!(chosen("doc"), offered(&["doc"], ""));
        for query in ["", "fo", "dk", "folders", "folder taxes", "my folder"] {
            assert_eq!(chosen(query), Chosen::None, "{query:?}");
        }
    }

    #[test]
    fn what_fits_no_scope_is_an_ordinary_query() {
        for query in ["/x", "/usr/local", "/ file", "/files", "/fx"] {
            assert_eq!(chosen(query), Chosen::None, "{query:?}");
        }
    }

    #[test]
    fn a_name_is_finished_from_what_was_typed() {
        let clipboard = super::named(Scope::Clipboard);
        assert_eq!(clipboard.rest_after("cli"), "pboard");
        assert_eq!(clipboard.rest_after("CLIP"), "board");
        assert_eq!(clipboard.rest_after("clipboard"), "");
        assert_eq!(clipboard.rest_after("cb"), "");
        let images = super::named(Scope::Items(ferrolight_core::Scope::FileType(
            FileType::Image,
        )));
        assert_eq!(images.rest_after("pho"), "tos");
        assert_eq!(images.rest_after("imge"), "");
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
        assert_eq!(choose("/ap "), items(Items::Apps, ""));
        assert_eq!(choose("/files tax"), items(Items::Files, "tax"));
        assert_eq!(choose("/dir "), items(Items::Folders, ""));
        assert_eq!(
            choose("/documents "),
            items(Items::FileType(FileType::Document), "")
        );
        assert_eq!(
            choose("/photos beach"),
            items(Items::FileType(FileType::Image), "beach")
        );
        assert_eq!(choose("/v "), items(Items::FileType(FileType::Video), ""));
        assert_eq!(choose("/au "), items(Items::FileType(FileType::Audio), ""));
        assert_eq!(choose("/se wifi"), items(Items::SettingsPages, "wifi"));
        assert_eq!(choose("/ql g"), items(Items::Quicklinks, "g"));
        assert_eq!(choose("/q "), items(Items::Quicklinks, ""));
        assert_eq!(
            choose("/c invoice"),
            Chosen::One {
                scope: Scope::Clipboard,
                words: "invoice"
            }
        );
    }

    #[test]
    fn what_was_typed_offers_the_scopes_of_the_app_it_begins() {
        let offered = |query| match choose(query) {
            Chosen::Offered { scopes, .. } => scopes
                .into_iter()
                .map(|scope| super::named(scope).name)
                .collect::<Vec<_>>(),
            other => panic!("{query:?} chose {other:?}"),
        };
        assert_eq!(offered("/f"), ["file", "folder"]);
        assert_eq!(offered("/a"), ["app", "audio"]);
        assert_eq!(offered("/d"), ["folder", "doc"]);
        assert_eq!(offered("/m"), ["video", "audio"]);
        assert_eq!(offered("/p"), ["image", "settings"]);
        assert_eq!(offered("/ca"), ["clipboard"]);
        assert_eq!(offered("cli"), ["clipboard"]);
        assert_eq!(offered("clip"), ["clipboard"]);
        assert_eq!(offered("photos"), ["image"]);
        assert_eq!(offered("mus"), ["audio"]);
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
        assert!(SCOPES.len() >= 10);
    }
}
