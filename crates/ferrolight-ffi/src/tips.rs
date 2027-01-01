//! The Tips the Preview shows while no Result is selected, and which comes next
//! (ADR 0013). Their order is fixed; which was shown last is kept only while
//! Ferrolight runs.
//!
//! Keys and names are those of the operating system the core is built for:
//! macOS', or Windows', which Linux shares until its own design session.

use std::sync::{Mutex, PoisonError};

use ferrolight_core::same_keyword;
use ferrolight_settings::Settings as Values;

/// The sign Flick holds up for a Tip, as a `FERROLIGHT_TIP_SIGN_` code.
pub(crate) const SIGN_NONE: u32 = 0;
pub(crate) const SIGN_SLASH: u32 = 1;
pub(crate) const SIGN_EQUALS: u32 = 2;
pub(crate) const SIGN_PERCENT: u32 = 3;
pub(crate) const SIGN_COIN: u32 = 4;
pub(crate) const SIGN_CLOCK: u32 = 5;
pub(crate) const SIGN_INITIALS: u32 = 6;
pub(crate) const SIGN_MENU: u32 = 7;
pub(crate) const SIGN_NUMBER: u32 = 8;
pub(crate) const SIGN_CLIPBOARD: u32 = 9;
pub(crate) const SIGN_STAR: u32 = 10;
pub(crate) const SIGN_TAB: u32 = 11;
pub(crate) const SIGN_EYE: u32 = 12;
pub(crate) const SIGN_KEYWORD: u32 = 13;
pub(crate) const SIGN_HOTKEY: u32 = 14;
pub(crate) const SIGN_SNIPPET: u32 = 15;
pub(crate) const SIGN_WINDOW: u32 = 16;

const MAC: bool = cfg!(target_os = "macos");

/// `mac` on macOS, `other` elsewhere.
const fn on(mac: &'static str, other: &'static str) -> &'static str {
    if MAC {
        mac
    } else {
        other
    }
}

/// One Tip: its title, its text and the `SIGN_` code of what Flick holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Tip {
    pub(crate) title: &'static str,
    pub(crate) text: &'static str,
    pub(crate) sign: u32,
    /// Shown only while what it is about is switched on.
    needs: Needs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Needs {
    Nothing,
    ClipboardHistory,
    ExchangeRates,
    /// The Quicklink that searches Google by the Keyword `g`.
    GoogleByG,
}

const fn tip(title: &'static str, text: &'static str, sign: u32) -> Tip {
    Tip {
        title,
        text,
        sign,
        needs: Needs::Nothing,
    }
}

/// Every Tip, in the order they are shown.
const TIPS: [Tip; 17] = [
    tip(
        "Narrow with /",
        "Type / to see what you can search alone, then press Tab. Typing clip, app or file works too.",
        SIGN_SLASH,
    ),
    Tip {
        needs: Needs::GoogleByG,
        ..tip(
            "Search a site",
            "Type g, a space and your words to search Google. Type /ql for every Quicklink.",
            SIGN_KEYWORD,
        )
    },
    tip(
        "Sums you did before",
        "Type = to bring back past calculations, newest first. Enter copies the answer again.",
        SIGN_EQUALS,
    ),
    tip(
        "Answers in the field",
        "Type 120 + 15% and 138 appears in the field as you type. Enter copies it.",
        SIGN_PERCENT,
    ),
    Tip {
        needs: Needs::ExchangeRates,
        ..tip(
            "Money and measures",
            "Try 100 usd in npr or 5 km in mi. Exchange rates refresh once a day.",
            SIGN_COIN,
        )
    },
    tip(
        "Time zones and dates",
        "Ask 3pm PST in Kathmandu or days until 25 dec.",
        SIGN_CLOCK,
    ),
    tip(
        "Type the initials",
        "vsc finds Visual Studio Code. Initials work for apps, files and settings.",
        SIGN_INITIALS,
    ),
    tip(
        "More than open",
        on(
            "⌘K lists what else you can do: reveal in Finder, copy the path, open with another app.",
            "Ctrl+K lists what else you can do: reveal in File Explorer, copy the path, open with another app.",
        ),
        SIGN_MENU,
    ),
    tip(
        "Keys of your own",
        on(
            "⌘K gives a Result a Keyword, such as ps for Photoshop, or a hotkey that opens it from any app.",
            "Ctrl+K gives a Result a Keyword, such as ps for Photoshop, or a hotkey that opens it from any app.",
        ),
        SIGN_HOTKEY,
    ),
    tip(
        "Open by number",
        on(
            "Hold ⌘ to see row numbers. ⌘1 to ⌘9 opens that row at once.",
            "Hold Ctrl to see row numbers. Ctrl+1 to Ctrl+9 opens that row at once.",
        ),
        SIGN_NUMBER,
    ),
    Tip {
        needs: Needs::ClipboardHistory,
        ..tip(
            "What you copied earlier",
            on(
                "Type clip, then Tab, to search what you copied. Enter pastes it into the app you were in; ⌥↩ keeps formatting.",
                "Type clip, then Tab, to search what you copied. Enter pastes it into the app you were in; Alt+Enter keeps formatting.",
            ),
            SIGN_CLIPBOARD,
        )
    },
    tip(
        "Text you type often",
        "Save it in Settings as a Snippet, such as an address. Type its name, then Enter pastes it into the app you were in.",
        SIGN_SNIPPET,
    ),
    tip(
        "Back to a window",
        "Type /window to list the windows you have open. Enter takes you to the one you were in before.",
        SIGN_WINDOW,
    ),
    tip(
        on("Your Mac on command", "Your PC on command"),
        "Type lock, sleep or dark mode. Commands run from the same field.",
        SIGN_NONE,
    ),
    tip(
        "It learns your picks",
        "Choose a Result once and it comes first the next time you type the same thing.",
        SIGN_STAR,
    ),
    tip(
        "Tab finishes the word",
        "Grey text after what you typed is your earlier choice. Tab accepts it.",
        SIGN_TAB,
    ),
    tip(
        "Hide this pane",
        on(
            "⌘Y hides or shows the Preview, for a narrower Panel.",
            "Alt+P hides or shows the Preview, for a narrower Panel.",
        ),
        SIGN_EYE,
    ),
];

/// Which Tip was shown last; none until one is.
#[derive(Debug, Default)]
pub(crate) struct Tips {
    last: Mutex<Option<usize>>,
}

impl Tips {
    /// The Tip after the last one shown, wrapping round, leaving out any about
    /// something `settings` switch off.
    pub(crate) fn next(&self, settings: &Values) -> Tip {
        let mut last = self.last.lock().unwrap_or_else(PoisonError::into_inner);
        let first = last.map_or(0, |last| last + 1);
        let index = (first..first + TIPS.len())
            .map(|index| index % TIPS.len())
            .find(|&index| shown(&TIPS[index], settings))
            .expect("the Commands Tip is never left out");
        *last = Some(index);
        TIPS[index]
    }
}

fn shown(tip: &Tip, settings: &Values) -> bool {
    match tip.needs {
        Needs::Nothing => true,
        Needs::ClipboardHistory => settings.keep_clipboard_history == Some(true),
        Needs::ExchangeRates => settings.download_exchange_rates,
        Needs::GoogleByG => settings.quicklinks.iter().any(|link| {
            link.takes_words()
                && link.name == "Google"
                && link
                    .keyword
                    .as_deref()
                    .is_some_and(|keyword| same_keyword(keyword, "g"))
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sign_but_none_is_held_by_exactly_one_tip() {
        let mut signs: Vec<u32> = TIPS.iter().map(|tip| tip.sign).collect();
        signs.sort_unstable();
        assert_eq!(signs, (SIGN_NONE..=SIGN_WINDOW).collect::<Vec<_>>());
    }

    #[test]
    fn no_tip_names_the_keys_of_another_operating_system() {
        let foreign: &[&str] = if MAC {
            &["Ctrl", "Alt", "File Explorer", " PC "]
        } else {
            &["⌘", "⌥", "Finder", " Mac "]
        };
        for tip in TIPS {
            for word in foreign {
                let whole = format!(" {} {} ", tip.title, tip.text);
                assert!(!whole.contains(word), "{:?} names {word}", tip.title);
            }
        }
    }

    #[test]
    fn with_everything_off_every_other_tip_still_comes() {
        let settings = Values {
            keep_clipboard_history: Some(false),
            download_exchange_rates: false,
            quicklinks: Vec::new(),
            ..Values::default()
        };
        let tips = Tips::default();
        let count = 14;
        let shown: Vec<u32> = (0..2 * count).map(|_| tips.next(&settings).sign).collect();
        for off in [SIGN_COIN, SIGN_CLIPBOARD, SIGN_KEYWORD] {
            assert!(!shown.contains(&off));
        }
        assert!(shown.contains(&SIGN_HOTKEY));
        assert_eq!(shown[..count], shown[count..]);
    }
}
