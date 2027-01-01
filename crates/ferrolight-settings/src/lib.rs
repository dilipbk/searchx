//! Ferrolight's settings: one plain-text TOML file, `settings.toml`, in the
//! app's data folder, that a person can read, edit in any text editor and copy
//! to another machine (ADR 0005).
//!
//! Changing a setting changes only its value in the file, so comments, blank
//! lines, the order of settings and lines Ferrolight does not know are kept. A
//! value Ferrolight cannot use falls back to its default and is reported as a
//! [`Problem`]; a file that is not TOML at all is never written over.
//!
//! Terms such as Query and Scope are defined in `CONTEXT.md` at the
//! repository root.

#![forbid(unsafe_code)]

mod entries;
mod hotkey;
mod items;
mod keys;
mod move_offer;
mod quicklinks;
mod setup;
mod snippets;
mod taken;
mod template;

use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use toml_edit::{Document, DocumentMut};

use crate::taken::Taken;

pub use crate::items::ItemKeys;
pub use crate::keys::KEYS;
pub use crate::move_offer::{decline_move_offer, move_offer_due};
pub use crate::quicklinks::Quicklink;
pub use crate::setup::{finish_setup, setup_due};
pub use crate::snippets::{Filling, Snippet};

/// The settings file's name in the data folder.
const FILE_NAME: &str = "settings.toml";
/// The name a new version is written under before it replaces the file.
const TEMPORARY_NAME: &str = "settings.toml.tmp";
/// The name the file is kept under when it is reset.
const OLD_NAME: &str = "settings.toml.old";

/// The value of every setting, each its default unless the file sets it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settings {
    /// `general.hotkey`: the keys that show and hide Ferrolight, written one
    /// way, such as `Option+Space` on macOS and `Alt+Space` elsewhere.
    pub hotkey: String,
    /// `general.theme`: light, dark, or as the operating system is set.
    pub theme: Theme,
    /// `general.start_at_login`: whether Ferrolight starts when the person logs in.
    pub start_at_login: bool,
    /// `general.show_preview`: whether the Preview is shown beside the Results.
    pub show_preview: bool,
    /// `files.indexed_folders`: the folders whose files and folders are found
    /// by name, each `~`, starting with `~/`, or a full path.
    pub indexed_folders: Vec<String>,
    /// `files.built_in_drives`: whether the computer's built-in drives are
    /// indexed too, while [`indexed_folders`](Self::indexed_folders) has `~`.
    pub built_in_drives: bool,
    /// `files.excluded_folders`: folders inside those left out, with
    /// everything in them.
    pub excluded_folders: Vec<String>,
    /// `clipboard.keep_history`: whether a clipboard history is kept; `None`
    /// until the person has been asked.
    pub keep_clipboard_history: Option<bool>,
    /// `clipboard.keep_days`: how many days an unpinned clipboard entry is
    /// kept after it was last copied, from 1 to 365.
    pub clipboard_keep_days: u32,
    /// `clipboard.hotkey`: the keys that show the clipboard history at once,
    /// written as `hotkey` is; empty for none.
    pub clipboard_hotkey: String,
    /// `windows.show_in_search`: whether an ordinary Query finds open windows;
    /// their Scope always does.
    pub show_windows_in_search: bool,
    /// `windows.hotkey`: the keys that show the open windows at once, written
    /// as `hotkey` is; empty for none.
    pub windows_hotkey: String,
    /// `web.search_engine`: the search engine the "search the web for" row uses.
    pub search_engine: SearchEngine,
    /// `web.quicklinks`: the Quicklinks, in the file's order; the ones that
    /// come with Ferrolight while the file lists none.
    /// [`SettingsFile::change_quicklink`] changes them, not `set`.
    pub quicklinks: Vec<Quicklink>,
    /// `items`: the Items other than Quicklinks and Snippets with a Keyword or
    /// a hotkey, in the file's order. [`SettingsFile::change_item`] changes them, not `set`.
    pub items: Vec<ItemKeys>,
    /// `snippets`: the Snippets, in the file's order.
    /// [`SettingsFile::change_snippet`] changes them, not `set`.
    pub snippets: Vec<Snippet>,
    /// `privacy.download_exchange_rates`: whether public exchange rates are
    /// downloaded once a day, the only time Ferrolight connects to the internet
    /// without being asked to.
    pub download_exchange_rates: bool,
}

impl Default for Settings {
    /// What Ferrolight does without a settings file.
    fn default() -> Self {
        Settings {
            hotkey: hotkey::default_hotkey(),
            theme: Theme::System,
            start_at_login: false,
            show_preview: false,
            indexed_folders: vec!["~".to_string()],
            built_in_drives: true,
            excluded_folders: Vec::new(),
            keep_clipboard_history: None,
            clipboard_keep_days: 30,
            clipboard_hotkey: String::new(),
            show_windows_in_search: true,
            windows_hotkey: String::new(),
            search_engine: SearchEngine::Google,
            quicklinks: quicklinks::built_in(),
            items: Vec::new(),
            snippets: Vec::new(),
            download_exchange_rates: true,
        }
    }
}

impl Settings {
    /// The value of the setting with dotted key `key`, such as
    /// `"web.search_engine"`; `None` for a key that is not one of [`KEYS`],
    /// and for `clipboard.keep_history` before the person has been asked.
    /// Choices are given as written in the file, such as `"duckduckgo"`.
    pub fn get(&self, key: &str) -> Option<Value> {
        Some(match key {
            "general.hotkey" => Value::Text(self.hotkey.clone()),
            "general.theme" => Value::Text(self.theme.key().to_string()),
            "general.start_at_login" => Value::Bool(self.start_at_login),
            "general.show_preview" => Value::Bool(self.show_preview),
            "files.indexed_folders" => Value::List(self.indexed_folders.clone()),
            "files.built_in_drives" => Value::Bool(self.built_in_drives),
            "files.excluded_folders" => Value::List(self.excluded_folders.clone()),
            "clipboard.keep_history" => Value::Bool(self.keep_clipboard_history?),
            "clipboard.keep_days" => Value::Number(self.clipboard_keep_days),
            "clipboard.hotkey" => Value::Text(self.clipboard_hotkey.clone()),
            "windows.show_in_search" => Value::Bool(self.show_windows_in_search),
            "windows.hotkey" => Value::Text(self.windows_hotkey.clone()),
            "web.search_engine" => Value::Text(self.search_engine.key().to_string()),
            "privacy.download_exchange_rates" => Value::Bool(self.download_exchange_rates),
            _ => return None,
        })
    }

    /// The Keywords and hotkeys Ferrolight, the Quicklinks, the Items and the
    /// Snippets have.
    fn taken(&self) -> Taken {
        let mut taken = Taken::by_ferrolight(self);
        for link in &self.quicklinks {
            taken.add(&link.name, link.keyword.as_deref(), link.hotkey.as_deref());
        }
        for item in &self.items {
            taken.add(&item.name, item.keyword.as_deref(), item.hotkey.as_deref());
        }
        for snippet in &self.snippets {
            let hotkey = snippet.hotkey.as_deref();
            taken.add(&snippet.name, snippet.keyword.as_deref(), hotkey);
        }
        taken
    }

    /// The indexed folders as paths on this computer, with `~` as `home`.
    pub fn indexed_paths(&self, home: &Path) -> Vec<PathBuf> {
        self.indexed_folders
            .iter()
            .map(|folder| expand_folder(folder, home))
            .collect()
    }

    /// The excluded folders as paths on this computer, with `~` as `home`.
    pub fn excluded_paths(&self, home: &Path) -> Vec<PathBuf> {
        self.excluded_folders
            .iter()
            .map(|folder| expand_folder(folder, home))
            .collect()
    }

    /// Sets the setting `key` to `value`, which [`keys::check`] has already
    /// checked and written one way.
    fn assign(&mut self, key: &str, value: Value) {
        match (key, value) {
            ("general.hotkey", Value::Text(text)) => self.hotkey = text,
            ("general.theme", Value::Text(text)) => {
                self.theme = Theme::from_key(&text).unwrap_or_default();
            }
            ("general.start_at_login", Value::Bool(on)) => self.start_at_login = on,
            ("general.show_preview", Value::Bool(on)) => self.show_preview = on,
            ("files.indexed_folders", Value::List(folders)) => self.indexed_folders = folders,
            ("files.built_in_drives", Value::Bool(on)) => self.built_in_drives = on,
            ("files.excluded_folders", Value::List(folders)) => self.excluded_folders = folders,
            ("clipboard.keep_history", Value::Bool(on)) => self.keep_clipboard_history = Some(on),
            ("clipboard.keep_days", Value::Number(days)) => self.clipboard_keep_days = days,
            ("clipboard.hotkey", Value::Text(text)) => self.clipboard_hotkey = text,
            ("windows.show_in_search", Value::Bool(on)) => self.show_windows_in_search = on,
            ("windows.hotkey", Value::Text(text)) => self.windows_hotkey = text,
            ("web.search_engine", Value::Text(text)) => {
                self.search_engine = SearchEngine::from_key(&text).unwrap_or_default();
            }
            ("privacy.download_exchange_rates", Value::Bool(on)) => {
                self.download_exchange_rates = on;
            }
            _ => {}
        }
    }
}

/// Light or dark, or as the operating system is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Theme {
    /// As the operating system is set, changing when it changes.
    #[default]
    System,
    Light,
    Dark,
}

impl Theme {
    /// Every theme, in the order the settings file lists them.
    pub const ALL: [Theme; 3] = [Theme::System, Theme::Light, Theme::Dark];

    /// How the theme is written in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            Theme::System => "system",
            Theme::Light => "light",
            Theme::Dark => "dark",
        }
    }

    /// The theme written as `key` in the settings file.
    pub fn from_key(key: &str) -> Option<Theme> {
        Theme::ALL.into_iter().find(|theme| theme.key() == key)
    }
}

/// A search engine the "search the web for" row can open a Query in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SearchEngine {
    #[default]
    Google,
    DuckDuckGo,
    Bing,
    Brave,
    Ecosia,
    Kagi,
}

impl SearchEngine {
    /// Every search engine, in the order the settings file lists them.
    pub const ALL: [SearchEngine; 6] = [
        SearchEngine::Google,
        SearchEngine::DuckDuckGo,
        SearchEngine::Bing,
        SearchEngine::Brave,
        SearchEngine::Ecosia,
        SearchEngine::Kagi,
    ];

    /// How the search engine is written in the settings file.
    pub fn key(self) -> &'static str {
        match self {
            SearchEngine::Google => "google",
            SearchEngine::DuckDuckGo => "duckduckgo",
            SearchEngine::Bing => "bing",
            SearchEngine::Brave => "brave",
            SearchEngine::Ecosia => "ecosia",
            SearchEngine::Kagi => "kagi",
        }
    }

    /// The search engine written as `key` in the settings file.
    pub fn from_key(key: &str) -> Option<SearchEngine> {
        SearchEngine::ALL
            .into_iter()
            .find(|engine| engine.key() == key)
    }

    /// Its name as shown to a person.
    pub fn name(self) -> &'static str {
        match self {
            SearchEngine::Google => "Google",
            SearchEngine::DuckDuckGo => "DuckDuckGo",
            SearchEngine::Bing => "Bing",
            SearchEngine::Brave => "Brave Search",
            SearchEngine::Ecosia => "Ecosia",
            SearchEngine::Kagi => "Kagi",
        }
    }

    /// The address that searches for a Query once the Query, encoded as a
    /// form value, is added to its end.
    pub fn address(self) -> &'static str {
        match self {
            SearchEngine::Google => "https://www.google.com/search?q=",
            SearchEngine::DuckDuckGo => "https://duckduckgo.com/?q=",
            SearchEngine::Bing => "https://www.bing.com/search?q=",
            SearchEngine::Brave => "https://search.brave.com/search?q=",
            SearchEngine::Ecosia => "https://www.ecosia.org/search?q=",
            SearchEngine::Kagi => "https://kagi.com/search?q=",
        }
    }
}

/// The value of one setting, as given to [`SettingsFile::set`] and returned
/// by [`Settings::get`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// `true` or `false`.
    Bool(bool),
    /// A whole number.
    Number(u32),
    /// Text, such as a hotkey or one of a setting's choices.
    Text(String),
    /// A list of text, such as folders.
    List(Vec<String>),
}

/// Something in the settings file that Ferrolight could not use. The rest of
/// the file still applies.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The line it is on, counting from 1, when known.
    pub line: Option<usize>,
    /// The dotted key of the setting, such as `"general.theme"`, or the name
    /// of a table; empty when the problem is with the whole file.
    pub key: String,
    /// What is wrong, in a sentence a person can act on.
    pub message: String,
}

/// Why [`SettingsFile::set`] did not change a setting. Nothing was written.
#[derive(Debug)]
pub enum SetError {
    /// The key is not one of [`KEYS`].
    UnknownKey,
    /// The setting takes another kind of value, such as `true` or `false`
    /// where text was given.
    WrongType,
    /// The value is of the right kind but not one the setting can take, for
    /// the reason given.
    Invalid(String),
    /// The file is not TOML, so changing it could lose what the person wrote.
    /// It can be fixed in a text editor, or reset.
    Damaged,
    /// The file could not be read or written.
    Io(io::Error),
}

impl fmt::Display for SetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SetError::UnknownKey => f.write_str("not a setting Ferrolight knows"),
            SetError::WrongType => f.write_str("the setting takes another kind of value"),
            SetError::Invalid(reason) => f.write_str(reason),
            SetError::Damaged => f.write_str("the settings file is not valid TOML"),
            SetError::Io(error) => write!(f, "the settings file could not be saved: {error}"),
        }
    }
}

impl Error for SetError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            SetError::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<io::Error> for SetError {
    fn from(error: io::Error) -> Self {
        SetError::Io(error)
    }
}

/// The settings file in one data folder, and the settings read from it.
#[derive(Debug)]
pub struct SettingsFile {
    path: PathBuf,
    settings: Settings,
    problems: Vec<Problem>,
    damaged: bool,
}

impl SettingsFile {
    /// Reads the settings file in `directory`. With no file there, every
    /// setting has its default and a commented file listing them is written,
    /// if it can be. Never fails: whatever cannot be read is reported in
    /// [`problems`](Self::problems) and has its default.
    pub fn load(directory: &Path) -> SettingsFile {
        let mut file = SettingsFile {
            path: directory.join(FILE_NAME),
            settings: Settings::default(),
            problems: Vec::new(),
            damaged: false,
        };
        file.reload();
        file
    }

    /// Where the settings file is, for opening it in a text editor.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The settings as last read or written.
    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    /// What could not be used when the file was last read, in the order of
    /// the file's lines.
    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }

    /// Whether the file could not be read as TOML, in which case every
    /// setting has its default and the file is not changed until it is fixed
    /// or [`reset`](Self::reset).
    pub fn is_damaged(&self) -> bool {
        self.damaged
    }

    /// Reads the file again, such as after it was edited in a text editor.
    pub fn reload(&mut self) {
        match fs::read_to_string(&self.path) {
            Ok(text) => self.read(&text),
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let text = template::template();
                // Written so there is a file to open; the defaults apply either way.
                let _ = self.write(&text);
                self.read(&text);
            }
            Err(error) => self.unreadable(
                None,
                format!("The settings file could not be read: {error}."),
            ),
        }
    }

    /// Changes the setting with dotted key `key` to `value`, changing only
    /// that value in the file. The file is read again first, so changes made
    /// in a text editor since are kept.
    pub fn set(&mut self, key: &str, value: Value) -> Result<(), SetError> {
        let value = keys::check(key, value)?;
        self.change(|document, settings| {
            if let Some(reason) = keys::clash(key, &value, settings) {
                return Err(SetError::Invalid(reason));
            }
            keys::write(document, key, &value);
            Ok(())
        })
    }

    /// Changes the Quicklink that opens `address`, one of
    /// [`Settings::quicklinks`], to `link`, or removes it if that is `None`;
    /// without an `address`, adds `link`. Only its lines in the file change;
    /// the first change to a file listing none writes them all. The file is
    /// read again first, so it is the one with that address then.
    pub fn change_quicklink(
        &mut self,
        address: Option<&str>,
        link: Option<Quicklink>,
    ) -> Result<(), SetError> {
        self.change(|document, settings| {
            let current = &settings.quicklinks;
            let at = address.map(|address| current.iter().position(|link| link.address == address));
            if at == Some(None) || (at.is_none() && link.is_none()) {
                let reason = "that Quicklink is not in the settings file any more";
                return Err(SetError::Invalid(reason.to_string()));
            }
            let mut others = settings.clone();
            if let Some(at) = at.flatten() {
                others.quicklinks.remove(at);
            }
            let own = Taken::by_ferrolight(settings);
            quicklinks::write(document, current, at.flatten(), link, own, &others.taken())
        })
    }

    /// Gives an Item other than a Quicklink the Keyword and the hotkey `item`
    /// says, in place of any it has; with neither, its entry is removed. Only
    /// the lines of that entry change.
    pub fn change_item(&mut self, item: ItemKeys) -> Result<(), SetError> {
        self.change(|document, settings| {
            let mut others = settings.clone();
            others.items.retain(|other| !other.is_for(&item));
            items::write(document, item, &others.taken())
        })
    }

    /// Changes the Snippet called `name`, one of [`Settings::snippets`], to
    /// `snippet`, or removes it if that is `None`; without a `name`, adds
    /// `snippet`. Only its lines in the file change. The file is read again
    /// first, so it is the one with that name then.
    pub fn change_snippet(
        &mut self,
        name: Option<&str>,
        snippet: Option<Snippet>,
    ) -> Result<(), SetError> {
        self.change(|document, settings| {
            let current = &settings.snippets;
            let at = name.map(|name| current.iter().position(|snippet| snippet.name == name));
            if at == Some(None) || (at.is_none() && snippet.is_none()) {
                let reason = "that Snippet is not in the settings file any more";
                return Err(SetError::Invalid(reason.to_string()));
            }
            let mut before = settings.clone();
            before.snippets.clear();
            let mut others = settings.clone();
            if let Some(at) = at.flatten() {
                others.snippets.remove(at);
            }
            let (before, others) = (before.taken(), others.taken());
            snippets::write(document, current, at.flatten(), snippet, before, &others)
        })
    }

    /// Reads the file again, makes `edit` in it, given the settings it has
    /// now, and writes it; nothing is written if `edit` refuses.
    fn change(
        &mut self,
        edit: impl FnOnce(&mut DocumentMut, &Settings) -> Result<(), SetError>,
    ) -> Result<(), SetError> {
        let text = match fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => template::template(),
            Err(error) if error.kind() == io::ErrorKind::InvalidData => {
                self.reload();
                return Err(SetError::Damaged);
            }
            Err(error) => return Err(SetError::Io(error)),
        };
        let Ok(mut document) = text.parse::<DocumentMut>() else {
            self.read(&text);
            return Err(SetError::Damaged);
        };
        self.read(&text);
        edit(&mut document, &self.settings)?;
        let text = document.to_string();
        self.write(&text)?;
        self.read(&text);
        Ok(())
    }

    /// Replaces the file with one listing every setting at its default,
    /// keeping the old file beside it as `settings.toml.old`.
    pub fn reset(&mut self) -> io::Result<()> {
        let old = self.path.with_file_name(OLD_NAME);
        match fs::rename(&self.path, old) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        let text = template::template();
        self.write(&text)?;
        self.read(&text);
        Ok(())
    }

    /// Takes the settings from `text`, the file's contents.
    fn read(&mut self, text: &str) {
        match Document::parse(text) {
            Ok(document) => {
                let (settings, problems) = keys::read(&document);
                self.settings = settings;
                self.problems = problems;
                self.damaged = false;
            }
            Err(error) => {
                let line = error.span().map(|span| line_of(text, span.start));
                let message = format!(
                    "The settings file is not valid TOML, so every setting has its default: {}",
                    error.message().trim_end()
                );
                self.unreadable(line, message);
            }
        }
    }

    /// Every setting at its default, because the file cannot be used at all.
    fn unreadable(&mut self, line: Option<usize>, message: String) {
        self.settings = Settings::default();
        self.problems = vec![Problem {
            line,
            key: String::new(),
            message,
        }];
        self.damaged = true;
    }

    /// Writes `text` beside the file and renames it over the file, so the
    /// file is always one whole version or the other.
    fn write(&self, text: &str) -> io::Result<()> {
        if let Some(directory) = self.path.parent() {
            fs::create_dir_all(directory)?;
        }
        let temporary = self.path.with_file_name(TEMPORARY_NAME);
        fs::write(&temporary, text)?;
        fs::rename(&temporary, &self.path)
    }
}

/// The folder written as `folder` in the settings, as a path on this computer:
/// `~` is `home`, and `~/` or `~\` followed by a path is that path inside
/// `home`, its parts joined as this computer joins them. Anything else is used
/// as it is.
pub fn expand_folder(folder: &str, home: &Path) -> PathBuf {
    if folder == "~" {
        return home.to_path_buf();
    }
    match folder
        .strip_prefix("~/")
        .or_else(|| folder.strip_prefix("~\\"))
    {
        Some(rest) => {
            let mut path = home.to_path_buf();
            path.extend(rest.split(['/', '\\']).filter(|part| !part.is_empty()));
            path
        }
        None => PathBuf::from(folder),
    }
}

/// The line, counting from 1, that byte `offset` of `text` is on.
pub(crate) fn line_of(text: &str, offset: usize) -> usize {
    let offset = offset.min(text.len());
    text.as_bytes()[..offset]
        .iter()
        .filter(|&&byte| byte == b'\n')
        .count()
        + 1
}
