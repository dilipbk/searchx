//! The hotkey: modifier keys and one key, joined with `+`, written one way.

/// How an operating system names the four modifier keys and in what order it
/// writes them. The names are in a fixed order, Control, Option or Alt, Shift,
/// then Command or the Windows key, whatever the system calls them; `order`
/// lists them, by that position, as the system writes them.
pub(crate) struct Spelling {
    pub(crate) names: [&'static str; 4],
    pub(crate) order: [usize; 4],
}

/// macOS: Control, Option, Shift and Command, written in that order.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) const MAC: Spelling = Spelling {
    names: ["Control", "Option", "Shift", "Command"],
    order: [0, 1, 2, 3],
};

/// Windows: Ctrl, Alt, Shift and the Windows key, named Win and written first,
/// as Windows writes its own shortcuts ("Win+Alt+Space").
#[cfg_attr(not(windows), allow(dead_code))]
pub(crate) const WINDOWS: Spelling = Spelling {
    names: ["Ctrl", "Alt", "Shift", "Win"],
    order: [3, 0, 1, 2],
};

/// Linux and the rest: Ctrl, Alt, Shift and Super, written in that order.
#[cfg_attr(any(target_os = "macos", windows), allow(dead_code))]
pub(crate) const OTHER: Spelling = Spelling {
    names: ["Ctrl", "Alt", "Shift", "Super"],
    order: [0, 1, 2, 3],
};

/// This operating system's spelling.
#[cfg(target_os = "macos")]
pub(crate) const SPELLING: Spelling = MAC;
#[cfg(windows)]
pub(crate) const SPELLING: Spelling = WINDOWS;
#[cfg(not(any(target_os = "macos", windows)))]
pub(crate) const SPELLING: Spelling = OTHER;

impl Spelling {
    /// The modifier keys' names in the order they are written.
    pub(crate) fn written(&self) -> Vec<&'static str> {
        self.order.iter().map(|&at| self.names[at]).collect()
    }
}

/// The highest function key a hotkey can use.
const LAST_FUNCTION_KEY: u8 = 20;

/// The hotkey before one is chosen: Option and Space on macOS, Alt and Space
/// elsewhere.
pub(crate) fn default_hotkey() -> String {
    format!("{}+Space", SPELLING.names[1])
}

/// `text` written one way: each modifier key named as this operating system
/// names it, in the order it writes them (see [`Spelling`]), then the key. Any name for a
/// modifier is understood (`Cmd`, `Command`, `Super`, `Win` and `Meta` are one
/// key; `Option`, `Opt` and `Alt` another), in any case and with spaces
/// around the `+`. The key is Space, a letter, a digit, or F1 to F20; only a
/// function key can be used without a modifier, since any other key alone
/// would be taken from typing. The reason when it cannot be used.
pub(crate) fn normalize(text: &str) -> Result<String, String> {
    normalize_as(text, &SPELLING)
}

/// [`normalize`] with `spelling`, so each system's spelling is tested on any.
pub(crate) fn normalize_as(text: &str, spelling: &Spelling) -> Result<String, String> {
    let parts: Vec<&str> = text.split('+').map(str::trim).collect();
    let Some((key, modifiers)) = parts.split_last() else {
        return Err(empty());
    };
    let mut held = [false; 4];
    for modifier in modifiers {
        let index = match modifier.to_lowercase().as_str() {
            "control" | "ctrl" => 0,
            "option" | "opt" | "alt" => 1,
            "shift" => 2,
            "command" | "cmd" | "super" | "win" | "windows" | "meta" => 3,
            "" => return Err(empty()),
            _ => {
                return Err(format!(
                    "\"{modifier}\" is not a modifier key; use {}",
                    spelling.written().join(", ")
                ))
            }
        };
        if held[index] {
            return Err(format!("{} is written twice", spelling.names[index]));
        }
        held[index] = true;
    }
    if key.is_empty() {
        return Err(empty());
    }
    let (key, function) = key_name(key).ok_or_else(|| {
        format!("\"{key}\" cannot be used as the hotkey's key; use Space, a letter, a digit or F1 to F{LAST_FUNCTION_KEY}")
    })?;
    if !function && !held.contains(&true) {
        return Err(format!(
            "needs a modifier key, such as {}+{key}, unless the key is F1 to F{LAST_FUNCTION_KEY}",
            spelling.names[1]
        ));
    }
    let mut written: Vec<&str> = spelling
        .order
        .iter()
        .filter(|&&at| held[at])
        .map(|&at| spelling.names[at])
        .collect();
    written.push(&key);
    Ok(written.join("+"))
}

/// The reason for a hotkey with a part missing.
fn empty() -> String {
    // The default is this system's, whatever spelling is being read.
    format!(
        "must be modifier keys and one key, joined with +, such as \"{}\"",
        default_hotkey()
    )
}

/// The hotkey's key written one way, and whether it is a function key; `None`
/// if it cannot be used.
fn key_name(key: &str) -> Option<(String, bool)> {
    let lower = key.to_lowercase();
    if lower == "space" {
        return Some(("Space".to_string(), false));
    }
    let mut chars = lower.chars();
    if let (Some(only), None) = (chars.next(), chars.next()) {
        return only
            .is_ascii_alphanumeric()
            .then(|| (only.to_ascii_uppercase().to_string(), false));
    }
    let number: u8 = lower.strip_prefix('f')?.parse().ok()?;
    (1..=LAST_FUNCTION_KEY)
        .contains(&number)
        .then(|| (format!("F{number}"), true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_names_the_windows_key_win_and_writes_it_first() {
        assert_eq!(
            normalize_as("alt+super+space", &WINDOWS).unwrap(),
            "Win+Alt+Space"
        );
        assert_eq!(
            normalize_as("Shift+Alt+Space", &WINDOWS).unwrap(),
            "Alt+Shift+Space"
        );
        assert_eq!(
            normalize_as("shift + ctrl + cmd + alt + k", &WINDOWS).unwrap(),
            "Win+Ctrl+Alt+Shift+K"
        );
        assert_eq!(normalize_as("Windows+F5", &WINDOWS).unwrap(), "Win+F5");
        assert_eq!(WINDOWS.written(), ["Win", "Ctrl", "Alt", "Shift"]);
    }

    #[test]
    fn the_mac_and_linux_keep_their_names_and_order() {
        assert_eq!(
            normalize_as("win+alt+space", &MAC).unwrap(),
            "Option+Command+Space"
        );
        assert_eq!(
            normalize_as("win+alt+space", &OTHER).unwrap(),
            "Alt+Super+Space"
        );
    }

    #[test]
    fn a_modifier_written_twice_is_named_as_the_system_names_it() {
        assert_eq!(
            normalize_as("super+win+space", &WINDOWS).unwrap_err(),
            "Win is written twice"
        );
    }
}
