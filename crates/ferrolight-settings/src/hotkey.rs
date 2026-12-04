//! The hotkey: modifier keys and one key, joined with `+`, written one way.

/// The modifier keys in the order they are written, as this operating system
/// names them: Control, Option, Shift and Command on macOS, and Ctrl, Alt,
/// Shift and Super elsewhere.
#[cfg(target_os = "macos")]
pub(crate) const MODIFIERS: [&str; 4] = ["Control", "Option", "Shift", "Command"];
#[cfg(not(target_os = "macos"))]
pub(crate) const MODIFIERS: [&str; 4] = ["Ctrl", "Alt", "Shift", "Super"];

/// The highest function key a hotkey can use.
const LAST_FUNCTION_KEY: u8 = 20;

/// The hotkey before one is chosen: Option and Space on macOS, Alt and Space
/// elsewhere.
pub(crate) fn default_hotkey() -> String {
    format!("{}+Space", MODIFIERS[1])
}

/// `text` written one way: each modifier key named as this operating system
/// names it, in the order of [`MODIFIERS`], then the key. Any name for a
/// modifier is understood (`Cmd`, `Command`, `Super`, `Win` and `Meta` are one
/// key; `Option`, `Opt` and `Alt` another), in any case and with spaces
/// around the `+`. The key is Space, a letter, a digit, or F1 to F20; only a
/// function key can be used without a modifier, since any other key alone
/// would be taken from typing. The reason when it cannot be used.
pub(crate) fn normalize(text: &str) -> Result<String, String> {
    let parts: Vec<&str> = text.split('+').map(str::trim).collect();
    let Some((key, modifiers)) = parts.split_last() else {
        return Err(empty());
    };
    let mut held = [false; MODIFIERS.len()];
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
                    MODIFIERS.join(", ")
                ))
            }
        };
        if held[index] {
            return Err(format!("{} is written twice", MODIFIERS[index]));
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
            MODIFIERS[1]
        ));
    }
    let mut written: Vec<&str> = MODIFIERS
        .iter()
        .zip(held)
        .filter(|(_, held)| *held)
        .map(|(name, _)| *name)
        .collect();
    written.push(&key);
    Ok(written.join("+"))
}

/// The reason for a hotkey with a part missing.
fn empty() -> String {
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
