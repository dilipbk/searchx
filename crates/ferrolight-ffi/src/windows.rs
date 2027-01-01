//! The open windows as the boundary shows them (ADR 0022): what a row says, what
//! their Scope says while it lists none, and where they stand in an ordinary list.

use std::sync::{Mutex, MutexGuard, PoisonError};

use ferrolight_core::{Kind, OpenWindow, OpenWindows, Picked, SearchResult, Tier, WindowPlace};

use crate::{item_row, tier_code, Row, KIND_WINDOW, TIER_NONE};

/// What the Scope says while nothing is open.
const NONE_OPEN: (&str, &str) = ("No open windows", "Open one in any app to find it here");
/// What it offers while the system keeps the titles to itself, as macOS does
/// until the person allows it.
const ASKS: (&str, &str) = (
    "Let Ferrolight list your windows",
    "macOS needs your permission to read their titles. They are never saved or sent",
);

/// The open windows, as the interface last gave them.
#[derive(Default)]
pub(crate) struct Windows {
    held: Mutex<Held>,
}

#[derive(Default)]
struct Held {
    open: OpenWindows,
    /// Whether the system does not let Ferrolight read them.
    hidden: bool,
}

impl Windows {
    fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// See [`OpenWindows::replace`].
    pub fn replace(&self, windows: Vec<OpenWindow>, current: Option<u64>) {
        let mut held = self.held();
        held.open.replace(windows, current);
        held.hidden = false;
    }

    /// Forgets every window, as the system does not let Ferrolight read them.
    pub fn hide(&self) {
        *self.held() = Held {
            hidden: true,
            ..Held::default()
        };
    }

    /// What the Scope lists for `words`.
    pub fn rows(&self, words: &str, limit: usize) -> Vec<Row> {
        let held = self.held();
        if limit == 0 {
            return Vec::new();
        }
        if held.hidden {
            return vec![said(ASKS, false)];
        }
        let found = held.open.in_scope(words).into_iter();
        let rows: Vec<Row> = found
            .take(limit)
            .map(|(window, tier)| row(window, tier))
            .collect();
        if rows.is_empty() && words.trim().is_empty() {
            return vec![said(NONE_OPEN, true)];
        }
        rows
    }

    /// The windows an ordinary Query finds, best first.
    pub fn in_ordinary_search(&self, query: &str) -> Vec<(Row, Tier)> {
        let held = self.held();
        let found = held.open.in_ordinary_search(query).into_iter();
        found
            .map(|(window, tier)| (row(window, Some(tier)), tier))
            .collect()
    }
}

fn said((name, note): (&str, &str), notice: bool) -> Row {
    Row {
        name: name.to_string(),
        note: note.to_string(),
        kind: KIND_WINDOW,
        tier: TIER_NONE,
        notice,
        ..Row::default()
    }
}

fn row(window: &OpenWindow, tier: Option<Tier>) -> Row {
    let place = match window.place {
        WindowPlace::Here => "",
        WindowPlace::Minimized => "Minimized",
        WindowPlace::OnAnotherDesktop => "On another desktop",
    };
    // One named after its app would say the same twice.
    let of = if window.title == window.app_name {
        "Open window"
    } else {
        &window.app_name
    };
    let parts = [of, place].into_iter().filter(|part| !part.is_empty());
    Row {
        name: window.title.clone(),
        locator: window.app.clone(),
        kind: KIND_WINDOW,
        tier: tier.map_or(TIER_NONE, tier_code),
        note: parts.collect::<Vec<_>>().join(" · "),
        window_id: window.id,
        ..Row::default()
    }
}

/// An Item or an open window of an ordinary list.
pub(crate) enum Among {
    Item(Box<SearchResult>),
    Window(Box<Row>),
}

impl From<Among> for Row {
    fn from(it: Among) -> Row {
        match it {
            Among::Item(result) => item_row(*result),
            Among::Window(row) => *row,
        }
    }
}

/// The best `limit` of `found`, ranked Items, with `windows`, best first, among
/// them: each after the apps, settings pages, Commands, Quicklinks and Snippets
/// that come before the files matching as well as it does, and before those files.
/// Beside a window, which matches better than Loose, no Loose Item is shown unless
/// it was picked.
pub(crate) fn among(
    found: Vec<SearchResult>,
    windows: Vec<(Row, Tier)>,
    limit: usize,
) -> Vec<Among> {
    let alone = windows.is_empty();
    let mut windows = windows.into_iter().peekable();
    let mut all = Vec::new();
    for result in found {
        let meant = result.why.picked == Some(Picked::ThisQuery)
            || result.why.by_keyword
            || result.words.is_some();
        if !alone && !meant && result.tier == Some(Tier::Loose) {
            continue;
        }
        while let Some((row, _)) =
            windows.next_if(|(_, tier)| !meant && goes_before(*tier, &result))
        {
            all.push(Among::Window(Box::new(row)));
        }
        all.push(Among::Item(Box::new(result)));
    }
    all.extend(windows.map(|(row, _)| Among::Window(Box::new(row))));
    all.truncate(limit);
    all
}

/// Whether a window matching with `tier` stands before `result`.
fn goes_before(tier: Tier, result: &SearchResult) -> bool {
    let theirs = result.tier.unwrap_or(Tier::ExactName);
    match result.kind {
        Kind::File | Kind::Folder => theirs >= tier,
        // Those that match with Initials or better lead every file, so windows too.
        _ => theirs > tier && theirs > Tier::Initials,
    }
}
