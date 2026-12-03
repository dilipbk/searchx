//! What Ferrolight learns from what a person chooses: Picks, Frecency and
//! Affinity (see `CONTEXT.md`), kept on the device in one plain-text file.
//!
//! # Scores that fade
//!
//! An Item's Frecency, and the weight of each Pick, grow by one with each use
//! and halve every [`HALF_LIFE`] without one. Each is stored as the moment,
//! counted in half-lives since 1970, at which it will have faded to 1: a score
//! `s` at moment `t` is stored as `t / HALF_LIFE + log2(s)`. Two scores stored
//! this way compare the same at any moment, so nothing is rewritten as time
//! passes (Firefox keeps its Frecency the same way).
//!
//! # Finding remembered Items
//!
//! An Item is remembered by its Kind and locator, as the interface handed it
//! over. Before each search every remembered Item is looked for in the index:
//! an entry found before is kept while its index is the same and the entry is
//! alive, and a locator not found is looked for again only once the apps or
//! the files have changed. A file saved by replacing it, as many editors do,
//! is found again at the same path with its learning.
//!
//! # The file
//!
//! `learned.txt` in the data directory: a first line `Ferrolight learned
//! ranking 1`, then a line per remembered Item, then a line per Pick, then a
//! last line `end`. Fields are separated by tabs:
//!
//! - `item`, the Item's Kind (`app`, `file` or `folder`), its Frecency, its
//!   locator;
//! - `pick`, the number of the Item it picks (its line among the Item lines,
//!   counting from 0), when it was last chosen in seconds since 1970, its
//!   weight, the folded Query.
//!
//! A backslash, tab, line feed or carriage return in text is written `\\`,
//! `\t`, `\n` or `\r`. The file is written beside its final name and renamed
//! over it, so it is always one whole version or the other; it is not flushed
//! to the disk first, so choosing a Result never waits on the disk, and a file
//! that does not read back whole after a crash is ignored, as if nothing had
//! been learned.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::files::{seconds, Epoch};
use crate::names::{Names, DEAD, HIDDEN, ROOT};
use crate::query::FoldedQuery;
use crate::top::Candidate;
use crate::{tier_of, Index, Kind, Tier};

/// The file's name in the data directory.
const FILE_NAME: &str = "learned.txt";
const TEMPORARY_NAME: &str = "learned.txt.tmp";
/// The file's first line: what it is, and the version of its format.
const FIRST_LINE: &str = "Ferrolight learned ranking 1";
/// The file's last line, so a file cut short is never taken for a whole one.
const LAST_LINE: &str = "end";

/// The most Items remembered; past it, the least used are forgotten.
const MAX_ITEMS: usize = 1000;
/// The most Picks remembered; past it, the ones chosen longest ago are forgotten.
const MAX_PICKS: usize = 1000;
/// Frecency, and the weight of a Pick, halve every 30 days without use.
const HALF_LIFE: f64 = 30.0 * 86_400.0;
/// An Item whose Frecency has faded below this is forgotten, with its Picks:
/// about 100 days after a single use.
const FORGOTTEN_BELOW: f64 = 0.1;
/// Affinity starts with apps this far ahead: files and folders come first once
/// the weight of their Picks is more than this above the weight of the apps'.
const APPS_HEAD_START: f64 = 2.0;

/// `seconds` since 1970, in half-lives.
fn half_lives(seconds: i64) -> f64 {
    seconds as f64 / HALF_LIFE
}

/// A fading score stored as `level` (or none yet), after one more use at `now`,
/// in half-lives since 1970.
fn used(level: Option<f64>, now: f64) -> f64 {
    match level {
        None => now,
        Some(level) => now + ((level - now).exp2() + 1.0).log2(),
    }
}

/// What a fading score stored as `level` is worth at `now`.
fn worth(level: f64, now: f64) -> f64 {
    (level - now).exp2()
}

/// Where a remembered Item was last looked for, and what was found.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Found {
    /// Not looked for yet.
    Unknown,
    /// The app at this entry of the apps as numbered in `epoch`.
    App { epoch: u64, entry: u32 },
    /// Not among the apps after their `changes`th change.
    MissingApp { changes: u64 },
    /// The file or folder at this entry of the file index of `epoch`.
    File { epoch: Epoch, entry: u32 },
    /// Not in the file index of `epoch` after its `changes`th change.
    MissingFile { epoch: Epoch, changes: u64 },
}

/// An Item something was learned about.
#[derive(Debug, Clone)]
struct Remembered {
    kind: Kind,
    locator: String,
    /// Its Frecency, as a fading score.
    level: f64,
    found: Found,
}

/// A Pick: an Item chosen for a Query.
#[derive(Debug, Clone)]
struct Pick {
    /// The folded Query.
    query: String,
    /// The Item's place in [`Memory::items`].
    item: usize,
    /// When it was last chosen for this Query, in seconds since 1970.
    at: i64,
    /// How often and how recently it was chosen, as a fading score; Affinity
    /// is weighed from it.
    level: f64,
}

/// Everything learned, and the data directory it is kept in.
#[derive(Debug, Default)]
pub(crate) struct Memory {
    items: Vec<Remembered>,
    /// In the order they were last chosen, the most recent last.
    picks: Vec<Pick>,
    directory: Option<PathBuf>,
}

/// What is learned about an Item that matches a Query.
#[derive(Debug, Clone)]
pub(crate) struct Learning {
    /// Set when the Item was chosen for this very Query: when it was last
    /// chosen for it, then the Pick's place in the order Picks were made, so a
    /// later Pick wins a tie.
    pub exact: Option<(i64, usize)>,
    /// The strongest Pick of the Item for a shorter Query this one starts with.
    pub inherited: Option<Inherited>,
    /// Its Frecency, as a fading score.
    pub frecency: f64,
}

/// A Pick for a shorter Query that the Query typed starts with.
#[derive(Debug, Clone)]
pub(crate) struct Inherited {
    /// The shorter Query, folded.
    pub query: String,
    at: i64,
    order: usize,
}

impl Inherited {
    /// The longest shorter Query counts most, then the most recent Pick.
    pub fn strength(&self) -> (usize, i64, usize) {
        (self.query.len(), self.at, self.order)
    }
}

impl Memory {
    /// What was learned and kept in `directory`, keeping what is learned from
    /// now on there too. A file that is missing or does not read back whole
    /// counts as nothing learned. What has faded away by now is forgotten.
    pub fn open(directory: &Path) -> Memory {
        let (items, picks) = load(&directory.join(FILE_NAME)).unwrap_or_default();
        let mut memory = Memory {
            items,
            picks,
            directory: Some(directory.to_path_buf()),
        };
        memory.prune(seconds(SystemTime::now()));
        memory
    }

    /// Records that the Item of `kind` at `locator` was chosen at `at` (seconds
    /// since 1970) for the folded `query`: it counts toward the Item's
    /// Frecency, and is a Pick unless `query` is empty. Then forgets what has
    /// faded or is past the bounds, and saves.
    ///
    /// # Errors
    ///
    /// If what is learned could not be saved; it is still used until the core
    /// is dropped.
    pub fn record(&mut self, query: String, kind: Kind, locator: &str, at: i64) -> io::Result<()> {
        let now = half_lives(at);
        let item = match self.find(kind, locator) {
            Some(item) => {
                let remembered = &mut self.items[item];
                remembered.level = used(Some(remembered.level), now);
                item
            }
            None => {
                self.items.push(Remembered {
                    kind,
                    locator: locator.to_string(),
                    level: now,
                    found: Found::Unknown,
                });
                self.items.len() - 1
            }
        };
        if !query.is_empty() {
            let pick = match self
                .picks
                .iter()
                .position(|pick| pick.item == item && pick.query == query)
            {
                Some(kept) => {
                    let mut pick = self.picks.remove(kept);
                    pick.at = pick.at.max(at);
                    pick.level = used(Some(pick.level), now);
                    pick
                }
                None => Pick {
                    query,
                    item,
                    at,
                    level: now,
                },
            };
            self.picks.push(pick);
        }
        self.prune(at);
        self.save()
    }

    /// Forgets the Pick of the Item of `kind` at `locator` for the folded
    /// `query`, and saves; returns whether there was one. The Item's Frecency
    /// stays.
    ///
    /// # Errors
    ///
    /// If what is learned could not be saved; the Pick stays forgotten until
    /// the core is dropped.
    pub fn forget_pick(&mut self, query: &str, kind: Kind, locator: &str) -> io::Result<bool> {
        let Some(item) = self.find(kind, locator) else {
            return Ok(false);
        };
        let Some(pick) = self
            .picks
            .iter()
            .position(|pick| pick.item == item && pick.query == query)
        else {
            return Ok(false);
        };
        self.picks.remove(pick);
        self.save()?;
        Ok(true)
    }

    /// Forgets the Item of `kind` at `locator`, its Frecency and every Pick of
    /// it, and saves; returns whether it was remembered.
    ///
    /// # Errors
    ///
    /// If what is learned could not be saved; the Item stays forgotten until
    /// the core is dropped.
    pub fn forget_item(&mut self, kind: Kind, locator: &str) -> io::Result<bool> {
        let Some(item) = self.find(kind, locator) else {
            return Ok(false);
        };
        self.items.remove(item);
        self.picks.retain_mut(|pick| match pick.item.cmp(&item) {
            std::cmp::Ordering::Less => true,
            std::cmp::Ordering::Equal => false,
            std::cmp::Ordering::Greater => {
                pick.item -= 1;
                true
            }
        });
        self.save()?;
        Ok(true)
    }

    /// Forgets everything learned, and saves.
    ///
    /// # Errors
    ///
    /// If the file could not be written; everything stays forgotten until the
    /// core is dropped.
    pub fn forget_all(&mut self) -> io::Result<()> {
        self.items.clear();
        self.picks.clear();
        self.save()
    }

    /// Whether Affinity puts files and folders before apps at `now` (seconds
    /// since 1970): whether the weight of the Picks of files and folders is
    /// more than [`APPS_HEAD_START`] above the weight of the Picks of apps.
    pub fn files_first(&self, now: i64) -> bool {
        let now = half_lives(now);
        let (mut apps, mut files) = (0.0, 0.0);
        for pick in &self.picks {
            let weight = worth(pick.level, now);
            if matches!(self.items[pick.item].kind, Kind::File | Kind::Folder) {
                files += weight;
            } else {
                apps += weight;
            }
        }
        files > apps + APPS_HEAD_START
    }

    /// Every remembered Item in `index` that matches `query`, as a candidate,
    /// with what is learned about it for that Query.
    pub fn matching(&mut self, index: &Index, query: &FoldedQuery) -> Vec<(Candidate, Learning)> {
        self.look_for_items(index);
        let mut exact: Vec<Option<(i64, usize)>> = vec![None; self.items.len()];
        let mut inherited: Vec<Option<Inherited>> = vec![None; self.items.len()];
        for (order, pick) in self.picks.iter().enumerate() {
            if pick.query == query.text {
                exact[pick.item] = exact[pick.item].max(Some((pick.at, order)));
            } else if query.text.starts_with(&pick.query) {
                let candidate = Inherited {
                    query: pick.query.clone(),
                    at: pick.at,
                    order,
                };
                let best = &mut inherited[pick.item];
                if best
                    .as_ref()
                    .is_none_or(|best| best.strength() < candidate.strength())
                {
                    *best = Some(candidate);
                }
            }
        }
        let mut matching = Vec::new();
        for (item, remembered) in self.items.iter().enumerate() {
            let Some((names, entry)) = remembered.entry_in(index) else {
                continue;
            };
            let Some(tier) = tier_of(names, entry, query) else {
                continue;
            };
            matching.push((
                candidate(names, entry, tier),
                Learning {
                    exact: exact[item],
                    inherited: inherited[item].take(),
                    frecency: remembered.level,
                },
            ));
        }
        matching
    }

    /// Every remembered Item in `index` that is shown with nothing typed (any
    /// but those whose name starts with a dot), as a candidate, with its
    /// Frecency.
    pub fn frequent(&mut self, index: &Index) -> Vec<(Candidate, f64)> {
        self.look_for_items(index);
        self.items
            .iter()
            .filter_map(|remembered| {
                let (names, entry) = remembered.entry_in(index)?;
                if names.flags[entry] & (HIDDEN | DEAD | ROOT) != 0 {
                    return None;
                }
                // The Tier is not used: nothing was typed to match.
                Some((candidate(names, entry, Tier::ExactName), remembered.level))
            })
            .collect()
    }

    /// The place of the Item of `kind` at `locator` in [`Memory::items`].
    fn find(&self, kind: Kind, locator: &str) -> Option<usize> {
        self.items
            .iter()
            .position(|item| item.kind == kind && item.locator == locator)
    }

    /// Looks for every remembered Item in `index`, unless where it was found
    /// before, or that it was not, still holds.
    fn look_for_items(&mut self, index: &Index) {
        // Built only if an app has to be looked for: apps are listed again now
        // and then, and every app remembered is looked for then.
        let mut apps: Option<HashMap<&str, u32>> = None;
        for item in &mut self.items {
            item.found = match item.kind {
                // Settings pages are kept among the apps.
                Kind::App | Kind::SettingsPage => match item.found {
                    Found::App { epoch, .. } if epoch == index.apps_epoch => item.found,
                    Found::MissingApp { changes } if changes == index.apps_changes => item.found,
                    _ => {
                        let apps = apps.get_or_insert_with(|| {
                            index
                                .app_locators
                                .iter()
                                .enumerate()
                                .map(|(entry, locator)| (locator.as_str(), entry as u32))
                                .collect()
                        });
                        match apps.get(item.locator.as_str()) {
                            Some(&entry) if index.app_kind(entry as usize) == item.kind => {
                                Found::App {
                                    epoch: index.apps_epoch,
                                    entry,
                                }
                            }
                            _ => Found::MissingApp {
                                changes: index.apps_changes,
                            },
                        }
                    }
                },
                Kind::File | Kind::Folder => {
                    let files = &index.files;
                    match item.found {
                        Found::File { epoch, entry }
                            if epoch == files.epoch() && !files.is_dead(entry) =>
                        {
                            item.found
                        }
                        Found::MissingFile { epoch, changes }
                            if epoch == files.epoch() && changes == files.changes() =>
                        {
                            item.found
                        }
                        _ => match files.find(Path::new(&item.locator)) {
                            Some((entry, true))
                                if !files.is_root(entry)
                                    && files.kind(entry).kind() == item.kind =>
                            {
                                Found::File {
                                    epoch: files.epoch(),
                                    entry,
                                }
                            }
                            _ => Found::MissingFile {
                                epoch: files.epoch(),
                                changes: files.changes(),
                            },
                        },
                    }
                }
            };
        }
    }

    /// Forgets the Items whose Frecency has faded away by `at` (seconds since
    /// 1970), with their Picks; then the least used Items past [`MAX_ITEMS`],
    /// with their Picks; then the Picks chosen longest ago past [`MAX_PICKS`].
    fn prune(&mut self, at: i64) {
        let floor = half_lives(at) + FORGOTTEN_BELOW.log2();
        let mut keep: Vec<bool> = self.items.iter().map(|item| item.level >= floor).collect();
        let kept = keep.iter().filter(|&&keep| keep).count();
        if kept > MAX_ITEMS {
            let mut least_used: Vec<usize> = (0..self.items.len()).filter(|&i| keep[i]).collect();
            least_used.sort_by(|&a, &b| {
                self.items[a]
                    .level
                    .total_cmp(&self.items[b].level)
                    .then(a.cmp(&b))
            });
            for &item in &least_used[..kept - MAX_ITEMS] {
                keep[item] = false;
            }
        }
        if keep.iter().any(|&keep| !keep) {
            let mut renumbered = vec![usize::MAX; self.items.len()];
            let mut next = 0;
            for (item, &keep) in keep.iter().enumerate() {
                if keep {
                    renumbered[item] = next;
                    next += 1;
                }
            }
            let mut item = 0;
            self.items.retain(|_| {
                item += 1;
                keep[item - 1]
            });
            self.picks.retain_mut(|pick| {
                pick.item = renumbered[pick.item];
                pick.item != usize::MAX
            });
        }
        if self.picks.len() > MAX_PICKS {
            let mut oldest: Vec<usize> = (0..self.picks.len()).collect();
            oldest.sort_by_key(|&pick| (self.picks[pick].at, pick));
            let mut keep = vec![true; self.picks.len()];
            for &pick in &oldest[..self.picks.len() - MAX_PICKS] {
                keep[pick] = false;
            }
            let mut pick = 0;
            self.picks.retain(|_| {
                pick += 1;
                keep[pick - 1]
            });
        }
    }

    /// Writes everything learned to the data directory, if there is one.
    fn save(&self) -> io::Result<()> {
        let Some(directory) = &self.directory else {
            return Ok(());
        };
        let mut text = String::from(FIRST_LINE);
        text.push('\n');
        for item in &self.items {
            let _ = write!(text, "item\t{}\t{}\t", kind_name(item.kind), item.level);
            escape(&item.locator, &mut text);
            text.push('\n');
        }
        for pick in &self.picks {
            let _ = write!(text, "pick\t{}\t{}\t{}\t", pick.item, pick.at, pick.level);
            escape(&pick.query, &mut text);
            text.push('\n');
        }
        text.push_str(LAST_LINE);
        text.push('\n');
        fs::create_dir_all(directory)?;
        let temporary = directory.join(TEMPORARY_NAME);
        fs::write(&temporary, text)?;
        fs::rename(&temporary, directory.join(FILE_NAME))
    }
}

impl Remembered {
    /// The store and entry the Item was found at by the last
    /// [`Memory::look_for_items`] over `index`, if it was.
    fn entry_in<'a>(&self, index: &'a Index) -> Option<(&'a Names, usize)> {
        match self.found {
            Found::App { entry, .. } => Some((&index.apps, entry as usize)),
            Found::File { entry, .. } => Some((&index.files.names, entry as usize)),
            _ => None,
        }
    }
}

fn candidate(names: &Names, entry: usize, tier: Tier) -> Candidate {
    Candidate {
        tier,
        key: names.keys[entry],
        length: names.lengths[entry],
        index: entry as u32,
    }
}

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::App => "app",
        Kind::File => "file",
        Kind::Folder => "folder",
        Kind::SettingsPage => "settings",
    }
}

fn kind_named(name: &str) -> Option<Kind> {
    match name {
        "app" => Some(Kind::App),
        "file" => Some(Kind::File),
        "folder" => Some(Kind::Folder),
        "settings" => Some(Kind::SettingsPage),
        _ => None,
    }
}

/// The Items and Picks saved at `path`, if the file reads back whole.
fn load(path: &Path) -> Option<(Vec<Remembered>, Vec<Pick>)> {
    let text = fs::read_to_string(path).ok()?;
    let mut lines = text.strip_suffix('\n')?.split('\n');
    if lines.next()? != FIRST_LINE {
        return None;
    }
    let mut items = Vec::new();
    let mut picks = Vec::new();
    let mut ended = false;
    for line in lines {
        if ended {
            return None;
        }
        let fields: Vec<&str> = line.split('\t').collect();
        match fields.as_slice() {
            ["item", kind, level, locator] if picks.is_empty() => items.push(Remembered {
                kind: kind_named(kind)?,
                level: finite(level)?,
                locator: unescape(locator)?,
                found: Found::Unknown,
            }),
            ["pick", item, at, level, query] => {
                let item: usize = item.parse().ok()?;
                if item >= items.len() {
                    return None;
                }
                picks.push(Pick {
                    item,
                    at: at.parse().ok()?,
                    level: finite(level)?,
                    query: unescape(query)?,
                });
            }
            [LAST_LINE] => ended = true,
            _ => return None,
        }
    }
    ended.then_some((items, picks))
}

fn finite(text: &str) -> Option<f64> {
    text.parse::<f64>().ok().filter(|value| value.is_finite())
}

/// Appends `text` to `out`, writing a backslash, tab, line feed or carriage
/// return as an escape.
fn escape(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
}

/// The text `escape` wrote as `escaped`; `None` for an escape it never writes.
fn unescape(escaped: &str) -> Option<String> {
    let mut text = String::with_capacity(escaped.len());
    let mut chars = escaped.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            text.push(c);
            continue;
        }
        text.push(match chars.next()? {
            '\\' => '\\',
            't' => '\t',
            'n' => '\n',
            'r' => '\r',
            _ => return None,
        });
    }
    Some(text)
}
