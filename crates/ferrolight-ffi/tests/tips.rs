//! The Tips across the boundary: each in turn, wrapping round, leaving out
//! what is switched off, with the keys of the operating system built for.

mod support;

use std::ptr;

use ferrolight_ffi::{
    ferrolight_core_free, ferrolight_core_new, ferrolight_core_next_tip,
    ferrolight_core_set_data_directory, ferrolight_core_set_setting_bool, FerrolightCore,
    FerrolightTip,
};

use crate::support::TempFolder;

const SIGN_NONE: u32 = 0;
const SIGN_SLASH: u32 = 1;
const SIGN_COIN: u32 = 4;
const SIGN_MENU: u32 = 7;
const SIGN_CLIPBOARD: u32 = 9;
const SIGN_STAR: u32 = 10;
const SIGN_EYE: u32 = 12;
const SIGN_KEYWORD: u32 = 13;
const SIGN_HOTKEY: u32 = 14;

/// A Tip as read back: its title, its text and the sign Flick holds.
type Read = (String, String, u32);

fn next(core: *mut FerrolightCore) -> Read {
    let mut tip = std::mem::MaybeUninit::<FerrolightTip>::uninit();
    // SAFETY: `core` is live and `tip` is written before it is read; the text
    // lasts as long as the library.
    unsafe {
        assert!(ferrolight_core_next_tip(core, tip.as_mut_ptr()));
        let tip = tip.assume_init();
        let text = |start: *const u8, len: usize| {
            String::from_utf8(std::slice::from_raw_parts(start, len).to_vec()).unwrap()
        };
        (
            text(tip.title, tip.title_len),
            text(tip.text, tip.text_len),
            tip.sign,
        )
    }
}

fn titles(core: *mut FerrolightCore, count: usize) -> Vec<String> {
    (0..count).map(|_| next(core).0).collect()
}

fn set(core: *mut FerrolightCore, key: &str, on: bool) {
    // SAFETY: `core` is live and `key` outlives the call.
    let code = unsafe { ferrolight_core_set_setting_bool(core, key.as_ptr(), key.len(), on) };
    assert_eq!(code, 0, "{key} is saved");
}

/// A Core keeping its settings in `folder`.
fn core_in(folder: &TempFolder) -> *mut FerrolightCore {
    let core = ferrolight_core_new();
    let path = folder.text();
    // SAFETY: `core` is live and `path` outlives the call.
    assert!(unsafe { ferrolight_core_set_data_directory(core, path.as_ptr(), path.len()) });
    core
}

fn free(core: *mut FerrolightCore) {
    // SAFETY: `core` came from ferrolight_core_new and is freed once.
    unsafe { ferrolight_core_free(core) };
}

const COMMANDS: &str = if cfg!(target_os = "macos") {
    "Your Mac on command"
} else {
    "Your PC on command"
};

/// Every Tip's title, in order, with clipboard history on.
fn all() -> Vec<&'static str> {
    let mut all = vec![
        "Narrow with /",
        "Search a site",
        "Sums you did before",
        "Answers in the field",
        "Money and measures",
        "Time zones and dates",
        "Type the initials",
        "More than open",
        "Keys of your own",
        "Open by number",
        "What you copied earlier",
        COMMANDS,
        "It learns your picks",
        "Tab finishes the word",
        "Hide this pane",
    ];
    // Until Windows can give an Item its keys (#267).
    if !cfg!(target_os = "macos") {
        all.retain(|title| *title != "Keys of your own");
    }
    all
}

#[test]
fn each_tip_comes_in_turn_and_they_wrap_round() {
    let folder = TempFolder::new("tips-order");
    let core = core_in(&folder);
    set(core, "clipboard.keep_history", true);

    let mut twice = all();
    twice.extend(all());
    assert_eq!(titles(core, twice.len()), twice);
    free(core);
}

#[test]
fn each_tip_has_its_text_and_sign() {
    let folder = TempFolder::new("tips-text");
    let core = core_in(&folder);
    set(core, "clipboard.keep_history", true);
    let tips: Vec<Read> = (0..all().len()).map(|_| next(core)).collect();
    let mac = cfg!(target_os = "macos");
    let named = |title: &str| tips.iter().find(|tip| tip.0 == title).unwrap();

    assert_eq!(
        tips[0],
        (
            "Narrow with /".into(),
            "Type / to see what you can search alone, then press Tab. Typing clip, app or file works too."
                .into(),
            SIGN_SLASH
        )
    );
    assert_eq!(
        tips[1],
        (
            "Search a site".into(),
            "Type g, a space and your words to search Google. Type /ql for every Quicklink.".into(),
            SIGN_KEYWORD
        )
    );
    assert_eq!(tips[4].2, SIGN_COIN);
    let menu = if mac {
        "⌘K lists what else you can do: reveal in Finder, copy the path, open with another app."
    } else {
        "Ctrl+K lists what else you can do: reveal in File Explorer, copy the path, open with another app."
    };
    assert_eq!(tips[7], ("More than open".into(), menu.into(), SIGN_MENU));
    let clipboard = if mac {
        "Type clip, then Tab, to search what you copied. Enter pastes it into the app you were in; ⌥↩ keeps formatting."
    } else {
        "Type clip, then Tab, to search what you copied. Enter pastes it into the app you were in; Alt+Enter keeps formatting."
    };
    if mac {
        assert_eq!(
            tips[8],
            (
                "Keys of your own".into(),
                "⌘K gives a Result a Keyword, such as ps for Photoshop, or a hotkey that opens it from any app."
                    .into(),
                SIGN_HOTKEY
            )
        );
    }
    let copied = named("What you copied earlier");
    assert_eq!((copied.1.as_str(), copied.2), (clipboard, SIGN_CLIPBOARD));
    assert_eq!(named(COMMANDS).2, SIGN_NONE, "Flick sleeps");
    assert_eq!(named("It learns your picks").2, SIGN_STAR, "Flick beams");
    let eye = if mac {
        "⌘Y hides or shows the Preview, for a narrower Panel."
    } else {
        "Alt+P hides or shows the Preview, for a narrower Panel."
    };
    assert_eq!(
        *tips.last().unwrap(),
        ("Hide this pane".into(), eye.into(), SIGN_EYE)
    );
}

#[test]
fn what_is_switched_off_is_left_out_from_the_next_tip_on() {
    let folder = TempFolder::new("tips-off");
    let core = core_in(&folder);
    set(core, "privacy.download_exchange_rates", false);

    let mut expected = all();
    expected.retain(|title| *title != "Money and measures" && *title != "What you copied earlier");
    let shown = titles(core, expected.len());

    assert_eq!(shown, expected, "clipboard history is off until chosen");

    set(core, "clipboard.keep_history", true);
    set(core, "privacy.download_exchange_rates", true);
    assert_eq!(titles(core, all().len()), all());
    free(core);
}

#[test]
fn the_quicklink_tip_comes_only_while_g_searches_google() {
    let folder = TempFolder::new("tips-quicklink");
    let shown = |links: &str| {
        std::fs::write(folder.at("settings.toml"), format!("[web]\n{links}")).unwrap();
        let core = core_in(&folder);
        let shown = titles(core, all().len()).contains(&"Search a site".to_string());
        free(core);
        shown
    };
    let link = |name: &str, keyword: &str, address: &str| {
        format!(
            "[[web.quicklinks]]\nname = \"{name}\"\nkeyword = \"{keyword}\"\naddress = \"{address}\"\n"
        )
    };

    assert!(shown(""), "the ones that come with Ferrolight");
    assert!(shown(&link(
        "Google",
        "G",
        "https://www.google.de/search?q={query}"
    )));
    assert!(!shown("quicklinks = []\n"));
    assert!(!shown(&link(
        "Google",
        "goo",
        "https://www.google.com/search?q={query}"
    )));
    assert!(!shown(&link(
        "GitLab",
        "g",
        "https://gitlab.com/search?search={query}"
    )));
    assert!(
        !shown(&link("Google", "g", "https://www.google.com/")),
        "it takes no words"
    );
}

#[test]
fn the_next_tip_follows_the_last_shown_however_it_was_left_out_since() {
    let folder = TempFolder::new("tips-since");
    let core = core_in(&folder);
    set(core, "clipboard.keep_history", true);
    let clipboard = all()
        .iter()
        .position(|title| *title == "What you copied earlier")
        .unwrap();
    assert_eq!(titles(core, clipboard).last().unwrap(), "Open by number");

    set(core, "clipboard.keep_history", false);

    assert_eq!(next(core).0, COMMANDS);
    free(core);
}

#[test]
fn which_was_last_is_not_kept_after_the_core_is_freed() {
    let folder = TempFolder::new("tips-forgotten");
    let core = core_in(&folder);
    titles(core, 3);
    free(core);

    let core = core_in(&folder);
    assert_eq!(next(core).0, "Narrow with /");
    let settings = std::fs::read_to_string(folder.at("settings.toml")).unwrap();
    assert!(!settings.to_lowercase().contains("tip"));
    free(core);
}

#[test]
fn without_a_data_directory_every_default_holds() {
    let core = ferrolight_core_new();

    let mut expected = all();
    expected.retain(|title| *title != "What you copied earlier");
    assert_eq!(titles(core, expected.len()), expected);
    free(core);
}

#[test]
fn null_arguments_are_refused() {
    let core = ferrolight_core_new();
    let mut tip = std::mem::MaybeUninit::<FerrolightTip>::uninit();
    // SAFETY: null is allowed everywhere it is passed.
    unsafe {
        assert!(!ferrolight_core_next_tip(ptr::null_mut(), tip.as_mut_ptr()));
        assert!(!ferrolight_core_next_tip(core, ptr::null_mut()));
    }
    assert_eq!(
        next(core).0,
        "Narrow with /",
        "a refused call moves nothing on"
    );
    free(core);
}
