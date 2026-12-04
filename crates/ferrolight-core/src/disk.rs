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
    pub unreadable_folders: AtomicUsize,
    pub non_unicode_names: AtomicUsize,
}

impl<'a> Reader<'a> {
    pub fn new(root: &Path, excluded: &'a [PathBuf], cancel: &'a AtomicBool) -> Self {
        Self {
            device: fs::metadata(root)
                .ok()
                .and_then(|metadata| device(&metadata)),
            cancel,
            excluded,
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
        // The names of what is excluded directly inside this folder; rarely any.
        let excluded_here: Vec<&OsStr> = self
            .excluded
            .iter()
            .filter(|excluded| excluded.parent() == Some(path))
            .filter_map(|excluded| excluded.file_name())
            .collect();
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
            // A folder on another device is not entered.
            let on_other_device = self.device.is_some() && device(&metadata) != self.device;
            let contents = if is_folder && !on_other_device {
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
            listed.par_iter_mut().for_each(|scanned| {
                if matches!(scanned.contents, Contents::NotListed) {
                    let rules = folder_rules(&scanned.name, folder_name);
                    scanned.contents = self.contents(&path.join(&scanned.name), rules, true);
                }
            });
        }
        Contents::Listed(listed)
    }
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
/// read. A package never gets here: it is a file Item.
pub(crate) fn folder_rules(name: &str, parent: Option<&str>) -> Rules {
    let skipped = name.starts_with('.')
        || DEPENDENCY_AND_BUILD_FOLDERS.contains(&name)
        || (parent == Some("Library") && LIBRARY_FOLDERS.contains(&name));
    if skipped {
        Rules::SkipContents
    } else {
        Rules::Read
    }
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

#[cfg(unix)]
fn device(metadata: &fs::Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    Some(metadata.dev())
}

#[cfg(not(unix))]
fn device(_metadata: &fs::Metadata) -> Option<u64> {
    None
}
