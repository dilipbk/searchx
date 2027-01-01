//! The open windows (ADR 0022): found by their title, or within their Scope by
//! their app's name too, and listed by how recently each was used. They are held
//! apart from the Items the index keeps, as they come and go: nothing about one
//! is learned, and its title is forgotten once it is closed.

use crate::names::{Names, APP};
use crate::query::FoldedQuery;
use crate::{tier_of, Tier};

/// The most windows an ordinary Query finds.
const IN_ORDINARY_SEARCH: usize = 3;

/// What one is called that has neither a title nor an app with a name.
const UNTITLED: &str = "Untitled window";

/// A window an app has open.
#[derive(Clone, PartialEq, Eq)]
pub struct OpenWindow {
    /// What the interface knows it by while it is open.
    pub id: u64,
    /// Its title, as its app gives it until [`OpenWindows`] holds it.
    pub title: String,
    /// Its app's name, as a person sees it.
    pub app_name: String,
    /// Where the interface finds its app, as an app's Item has it.
    pub app: String,
    pub place: WindowPlace,
}

/// Where a window is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowPlace {
    /// On the desktop in sight.
    Here,
    Minimized,
    OnAnotherDesktop,
}

/// The windows that are open, the most recently used first.
#[derive(Default)]
pub struct OpenWindows {
    windows: Vec<OpenWindow>,
    /// The id of the one the person is in, if they are in any.
    current: Option<u64>,
    /// Each window's title, as it is matched.
    titles: Names,
    /// Each window's title and then its app's name.
    with_apps: Names,
    /// Each window's app's name.
    apps: Names,
}

impl OpenWindows {
    /// Takes `windows`, front to back as the system has them, in place of those
    /// held, with `current` the one the person is in. That order is by use for the
    /// windows in sight, and `across_desktops` for those on the other desktops too.
    /// Of the rest the system does not say when each was last used, so those held
    /// before keep their places among the others.
    pub fn replace(
        &mut self,
        windows: Vec<OpenWindow>,
        current: Option<u64>,
        across_desktops: bool,
    ) {
        let before: Vec<u64> = self.windows.iter().map(|window| window.id).collect();
        *self = OpenWindows {
            windows: by_use(windows, &before, current, across_desktops),
            current,
            ..OpenWindows::default()
        };
        for window in &mut self.windows {
            window.app_name = on_one_line(&window.app_name);
            let title = shown_title(&window.title, &window.app_name);
            // One without a title is found by its app alone.
            self.titles.push(&title, 0, APP);
            self.apps.push(&window.app_name, 0, APP);
            let with_app = format!("{title} {}", window.app_name);
            self.with_apps.push(&with_app, 0, APP);
            window.title = if !title.is_empty() {
                title
            } else if !window.app_name.is_empty() {
                window.app_name.clone()
            } else {
                UNTITLED.to_string()
            };
        }
    }

    /// The window known by `id`, if it is open.
    pub fn get(&self, id: u64) -> Option<&OpenWindow> {
        self.windows.iter().find(|window| window.id == id)
    }

    /// The best few windows whose title `query` matches better than Loose, for
    /// an ordinary Query: a better Tier first, then the most recently used. Never
    /// the one the person is in, as they are there already.
    pub fn in_ordinary_search(&self, query: &str) -> Vec<(&OpenWindow, Tier)> {
        let Some(query) = FoldedQuery::new(query) else {
            return Vec::new();
        };
        let mut found = self.matching(|entry| {
            tier_of(&self.titles, entry, &query).filter(|tier| *tier < Tier::Loose)
        });
        found.retain(|(window, _)| Some(window.id) != self.current);
        found.truncate(IN_ORDINARY_SEARCH);
        found
    }

    /// The windows whose title and app's name `words` match, best first, and
    /// Loose ones only when nothing matches better. With no words, every window:
    /// the most recently used first and the one the person is in last, so that
    /// the first is the one they were in before.
    pub fn in_scope(&self, words: &str) -> Vec<(&OpenWindow, Option<Tier>)> {
        let Some(query) = FoldedQuery::new(words) else {
            let (current, mut others): (Vec<_>, Vec<_>) = self
                .windows
                .iter()
                .map(|window| (window, None))
                .partition(|(window, _)| Some(window.id) == self.current);
            others.extend(current);
            return others;
        };
        let mut found = self.matching(|entry| {
            [&self.titles, &self.apps, &self.with_apps]
                .into_iter()
                .filter_map(|names| tier_of(names, entry, &query))
                .min()
        });
        if found.first().is_some_and(|(_, tier)| *tier < Tier::Loose) {
            found.retain(|(_, tier)| *tier < Tier::Loose);
        }
        let found = found.into_iter();
        found.map(|(window, tier)| (window, Some(tier))).collect()
    }

    /// The windows `tier` gives a Tier, a better one first, then the most
    /// recently used; the one the person is in after the others of its Tier.
    fn matching(&self, tier: impl Fn(usize) -> Option<Tier>) -> Vec<(&OpenWindow, Tier)> {
        let entries = self.windows.iter().enumerate();
        let mut found: Vec<(&OpenWindow, Tier)> = entries
            .filter_map(|(entry, window)| Some((window, tier(entry)?)))
            .collect();
        found.sort_by_key(|(window, tier)| (*tier, Some(window.id) == self.current));
        found
    }
}

/// `windows` by how recently each was used: the `current` one, then the others as
/// `before` had them, but those in sight, and those on other desktops if the system
/// orders `across_desktops`, among themselves as the system has them. Any other that
/// was not held before comes last.
fn by_use(
    windows: Vec<OpenWindow>,
    before: &[u64],
    current: Option<u64>,
    across_desktops: bool,
) -> Vec<OpenWindow> {
    let is_ordered = |window: &OpenWindow| match window.place {
        WindowPlace::Here => true,
        WindowPlace::OnAnotherDesktop => across_desktops,
        WindowPlace::Minimized => false,
    };
    let rank = |window: &OpenWindow| before.iter().position(|id| *id == window.id);
    let mut by_system = Vec::new();
    let mut held = Vec::new();
    let mut unseen = Vec::new();
    for window in windows {
        match rank(&window) {
            _ if is_ordered(&window) => by_system.push(window),
            Some(rank) => held.push((rank, window)),
            None => unseen.push(window),
        }
    }
    // The places those had, which they now take front to back; any that
    // were not held before are the newest.
    let mut places: Vec<Option<usize>> = by_system.iter().map(rank).collect();
    places.sort_unstable();
    let mut ordered: Vec<(Option<usize>, OpenWindow)> = places.into_iter().zip(by_system).collect();
    let held = held.into_iter();
    ordered.extend(held.map(|(rank, window)| (Some(rank), window)));
    ordered.sort_by_key(|(rank, _)| *rank);
    let mut windows: Vec<OpenWindow> = ordered.into_iter().map(|(_, window)| window).collect();
    windows.extend(unseen);
    windows.sort_by_key(|window| Some(window.id) != current);
    windows
}

/// `text` on one line, without the characters no one sees that some apps put in it.
fn on_one_line(text: &str) -> String {
    let text: String = text.chars().filter(|c| !is_unseen(*c)).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// `title` as a row shows it: on one line, and without the app's own name at its
/// end, as the row says that under it.
fn shown_title(title: &str, app_name: &str) -> String {
    let title = on_one_line(title);
    let without = || {
        let rest = title.strip_suffix(app_name)?;
        let rest = rest.strip_suffix(' ')?;
        let rest = rest.strip_suffix(['-', '–', '—', '|', '·'])?;
        rest.strip_suffix(' ')
    };
    match without() {
        Some(rest) if !app_name.is_empty() && !rest.is_empty() => rest.to_string(),
        _ => title,
    }
}

/// Whether `c` takes no room on screen: a zero-width space, as Microsoft Edge has
/// in its name, or a mark of the direction of text.
fn is_unseen(c: char) -> bool {
    matches!(c, '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{2069}' | '\u{FEFF}')
}
