//! Reading folder listings from disk: names, kinds and modification times only.
//!
//! Nothing here opens a file or reads its contents, so a cloud placeholder file is
//! never downloaded. Links are listed as themselves and never followed.
//!
//! # What is skipped by default
//!
//! Every rule lives in this module. A skipped folder is still an Item; only what
//! is inside it is left out:
//!
//! - the contents of a folder named in [`DEPENDENCY_AND_BUILD_FOLDERS`];
//! - the contents of a folder that holds a file named [`CACHE_DIRECTORY_TAG`]
//!   (which covers Rust's `target`), decided by the name alone;
//! - the contents of a folder named in [`LIBRARY_FOLDERS`] directly inside one
//!   named `Library`: caches, and other apps' containers, which macOS guards with
//!   a prompt asking whether Ferrolight may access data from other apps;
//! - the contents of a folder whose name starts with a dot (`.git`, `.config`);
//! - the inside of a package: a folder whose name ends in one of
//!   [`PACKAGE_EXTENSIONS`], which is indexed as one file Item;
//! - the contents of a folder on another device than the indexed folder (Unix);
//!   on Windows a volume mounted in a folder is a link, and links are not followed.
//!
//! On Windows, what the folder listing says of each entry's attributes counts
//! too (see [`attribute_rule`]); it is read from the listing itself, so nothing
//! is opened to learn it:
//!
//! - a file or link Windows marks Hidden or System (`NTUSER.DAT`, `desktop.ini`,
//!   and the old junctions such as `My Documents`) is left out altogether,
//!   except a dotfile marked Hidden alone, as Git for Windows can mark
//!   `.gitignore`: it is kept, and found like any dotfile;
//! - a folder Windows marks Hidden or System is left out altogether, as Explorer
//!   hides it, except a dot-folder or one named in [`WINDOWS_FOLDERS`], such as
//!   `AppData`: that is an Item whose contents are skipped, as a dot-folder's
//!   are; so is a folder named in [`WINDOWS_FOLDERS`] directly inside the
//!   indexed folder, even without that mark, as `Links` and `Favorites`, where
//!   Windows makes shortcuts of its own;
//! - a cloud folder whose contents are not all on the computer yet (marked to be
//!   fetched when it is listed or opened) is an Item whose contents are skipped,
//!   so indexing never makes a sync app such as OneDrive fetch anything. Once
//!   something else lists it, Windows takes the mark off, the watcher reports
//!   that, and its contents are read. A sync app that keeps every name on the
//!   computer never marks a folder so. Cloud files are indexed by name like
//!   any other: nothing here opens a file.
//!
//! A built-in drive is read as any indexed folder is, and more is skipped in it,
//! so that what is found is what the person keeps there and not what Windows
//! and programs do (ADR 0001):
//!
//! - the contents of a folder named in [`DRIVE_FOLDERS`] directly inside it, and
//!   of any named [`STEAM_GAMES`];
//! - an indexed folder inside it: that folder is read by itself, by its own
//!   rules, and is an Item by itself, so the drive does not list it too. The
//!   home folder is no Item by itself, so only its contents are skipped;
//! - the contents of its `Users` folder when that holds an indexed folder: the
//!   rest is other people's, and is not watched for the home folder's sake.
//!
//! A folder or file the settings exclude is left out altogether: it is not an
//! Item, and nothing inside it is read.
//!
//! A folder that cannot be listed is counted and its contents left out; so is a
//! name that is not valid Unicode, which is skipped altogether.

use std::ffi::OsStr;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use rayon::prelude::*;

use crate::files::{seconds, EntryKind};
use crate::indexer::Folder;

/// Folders that hold dependencies or build output, whose contents are skipped.
pub(crate) const DEPENDENCY_AND_BUILD_FOLDERS: &[&str] = &[
    "node_modules",
    "__pycache__",
    "Pods",
    "DerivedData",
    "bower_components",
];

/// Folders whose contents are skipped when they are directly inside a folder
/// named `Library`, as in the home folder's `~/Library`.
pub(crate) const LIBRARY_FOLDERS: &[&str] = &[
    "Caches",
    // Other apps' data. Reading inside these makes macOS ask whether Ferrolight
    // may access data from other apps; listing `Library` itself does not.
    "Containers",
    "Group Containers",
    "Daemon Containers",
];

/// Folders whose contents are skipped on Windows when they are directly inside
/// the indexed folder, compared without regard to ASCII case: the folder in the
/// user folder where apps keep their data, which Windows marks Hidden, and the
/// folders of shortcuts Windows makes itself (`Links\Downloads.lnk`,
/// `Favorites\Bing.url`), which a person never made (#87). `AppData` is named
/// here too so that it stays skipped if someone removes the mark, and is found
/// although it is marked. A folder of the same name deeper in, such as a
/// project's own `appdata`, is read.
pub(crate) const WINDOWS_FOLDERS: &[&str] =
    &["AppData", "Links", "Searches", "Favorites", "Contacts"];

/// Folders whose contents are skipped when they are directly inside a built-in
/// drive, compared without regard to ASCII case: Windows' own, those programs
/// are installed in, and game libraries. Apps and games are found as Start
/// lists them. The ones Windows marks Hidden are named for a drive read on
/// another system, which does not see the mark.
pub(crate) const DRIVE_FOLDERS: &[&str] = &[
    "Windows",
    "Windows.old",
    "Program Files",
    "Program Files (x86)",
    "Program Files (Arm)",
    "ProgramData",
    "PerfLogs",
    "Recovery",
    "$Recycle.Bin",
    "System Volume Information",
    "WindowsApps",
    "SteamLibrary",
    "XboxGames",
    "Epic Games",
];

/// The folder Steam keeps its games in, wherever on a drive its library is.
const STEAM_GAMES: &str = "steamapps";

/// The folder at the top of a drive that holds each person's home folder.
pub(crate) const USERS: &str = "Users";

/// Windows' file attributes that the rules read, as Windows defines them.
///
/// The Windows app has its own rule for which files it may read for an icon
/// (`NotAllHere` in `windows/src/Ferrolight.Win32/IconFiles.cs`). Reading a
/// file is more than listing a folder, so that rule also counts [`OFFLINE`],
/// which the index need not: it never reads a file (#92, #103). A Preview does
/// read one, so it counts it too (ADR 0012).
///
/// [`OFFLINE`]: attributes::OFFLINE
pub(crate) mod attributes {
    pub const HIDDEN: u32 = 0x2;
    pub const SYSTEM: u32 = 0x4;
    pub const DIRECTORY: u32 = 0x10;
    /// A file whose contents are kept elsewhere: reading it fetches them.
    #[cfg_attr(target_os = "macos", allow(dead_code))] // macOS has its own mark.
    pub const OFFLINE: u32 = 0x1000;
    /// A cloud item with no copy on the computer: opening it fetches it.
    pub const RECALL_ON_OPEN: u32 = 0x4_0000;
    /// A cloud item not all on the computer: reading a file, or listing a
    /// folder, fetches what is missing.
    pub const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
}

/// What the attributes of a listed entry make of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ByAttributes {
    /// Indexed as usual.
    Keep,
    /// Not an Item.
    LeaveOut,
    /// A folder that is an Item, whose contents are not read.
    SkipContents,
}

/// What the Windows file `attributes` of an entry named `name` make of it: a
/// file (or link, or package) when `is_folder` is false. Hidden or System files
/// and folders are left out, as Explorer hides them, except a dotfile marked
/// Hidden but not System, which is kept and found as dotfiles are; a dot-folder
/// or one of [`WINDOWS_FOLDERS`] (`AppData`) marked so, and a cloud folder
/// whose listing would be fetched, keeps its Item but not its contents (#96).
/// Elsewhere the attributes are 0.
pub(crate) fn attribute_rule(attributes: u32, is_folder: bool, name: &str) -> ByAttributes {
    use attributes::*;
    let hidden_dotfile = !is_folder && name.starts_with('.') && attributes & SYSTEM == 0;
    let hidden = attributes & (HIDDEN | SYSTEM) != 0 && !hidden_dotfile;
    let fetched = attributes & (RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0;
    match (is_folder, hidden, fetched) {
        (false, true, _) => ByAttributes::LeaveOut,
        (false, false, _) => ByAttributes::Keep,
        (true, false, false) => ByAttributes::Keep,
        (true, true, _) if !name.starts_with('.') && !is_windows_folder(name) => {
            ByAttributes::LeaveOut
        }
        (true, _, _) => ByAttributes::SkipContents,
    }
}

/// A file that marks the folder holding it as a cache (see bford.info/cachedir).
/// Only its presence counts: its contents are never read.
pub(crate) const CACHE_DIRECTORY_TAG: &str = "CACHEDIR.TAG";

/// Folder name endings (compared without regard to ASCII case) of packages:
/// folders that macOS shows and opens as a single file. Indexed as one file Item
/// on every platform, so the index is the same wherever the folder is read.
pub(crate) const PACKAGE_EXTENSIONS: &[&str] = &[
    // Apps, their parts and system extensions.
    "app",
    "appex",
    "bundle",
    "component",
    "framework",
    "kext",
    "mdimporter",
    "plugin",
    "prefPane",
    "qlgenerator",
    "saver",
    "xpc",
    // Developer tools' documents.
    "dSYM",
    "lproj",
    "playground",
    "xcarchive",
    "xcassets",
    "xcodeproj",
    "xcworkspace",
    // Libraries kept by Apple's apps.
    "musiclibrary",
    "photoslibrary",
    "tvlibrary",
    "fcpbundle",
    "imovielibrary",
    // Documents saved as packages.
    "rtfd",
    "pages",
    "numbers",
    "key",
    "logicx",
    "band",
    // Disk images and installers.
    "sparsebundle",
    "pkg",
    "mpkg",
];

/// One entry read from a folder listing.
#[derive(Debug)]
pub(crate) struct Scanned {
    pub name: String,
    pub kind: EntryKind,
    /// Seconds since 1970.
    pub modified: i64,
    pub contents: Contents,
}

/// What is known of what a folder holds.
#[derive(Debug)]
pub(crate) enum Contents {
    /// A file, or a folder whose contents are skipped by rule.
    Skipped,
    /// A folder that could not be listed.
    Unreadable,
    /// A folder whose contents were not read this time.
    NotListed,
    /// A folder that is no longer there, or no longer a folder.
    Gone,
    /// A folder's contents, every folder inside listed too when listed deeply.
    Listed(Vec<Scanned>),
}

/// How a folder listing is read, and what was skipped while reading.
pub(crate) struct Reader<'a> {
    /// The device the indexed folder is on; folders on another are not entered.
    pub device: Option<u64>,
    /// Set when the listing is no longer wanted: reading stops early.
    pub cancel: &'a AtomicBool,
    /// Folders and files left out altogether, as the settings exclude them.
    pub excluded: &'a [PathBuf],
    /// The indexed folder read is a built-in drive: see [`DRIVE_FOLDERS`].
    pub drive: bool,
    /// Folders in the drive whose contents are read as another indexed folder.
    pub apart: &'a [PathBuf],
    /// Folders in the drive left out of it, as each is an Item by itself.
    pub elsewhere: &'a [PathBuf],
    pub unreadable_folders: AtomicUsize,
    pub non_unicode_names: AtomicUsize,
}

impl<'a> Reader<'a> {
    pub fn new(folder: &'a Folder, excluded: &'a [PathBuf], cancel: &'a AtomicBool) -> Self {
        Self {
            device: fs::metadata(&folder.root)
                .ok()
                .and_then(|metadata| device(&metadata)),
            cancel,
            excluded,
            drive: folder.drive,
            apart: &folder.apart,
            elsewhere: &folder.elsewhere,
            unreadable_folders: AtomicUsize::new(0),
            non_unicode_names: AtomicUsize::new(0),
        }
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// What the folder at `path` holds; every folder inside is listed too if `deep`.
    /// `rules` says whether its contents are skipped by rule; see [`folder_rules`].
    pub fn contents(&self, path: &Path, rules: Rules, deep: bool) -> Contents {
        if rules == Rules::SkipContents || self.cancelled() {
            return Contents::Skipped;
        }
        expose_placeholders();
        let entries = match fs::read_dir(path) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => return Contents::Gone,
            Err(error) if error.kind() == ErrorKind::NotADirectory => return Contents::Gone,
            Err(_) => {
                self.unreadable_folders.fetch_add(1, Ordering::Relaxed);
                return Contents::Unreadable;
            }
        };
        let folder_name = path.file_name().and_then(|name| name.to_str());
        // The names of what is excluded, or read as another indexed folder,
        // directly inside this folder; rarely any.
        let mut excluded_here = names_in(self.excluded, path);
        excluded_here.extend(names_in(self.elsewhere, path));
        let apart_here = names_in(self.apart, path);
        let mut listed = Vec::new();
        for entry in entries {
            // An entry that vanished while the folder was read is simply not there.
            let Ok(entry) = entry else { continue };
            let name = match entry.file_name().into_string() {
                Ok(name) => name,
                Err(_) => {
                    self.non_unicode_names.fetch_add(1, Ordering::Relaxed);
                    continue;
                }
            };
            if excluded_here.contains(&OsStr::new(&name)) {
                continue;
            }
            // The indexed folder itself is never skipped.
            if name == CACHE_DIRECTORY_TAG && rules != Rules::Root {
                return Contents::Skipped;
            }
            let (Ok(file_type), Ok(metadata)) = (entry.file_type(), entry.metadata()) else {
                continue;
            };
            let modified = metadata.modified().map_or(0, seconds);
            let is_folder = file_type.is_dir() && !is_package(&name);
            let by_attributes = attribute_rule(file_attributes(&metadata), is_folder, &name);
            if by_attributes == ByAttributes::LeaveOut {
                continue;
            }
            // A folder on another device is not entered.
            let on_other_device = self.device.is_some() && device(&metadata) != self.device;
            let skipped = apart_here.contains(&OsStr::new(&name))
                || self.skips_on_drive(&name, rules == Rules::Root);
            let read = !on_other_device && by_attributes == ByAttributes::Keep && !skipped;
            let contents = if is_folder && read {
                Contents::NotListed
            } else {
                Contents::Skipped
            };
            listed.push(Scanned {
                kind: if is_folder {
                    EntryKind::Folder
                } else {
                    EntryKind::File
                },
                modified,
                contents,
                name,
            });
        }
        if deep {
            let in_root = rules == Rules::Root;
            listed.par_iter_mut().for_each(|scanned| {
                if matches!(scanned.contents, Contents::NotListed) {
                    let rules = folder_rules(&scanned.name, folder_name, in_root);
                    scanned.contents = self.contents(&path.join(&scanned.name), rules, true);
                }
            });
        }
        Contents::Listed(listed)
    }

    /// Whether the indexed folder is a drive in which the contents of a folder
    /// named `name` are skipped; `in_root` when it is directly inside the drive.
    fn skips_on_drive(&self, name: &str, in_root: bool) -> bool {
        let is = |folder: &str| folder.eq_ignore_ascii_case(name);
        self.drive && (is(STEAM_GAMES) || (in_root && DRIVE_FOLDERS.iter().any(|f| is(f))))
    }

    /// Whether the contents of the folder at `path`, not the indexed folder
    /// itself, are read: by [`rules_at`], and by the rules of a drive if the
    /// indexed folder is one. For a folder the watcher reports.
    pub fn rules_at(&self, path: &Path, in_root: bool) -> Rules {
        let name = path.file_name().and_then(OsStr::to_str);
        let skipped = self.apart.iter().any(|apart| apart == path)
            || name.is_some_and(|name| self.skips_on_drive(name, in_root));
        if skipped {
            Rules::SkipContents
        } else {
            rules_at(path, in_root)
        }
    }
}

/// The names of those of `paths` that are directly inside the folder at `folder`.
fn names_in<'a>(paths: &'a [PathBuf], folder: &Path) -> Vec<&'a OsStr> {
    paths
        .iter()
        .filter(|path| path.parent() == Some(folder))
        .filter_map(|path| path.file_name())
        .collect()
}

/// Whether a folder's contents are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Rules {
    /// The indexed folder itself: always read.
    Root,
    Read,
    SkipContents,
}

/// Whether the contents of a folder named `name`, inside one named `parent`, are
/// read; `in_root` when it is directly inside the indexed folder. A package
/// never gets here: it is a file Item.
pub(crate) fn folder_rules(name: &str, parent: Option<&str>, in_root: bool) -> Rules {
    let skipped = name.starts_with('.')
        || DEPENDENCY_AND_BUILD_FOLDERS.contains(&name)
        || (parent == Some("Library") && LIBRARY_FOLDERS.contains(&name))
        || (cfg!(windows) && in_root && is_windows_folder(name));
    if skipped {
        Rules::SkipContents
    } else {
        Rules::Read
    }
}

/// Whether `name` is one of [`WINDOWS_FOLDERS`], ignoring ASCII case.
pub(crate) fn is_windows_folder(name: &str) -> bool {
    WINDOWS_FOLDERS
        .iter()
        .any(|folder| folder.eq_ignore_ascii_case(name))
}

/// Whether the contents of the folder at `path`, not an indexed folder itself,
/// are read: by its name and its parent's (see [`folder_rules`]; `in_root` when
/// it is directly inside the indexed folder) and, on Windows, by its own
/// attributes (see [`attribute_rule`]), which are read from its parent's
/// listing without opening it. A drive has more rules: see [`Reader::rules_at`].
fn rules_at(path: &Path, in_root: bool) -> Rules {
    let Some(folder) = path.file_name().and_then(|name| name.to_str()) else {
        return Rules::Read;
    };
    let parent = path
        .parent()
        .and_then(|parent| parent.file_name()?.to_str());
    match folder_rules(folder, parent, in_root) {
        Rules::Read => match own_attributes(path) {
            Some(attributes) if attribute_rule(attributes, true, folder) != ByAttributes::Keep => {
                Rules::SkipContents
            }
            _ => Rules::Read,
        },
        rules => rules,
    }
}

/// Whether the entry at `path` is one Windows marks so that the index leaves it
/// out altogether (see [`attribute_rule`]), as `ntuser.dat.LOG1` in the user
/// folder: its attributes are read from its parent's listing, without opening
/// it. False elsewhere, and for an entry that is no longer there.
pub(crate) fn left_out_by_attributes(path: &Path) -> bool {
    let Some(attributes) = own_attributes(path) else {
        return false;
    };
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();
    let is_folder = attributes & attributes::DIRECTORY != 0 && !is_package(name);
    attribute_rule(attributes, is_folder, name) == ByAttributes::LeaveOut
}

/// Whether a folder named `name` is a package, shown by macOS as a single file.
pub(crate) fn is_package(name: &str) -> bool {
    match name.rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() => PACKAGE_EXTENSIONS
            .iter()
            .any(|package| package.eq_ignore_ascii_case(extension)),
        _ => false,
    }
}

/// The Windows attributes of a listed entry, as the listing gave them; 0 elsewhere.
#[cfg(windows)]
pub(crate) fn file_attributes(metadata: &fs::Metadata) -> u32 {
    use std::os::windows::fs::MetadataExt;
    metadata.file_attributes()
}

#[cfg(not(windows))]
pub(crate) fn file_attributes(_metadata: &fs::Metadata) -> u32 {
    0
}

/// Lets this thread see cloud placeholders as they are, with their attributes,
/// as Windows may otherwise disguise them as ordinary files from an app that is
/// not their sync app. Affects this thread only. Returns how the thread saw
/// them before, for [`restore_placeholders`].
#[cfg(windows)]
pub(crate) fn expose_placeholders() -> i8 {
    use windows_sys::Wdk::Storage::FileSystem::RtlSetThreadPlaceholderCompatibilityMode;
    /// `PHCM_EXPOSE_PLACEHOLDERS` in ntifs.h.
    const EXPOSE_PLACEHOLDERS: i8 = 2;
    // SAFETY: sets a field of this thread's own state; takes and returns plain values.
    unsafe { RtlSetThreadPlaceholderCompatibilityMode(EXPOSE_PLACEHOLDERS) }
}

#[cfg(not(windows))]
pub(crate) fn expose_placeholders() -> i8 {
    0
}

/// Lets this thread see cloud placeholders as it did before
/// [`expose_placeholders`] returned `mode`, for a thread that is not the core's.
#[cfg(windows)]
pub(crate) fn restore_placeholders(mode: i8) {
    use windows_sys::Wdk::Storage::FileSystem::RtlSetThreadPlaceholderCompatibilityMode;
    // SAFETY: as in `expose_placeholders`. A negative `mode` is an error, which
    // Windows refuses, changing nothing.
    unsafe {
        RtlSetThreadPlaceholderCompatibilityMode(mode);
    }
}

#[cfg(not(windows))]
pub(crate) fn restore_placeholders(_mode: i8) {}

/// The Windows attributes of the entry at `path`, as [`listed`] gives them.
#[cfg(windows)]
fn own_attributes(path: &Path) -> Option<u32> {
    listed(path).map(|listed| listed.attributes)
}

/// Whether `path` is on a drive of this computer, and not on a share or a drive
/// connected to one: Windows sends the person's credentials to the computer
/// whose file is read (#75). Told from the drive alone, so nothing is reached.
/// Always true elsewhere than on Windows, which alone does so.
#[cfg(windows)]
pub(crate) fn is_on_this_computer(path: &Path) -> bool {
    use std::path::{Component, Prefix};
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    /// Windows' `DRIVE_` codes for removable, fixed, CD and RAM drives.
    const HERE: [u32; 4] = [2, 3, 5, 6];
    let Some(Component::Prefix(prefix)) = path.components().next() else {
        return false;
    };
    let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
        return false;
    };
    let root = [u16::from(letter), u16::from(b':'), u16::from(b'\\'), 0];
    // SAFETY: `root` is NUL-terminated.
    HERE.contains(&unsafe { GetDriveTypeW(root.as_ptr()) })
}

#[cfg(not(windows))]
pub(crate) fn is_on_this_computer(_path: &Path) -> bool {
    true
}

/// Whether there is a folder at `path`. A link is not followed, nothing is
/// opened on Windows, and no other computer is reached from there: what is on
/// one is taken for no folder.
pub fn is_folder(path: &Path) -> bool {
    if !is_on_this_computer(path) {
        return false;
    }
    if cfg!(windows) {
        let folder = |attributes: u32| attributes & attributes::DIRECTORY != 0;
        own_attributes(path).is_some_and(folder)
    } else {
        fs::symlink_metadata(path).is_ok_and(|metadata| metadata.is_dir())
    }
}

/// What a folder's listing says of one entry in it.
pub(crate) struct Listed {
    /// Its Windows file attributes.
    pub attributes: u32,
    pub size: u64,
    /// When it last changed, in seconds since 1970.
    pub modified: i64,
}

/// What the listing of its parent says of the entry at `path`: the listing is
/// asked for this one name, so nothing is opened. `None` if it cannot be
/// listed, and elsewhere than on Windows.
#[cfg(windows)]
pub(crate) fn listed(path: &Path) -> Option<Listed> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::{
        FindClose, FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, WIN32_FIND_DATAW,
    };
    expose_placeholders();
    let wide: Vec<u16> = match path.to_str() {
        Some(text) => extended_length(text).encode_utf16().chain([0]).collect(),
        None => path.as_os_str().encode_wide().chain([0]).collect(),
    };
    let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    // SAFETY: `wide` is NUL-terminated and `data` is a WIN32_FIND_DATAW, as the
    // basic information level asks; the handle is closed before returning.
    unsafe {
        let handle = FindFirstFileExW(
            wide.as_ptr(),
            FindExInfoBasic,
            (&mut data as *mut WIN32_FIND_DATAW).cast(),
            FindExSearchNameMatch,
            std::ptr::null(),
            0,
        );
        if handle == INVALID_HANDLE_VALUE {
            return None;
        }
        FindClose(handle);
    }
    let pair = |high: u32, low: u32| u64::from(high) << 32 | u64::from(low);
    let written = data.ftLastWriteTime;
    Some(Listed {
        attributes: data.dwFileAttributes,
        size: pair(data.nFileSizeHigh, data.nFileSizeLow),
        // Windows counts tenths of a microsecond from 1601.
        modified: (pair(written.dwHighDateTime, written.dwLowDateTime) / 10_000_000) as i64
            - 11_644_473_600,
    })
}

#[cfg(not(windows))]
pub(crate) fn listed(_path: &Path) -> Option<Listed> {
    None
}

/// `path` as Windows reads it past 260 characters: a long path gets the
/// prefix that lifts the limit (`\\?\`, or `\\?\UNC\` for one on another
/// computer), with every `/` made `\`, as the prefix turns off that
/// conversion. A short path, or one already prefixed, is kept as it is.
#[cfg_attr(not(windows), allow(dead_code))]
fn extended_length(path: &str) -> String {
    // 248, not 260: a folder's path must leave room for an 8.3 name in it.
    if path.len() < 248 || path.starts_with(r"\\?\") || path.starts_with(r"\\.\") {
        return path.to_string();
    }
    let path = path.replace('/', r"\");
    match path.strip_prefix(r"\\") {
        Some(share) => format!(r"\\?\UNC\{share}"),
        None => format!(r"\\?\{path}"),
    }
}

#[cfg(not(windows))]
fn own_attributes(_path: &Path) -> Option<u32> {
    None
}

#[cfg(unix)]
fn device(metadata: &fs::Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(metadata.dev())
}

#[cfg(not(unix))]
fn device(_metadata: &fs::Metadata) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::attributes::*;
    use super::*;

    #[test]
    fn hidden_or_system_files_are_left_out_and_others_kept() {
        assert_eq!(attribute_rule(0, false, "notes.txt"), ByAttributes::Keep);
        assert_eq!(
            attribute_rule(HIDDEN, false, "NTUSER.DAT"),
            ByAttributes::LeaveOut
        );
        assert_eq!(
            attribute_rule(SYSTEM, false, "thumbs.db"),
            ByAttributes::LeaveOut
        );
        assert_eq!(
            attribute_rule(HIDDEN | SYSTEM, false, "desktop.ini"),
            ByAttributes::LeaveOut
        );
    }

    #[test]
    fn cloud_files_are_kept_however_little_of_them_is_on_the_computer() {
        let offline = 0x1000;
        for attributes in [
            RECALL_ON_OPEN,
            RECALL_ON_DATA_ACCESS,
            offline | RECALL_ON_DATA_ACCESS,
        ] {
            assert_eq!(
                attribute_rule(attributes, false, "report.docx"),
                ByAttributes::Keep
            );
        }
    }

    #[test]
    fn unfetched_cloud_folders_keep_their_item_but_not_their_contents() {
        assert_eq!(attribute_rule(0, true, "Documents"), ByAttributes::Keep);
        for attributes in [RECALL_ON_OPEN, RECALL_ON_DATA_ACCESS] {
            assert_eq!(
                attribute_rule(attributes, true, "Documents"),
                ByAttributes::SkipContents
            );
        }
    }

    #[test]
    fn hidden_or_system_folders_are_left_out_except_appdata_which_keeps_its_item() {
        for attributes in [HIDDEN, SYSTEM, HIDDEN | RECALL_ON_DATA_ACCESS] {
            assert_eq!(
                attribute_rule(attributes, true, "Private"),
                ByAttributes::LeaveOut
            );
        }
        assert_eq!(
            attribute_rule(HIDDEN, true, "AppData"),
            ByAttributes::SkipContents
        );
    }

    #[test]
    fn windows_own_shortcut_folders_are_skipped_only_directly_inside_the_indexed_folder() {
        let at_top = if cfg!(windows) {
            Rules::SkipContents
        } else {
            Rules::Read
        };
        for name in ["Links", "Searches", "Favorites", "Contacts"] {
            assert_eq!(folder_rules(name, Some("dilip"), true), at_top);
            assert_eq!(folder_rules(name, Some("Documents"), false), Rules::Read);
        }
    }

    #[test]
    fn a_dotfile_marked_hidden_but_not_system_is_kept_as_a_dotfile() {
        assert_eq!(
            attribute_rule(HIDDEN, false, ".gitignore"),
            ByAttributes::Keep
        );
        assert_eq!(attribute_rule(HIDDEN, false, ".npmrc"), ByAttributes::Keep);
        for marks in [SYSTEM, HIDDEN | SYSTEM] {
            assert_eq!(
                attribute_rule(marks, false, ".gitignore"),
                ByAttributes::LeaveOut
            );
        }
        // A dot-folder marked Hidden keeps its Item but not its contents, as
        // before; its contents are skipped by its name anyway.
        assert_eq!(
            attribute_rule(HIDDEN, true, ".git"),
            ByAttributes::SkipContents
        );
    }

    #[test]
    fn appdata_is_a_windows_folder_in_any_case() {
        assert!(is_windows_folder("AppData"));
        assert!(is_windows_folder("appdata"));
        assert!(!is_windows_folder("AppData2"));
    }

    #[test]
    fn appdata_is_skipped_by_its_name_only_directly_inside_the_indexed_folder() {
        let at_top = if cfg!(windows) {
            Rules::SkipContents
        } else {
            Rules::Read
        };
        assert_eq!(folder_rules("AppData", Some("dilip"), true), at_top);
        assert_eq!(folder_rules("appdata", Some("mobile"), false), Rules::Read);
        assert_eq!(folder_rules("AppData", Some("dilip"), false), Rules::Read);
        assert_eq!(rules_at(Path::new("/home/someone/AppData"), true), at_top);
        assert_eq!(
            rules_at(Path::new("/home/someone/Documents/app/AppData"), false),
            Rules::Read
        );
    }

    #[test]
    fn a_long_path_is_written_as_windows_reads_one_past_260_characters() {
        let long = "x".repeat(250);
        assert_eq!(
            extended_length(r"C:\Users\someone\a.txt"),
            r"C:\Users\someone\a.txt"
        );
        assert_eq!(
            extended_length(&format!(r"C:\Users/{long}")),
            format!(r"\\?\C:\Users\{long}")
        );
        assert_eq!(
            extended_length(&format!(r"\\server\share\{long}")),
            format!(r"\\?\UNC\server\share\{long}")
        );
        assert_eq!(
            extended_length(&format!(r"\\?\C:\{long}")),
            format!(r"\\?\C:\{long}")
        );
    }

    #[test]
    fn a_folder_is_read_by_its_name_unless_a_rule_skips_it() {
        assert_eq!(
            rules_at(Path::new("/home/someone/Documents"), true),
            Rules::Read
        );
        assert_eq!(
            rules_at(Path::new("/home/someone/.git"), true),
            Rules::SkipContents
        );
        assert_eq!(
            rules_at(Path::new("/home/someone/Library/Caches"), false),
            Rules::SkipContents
        );
    }
}
