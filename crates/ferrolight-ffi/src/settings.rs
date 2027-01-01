//! The settings file as the boundary holds it: loaded once the data directory
//! is known, changed one setting at a time, and read by the interface as a
//! snapshot that stays the same while it is held.

use std::path::Path;
use std::sync::{Mutex, MutexGuard};

use ferrolight_settings::{
    decline_move_offer, finish_setup, move_offer_due, setup_due, ItemKeys, Problem, Quicklink,
    SearchEngine, SetError, Settings as Values, SettingsFile, Snippet, Value, KEYS,
};

/// What `ferrolight_core_set_setting_*` returns: the setting is changed and saved.
pub(crate) const SET_SETTING_SAVED: u32 = 0;
/// The key is not a setting.
pub(crate) const SET_SETTING_UNKNOWN_KEY: u32 = 1;
/// The setting takes another kind of value.
pub(crate) const SET_SETTING_WRONG_TYPE: u32 = 2;
/// The value is of the right kind but not one the setting can take.
pub(crate) const SET_SETTING_INVALID: u32 = 3;
/// The file is not TOML, so it was not changed.
pub(crate) const SET_SETTING_DAMAGED: u32 = 4;
/// No data directory is set, or the file could not be written.
pub(crate) const SET_SETTING_FAILED: u32 = 5;

/// Locks `mutex`. A panic while it was held leaves its value whole, since every
/// change to it is made by the settings file, which reads the file again.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// The settings file in the data directory; none until the directory is set.
#[derive(Debug, Default)]
pub(crate) struct Settings {
    file: Mutex<Option<SettingsFile>>,
    /// Why the last change asked for was refused; none once one is saved, and
    /// after a reload or a reset.
    refusal: Mutex<Option<String>>,
    /// Whether the Preview is on, when that could not be saved: it then lasts
    /// until the app quits.
    unsaved_preview: Mutex<Option<bool>>,
}

impl Settings {
    /// Reads the settings file in `data_dir`, writing one with every default
    /// if there is none.
    pub(crate) fn load(&self, data_dir: &Path) {
        *lock(&self.file) = Some(SettingsFile::load(data_dir));
    }

    /// The settings now; every default with no data directory set.
    pub(crate) fn values(&self) -> Values {
        lock(&self.file)
            .as_ref()
            .map(|file| file.settings().clone())
            .unwrap_or_default()
    }

    /// The search engine the web search row uses.
    pub(crate) fn search_engine(&self) -> SearchEngine {
        lock(&self.file)
            .as_ref()
            .map_or_else(SearchEngine::default, |file| file.settings().search_engine)
    }

    /// Whether an ordinary Query finds the open windows.
    pub(crate) fn show_windows_in_search(&self) -> bool {
        lock(&self.file)
            .as_ref()
            .is_none_or(|file| file.settings().show_windows_in_search)
    }

    /// A copy of everything the interface reads; none with no data directory set.
    pub(crate) fn snapshot(&self) -> Option<Snapshot> {
        let refusal = lock(&self.refusal).clone();
        lock(&self.file)
            .as_ref()
            .map(|file| Snapshot::of(file, refusal))
    }

    /// Records why a change was refused before it reached the file.
    pub(crate) fn refuse(&self, reason: &str) {
        *lock(&self.refusal) = Some(reason.to_string());
    }

    /// Changes the setting `key` to `value`, returning a `SET_SETTING_` code.
    pub(crate) fn set(&self, key: &str, value: Value) -> u32 {
        self.change(|file| file.set(key, value))
    }

    /// Changes, adds or removes a Quicklink, as
    /// [`SettingsFile::change_quicklink`] does, returning a `SET_SETTING_` code.
    pub(crate) fn change_quicklink(&self, address: Option<&str>, link: Option<Quicklink>) -> u32 {
        self.change(|file| file.change_quicklink(address, link))
    }

    /// Gives an Item its Keyword and hotkey, as [`SettingsFile::change_item`]
    /// does, returning a `SET_SETTING_` code.
    pub(crate) fn change_item(&self, item: ItemKeys) -> u32 {
        self.change(|file| file.change_item(item))
    }

    /// Changes, adds or removes a Snippet, as [`SettingsFile::change_snippet`]
    /// does, returning a `SET_SETTING_` code.
    pub(crate) fn change_snippet(&self, name: Option<&str>, snippet: Option<Snippet>) -> u32 {
        self.change(|file| file.change_snippet(name, snippet))
    }

    /// Calls `read` with the Snippets, without copying their texts.
    pub(crate) fn with_snippets<T>(&self, read: impl FnOnce(&[Snippet]) -> T) -> T {
        let file = lock(&self.file);
        read(file.as_ref().map_or(&[], |file| &file.settings().snippets))
    }

    /// Makes `change` to the file, keeping why it was refused if it was, and
    /// returns a `SET_SETTING_` code.
    fn change(&self, change: impl FnOnce(&mut SettingsFile) -> Result<(), SetError>) -> u32 {
        let mut file = lock(&self.file);
        let Some(file) = file.as_mut() else {
            return SET_SETTING_FAILED;
        };
        let result = change(file);
        *lock(&self.refusal) = result.as_ref().err().map(SetError::to_string);
        match result {
            Ok(()) => SET_SETTING_SAVED,
            Err(SetError::UnknownKey) => SET_SETTING_UNKNOWN_KEY,
            Err(SetError::WrongType) => SET_SETTING_WRONG_TYPE,
            Err(SetError::Invalid(_)) => SET_SETTING_INVALID,
            Err(SetError::Damaged) => SET_SETTING_DAMAGED,
            Err(SetError::Io(_)) => SET_SETTING_FAILED,
        }
    }

    /// Whether the Preview is on.
    pub(crate) fn show_preview(&self) -> bool {
        let unsaved = *lock(&self.unsaved_preview);
        unsaved.unwrap_or_else(|| self.values().show_preview)
    }

    /// Turns the Preview on or off and saves it. If it cannot be saved it still
    /// holds until the app quits, so nothing is refused.
    pub(crate) fn set_show_preview(&self, on: bool) {
        let saved = lock(&self.file)
            .as_mut()
            .is_some_and(|file| file.set("general.show_preview", Value::Bool(on)).is_ok());
        *lock(&self.unsaved_preview) = (!saved).then_some(on);
    }

    /// Reads the file again; false with no data directory set.
    pub(crate) fn reload(&self) -> bool {
        *lock(&self.refusal) = None;
        lock(&self.file)
            .as_mut()
            .map(SettingsFile::reload)
            .is_some()
    }

    /// Whether first-run setup is still due in the data directory; false with
    /// none set.
    pub(crate) fn setup_due(&self) -> bool {
        lock(&self.file)
            .as_ref()
            .and_then(|file| file.path().parent())
            .is_some_and(setup_due)
    }

    /// Records in the data directory that first-run setup was finished; false
    /// with none set or if the record could not be written.
    pub(crate) fn finish_setup(&self) -> bool {
        lock(&self.file)
            .as_ref()
            .and_then(|file| file.path().parent())
            .is_some_and(|directory| finish_setup(directory).is_ok())
    }

    /// Whether `version` of the app may offer to move to the applications
    /// folder; false with no data directory set, since the answer could not be
    /// remembered.
    pub(crate) fn move_offer_due(&self, version: &str) -> bool {
        lock(&self.file)
            .as_ref()
            .and_then(|file| file.path().parent())
            .is_some_and(|directory| move_offer_due(directory, version))
    }

    /// Records in the data directory that the offer was turned down for
    /// `version`; false with none set or if the record could not be written.
    pub(crate) fn decline_move_offer(&self, version: &str) -> bool {
        lock(&self.file)
            .as_ref()
            .and_then(|file| file.path().parent())
            .is_some_and(|directory| decline_move_offer(directory, version).is_ok())
    }

    /// Replaces the file with the defaults, keeping the old one beside it;
    /// false with no data directory set or if it could not be written.
    pub(crate) fn reset(&self) -> bool {
        *lock(&self.refusal) = None;
        let reset = lock(&self.file)
            .as_mut()
            .is_some_and(|file| file.reset().is_ok());
        if reset {
            *lock(&self.unsaved_preview) = None;
        }
        reset
    }
}

/// Everything the interface reads about the settings at one moment, owning
/// its text so that pointers into it stay valid until it is freed.
#[derive(Debug)]
pub(crate) struct Snapshot {
    values: Vec<(&'static str, Value)>,
    pub quicklinks: Vec<Quicklink>,
    pub items: Vec<ItemKeys>,
    /// In the order of their names.
    pub snippets: Vec<Snippet>,
    /// Whether each of `items` is gone, once asked of the core.
    pub gone: Vec<bool>,
    pub problems: Vec<Problem>,
    pub damaged: bool,
    pub path: String,
    /// Why the last change asked for was refused, if it was.
    pub refusal: Option<String>,
}

impl Snapshot {
    fn of(file: &SettingsFile, refusal: Option<String>) -> Snapshot {
        let settings = file.settings();
        let mut snippets = settings.snippets.clone();
        snippets.sort_by_cached_key(|snippet| snippet.name.to_lowercase());
        Snapshot {
            values: KEYS
                .iter()
                .filter_map(|key| Some((*key, settings.get(key)?)))
                .collect(),
            quicklinks: settings.quicklinks.clone(),
            items: settings.items.clone(),
            snippets,
            gone: Vec::new(),
            problems: file.problems().to_vec(),
            damaged: file.is_damaged(),
            path: file.path().to_string_lossy().into_owned(),
            refusal,
        }
    }

    /// The value of the setting `key`; none if it is not a setting or not set.
    pub(crate) fn get(&self, key: &str) -> Option<&Value> {
        self.values
            .iter()
            .find(|(name, _)| *name == key)
            .map(|(_, value)| value)
    }
}
