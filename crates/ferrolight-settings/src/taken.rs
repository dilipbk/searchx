//! The Keywords and hotkeys something in Ferrolight has already, so that no two
//! things have the same (ADR 0020).

use ferrolight_core::same_keyword;

use crate::{hotkey, Settings};

/// What is taken, and by what.
#[derive(Debug, Clone, Default)]
pub(crate) struct Taken {
    /// Each Keyword and the name of what has it.
    keywords: Vec<(String, String)>,
    /// Each hotkey and what is said of it, such as "already shows Ferrolight".
    hotkeys: Vec<(String, String)>,
}

impl Taken {
    /// The hotkeys of Ferrolight itself in `settings`.
    pub fn by_ferrolight(settings: &Settings) -> Taken {
        let mut taken = Taken::default();
        for (keys, does) in [
            (&settings.hotkey, "already shows Ferrolight"),
            (
                &settings.clipboard_hotkey,
                "already shows the clipboard history",
            ),
            (&settings.windows_hotkey, "already shows your open windows"),
        ] {
            if !keys.is_empty() {
                taken.hotkeys.push((keys.clone(), does.to_string()));
            }
        }
        taken
    }

    /// Takes the Keyword and the hotkey of what is called `name`.
    pub fn add(&mut self, name: &str, keyword: Option<&str>, hotkey: Option<&str>) {
        if let Some(keyword) = keyword {
            self.keywords.push((keyword.to_string(), name.to_string()));
        }
        if let Some(hotkey) = hotkey {
            let used = format!("is already used by {name}");
            self.hotkeys.push((hotkey.to_string(), used));
        }
    }

    /// `keyword` without the space around it, `None` if nothing is left; or why
    /// it cannot be used.
    pub fn free_keyword(&self, keyword: Option<String>) -> Result<Option<String>, String> {
        let keyword = keyword.as_deref().unwrap_or_default().trim();
        if keyword.is_empty() {
            return Ok(None);
        }
        if !keyword.starts_with(char::is_alphabetic)
            || keyword.contains(|c: char| c.is_whitespace() || c.is_control())
        {
            return Err("the keyword must be one word that starts with a letter".to_string());
        }
        let mut taken = self.keywords.iter();
        match taken.find(|(theirs, _)| same_keyword(theirs, keyword)) {
            Some((_, name)) => Err(format!("the keyword {keyword} is already used by {name}")),
            None => Ok(Some(keyword.to_string())),
        }
    }

    /// `hotkey` written one way, `None` if it is blank; or why it cannot be used.
    pub fn free_hotkey(&self, hotkey: Option<String>) -> Result<Option<String>, String> {
        let hotkey = hotkey.as_deref().unwrap_or_default().trim();
        if hotkey.is_empty() {
            return Ok(None);
        }
        let keys = hotkey::normalize(hotkey).map_err(|reason| match reason.split_once(' ') {
            // Said of a setting whose name stands before it, and here nothing does.
            Some(("needs" | "must", _)) => format!("the hotkey {reason}"),
            _ => reason,
        })?;
        match self.clash(&keys) {
            Some(reason) => Err(reason),
            None => Ok(Some(keys)),
        }
    }

    /// Why `keys`, written one way, cannot be used by anything else, if so.
    pub fn clash(&self, keys: &str) -> Option<String> {
        let (_, does) = self.hotkeys.iter().find(|(theirs, _)| theirs == keys)?;
        Some(format!("{keys} {does}; choose other keys"))
    }
}
