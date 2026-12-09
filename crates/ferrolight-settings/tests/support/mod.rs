//! Helpers shared by the tests of the settings file.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// A folder of its own under the system's temporary folder, removed when dropped.
pub struct TempFolder {
    path: PathBuf,
}

impl TempFolder {
    pub fn new(label: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .subsec_nanos();
        let path = std::env::temp_dir().join(format!(
            "ferrolight-settings-{label}-{}-{}-{nanos}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        TempFolder { path }
    }

    /// A folder holding a settings file with `text` in it.
    pub fn with_settings(label: &str, text: &str) -> Self {
        let folder = TempFolder::new(label);
        fs::write(folder.settings_path(), text).unwrap();
        folder
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn settings_path(&self) -> PathBuf {
        self.path.join("settings.toml")
    }

    /// What the settings file holds now.
    pub fn settings_text(&self) -> String {
        fs::read_to_string(self.settings_path()).unwrap()
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// The hotkey's modifier names as this operating system writes them.
pub fn option() -> &'static str {
    if cfg!(target_os = "macos") {
        "Option"
    } else {
        "Alt"
    }
}

pub fn command() -> &'static str {
    if cfg!(target_os = "macos") {
        "Command"
    } else if cfg!(windows) {
        "Win"
    } else {
        "Super"
    }
}

/// A hotkey as this operating system writes it, from its modifier keys in the
/// order Control, Option or Alt, Shift, Command (as [`control`], [`option`],
/// `"Shift"` and [`command`] name them) and its key: on Windows the Windows
/// key comes first, as Windows writes it ("Win+Alt+Space").
pub fn written(modifiers: &[&str], key: &str) -> String {
    let mut parts: Vec<&str> = modifiers.to_vec();
    if cfg!(windows) {
        if let Some(at) = parts.iter().position(|part| *part == command()) {
            let win = parts.remove(at);
            parts.insert(0, win);
        }
    }
    parts.push(key);
    parts.join("+")
}

pub fn control() -> &'static str {
    if cfg!(target_os = "macos") {
        "Control"
    } else {
        "Ctrl"
    }
}
