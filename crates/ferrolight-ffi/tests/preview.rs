//! The Preview across the boundary: what it shows of a path, and whether it is on.

mod support;

use std::{fs, ptr};

use ferrolight_ffi::{
    ferrolight_code_free, ferrolight_code_parts, ferrolight_core_free, ferrolight_core_new,
    ferrolight_core_reset_settings, ferrolight_core_set_data_directory,
    ferrolight_core_set_show_preview, ferrolight_core_settings, ferrolight_core_show_preview,
    ferrolight_preview_contents, ferrolight_preview_free, ferrolight_read_code,
    ferrolight_read_preview, ferrolight_settings_free, ferrolight_settings_refusal,
    ferrolight_write_colour, FerrolightCore, FerrolightPreviewContents,
};

use crate::support::TempFolder;

const ICON: u32 = 0;
const TEXT: u32 = 1;
const PICTURE: u32 = 2;

/// The Preview of the path written as `bytes`: what it shows, its text, its
/// size, whether it has a date, and whether it is gone.
fn read(bytes: &[u8]) -> (u32, String, Option<u64>, bool, bool) {
    // SAFETY: `bytes` outlives the call, and the Preview is freed once, after its
    // text is copied.
    unsafe {
        let preview = ferrolight_read_preview(bytes.as_ptr(), bytes.len());
        assert!(!preview.is_null());
        let mut read = std::mem::zeroed::<FerrolightPreviewContents>();
        assert!(ferrolight_preview_contents(preview, &mut read));
        let text = if read.text.is_null() {
            String::new()
        } else {
            let bytes = std::slice::from_raw_parts(read.text, read.text_len);
            String::from_utf8(bytes.to_vec()).unwrap()
        };
        let shown = (
            read.shows,
            text,
            read.has_size.then_some(read.size),
            read.has_modified && read.modified > 1_700_000_000,
            read.is_gone,
        );
        ferrolight_preview_free(preview);
        shown
    }
}

/// A Core keeping its settings in `folder`.
fn core_in(folder: &TempFolder) -> *mut FerrolightCore {
    let core = ferrolight_core_new();
    let path = folder.text();
    // SAFETY: `core` is live and `path` outlives the call.
    assert!(unsafe { ferrolight_core_set_data_directory(core, path.as_ptr(), path.len()) });
    core
}

fn is_on(core: *const FerrolightCore) -> bool {
    // SAFETY: `core` is null or live.
    unsafe { ferrolight_core_show_preview(core) }
}

fn turn(core: *mut FerrolightCore, on: bool) -> bool {
    // SAFETY: `core` is null or live.
    unsafe { ferrolight_core_set_show_preview(core, on) }
}

fn free(core: *mut FerrolightCore) {
    // SAFETY: `core` came from ferrolight_core_new and is freed once.
    unsafe { ferrolight_core_free(core) };
}

#[test]
fn text_a_picture_and_an_icon_cross_with_their_details() {
    let folder = TempFolder::new("preview");
    for (name, holds) in [("a.rs", "fn é() {}"), ("a.png", "x")] {
        fs::write(folder.at(name), holds).unwrap();
    }
    let at = |name: &str| read(folder.at(name).as_bytes());

    assert_eq!(
        at("a.rs"),
        (TEXT, "fn é() {}".into(), Some(10), true, false)
    );
    assert_eq!(at("a.png"), (PICTURE, String::new(), Some(1), true, false));
    assert_eq!(at(""), (ICON, String::new(), None, true, false), "a folder");
    assert_eq!(at("gone"), (ICON, String::new(), None, false, true));
}

#[test]
fn a_path_that_cannot_be_read_gets_an_icon() {
    let (shows, _, size, has_date, _) = read(b"/tmp/\xFF");
    assert_eq!((shows, size, has_date), (ICON, None, false));
    // SAFETY: a null path is allowed.
    let preview = unsafe { ferrolight_read_preview(ptr::null(), 9) };
    let mut contents = std::mem::MaybeUninit::<FerrolightPreviewContents>::uninit();
    // SAFETY: `preview` is live until freed, once; `contents` is written first.
    unsafe {
        assert!(ferrolight_preview_contents(preview, contents.as_mut_ptr()));
        assert_eq!(contents.assume_init().shows, ICON);
        ferrolight_preview_free(preview);
    }
}

#[test]
fn null_arguments_are_refused() {
    let mut contents = std::mem::MaybeUninit::<FerrolightPreviewContents>::uninit();
    // SAFETY: null is allowed everywhere it is passed.
    unsafe {
        assert!(!ferrolight_preview_contents(
            ptr::null(),
            contents.as_mut_ptr()
        ));
        let preview = ferrolight_read_preview(ptr::null(), 0);
        assert!(!ferrolight_preview_contents(preview, ptr::null_mut()));
        ferrolight_preview_free(preview);
        ferrolight_preview_free(ptr::null_mut());
    }
    assert!(!is_on(ptr::null()));
    assert!(!turn(ptr::null_mut(), true));
}

#[test]
fn it_is_off_at_first_and_stays_as_it_was_left() {
    let folder = TempFolder::new("preview-kept");
    let core = core_in(&folder);
    assert!(!is_on(core));
    assert!(turn(core, true));
    assert!(is_on(core));
    free(core);

    let core = core_in(&folder);
    assert!(is_on(core));
    assert!(turn(core, false));
    free(core);

    let core = core_in(&folder);
    assert!(!is_on(core));
    free(core);
}

#[test]
fn with_a_damaged_settings_file_it_lasts_until_the_app_quits() {
    let folder = TempFolder::new("preview-damaged");
    let file = folder.at("settings.toml");
    let core = core_in(&folder);
    fs::write(&file, "[general\n").unwrap();

    assert!(turn(core, true));

    assert!(is_on(core));
    assert_eq!(fs::read_to_string(&file).unwrap(), "[general\n");
    // SAFETY: the settings are freed once, after they are read.
    unsafe {
        let settings = ferrolight_core_settings(core);
        let mut len = 0;
        let refusal = ferrolight_settings_refusal(settings, &mut len);
        assert!(refusal.is_null() || len == 0, "nothing was refused");
        ferrolight_settings_free(settings);
    }
    assert!(turn(core, false));
    assert!(!is_on(core));
    assert!(turn(core, true));
    free(core);

    let core = core_in(&folder);
    assert!(!is_on(core));
    free(core);
}

#[test]
fn once_the_file_is_mended_the_choice_is_saved_again() {
    let folder = TempFolder::new("preview-mended");
    let file = folder.at("settings.toml");
    fs::write(&file, "[general\n").unwrap();
    let core = core_in(&folder);
    assert!(turn(core, true));
    fs::write(&file, "[general]\n").unwrap();

    assert!(turn(core, false));

    assert!(!is_on(core));
    assert!(fs::read_to_string(&file)
        .unwrap()
        .contains("show_preview = false"));
    free(core);
}

#[test]
fn resetting_the_settings_turns_it_off() {
    let folder = TempFolder::new("preview-reset");
    fs::write(folder.at("settings.toml"), "[general\n").unwrap();
    let core = core_in(&folder);
    assert!(turn(core, true));

    // SAFETY: `core` is live.
    assert!(unsafe { ferrolight_core_reset_settings(core) });

    assert!(!is_on(core));
    free(core);
}

#[test]
fn without_a_data_directory_it_can_still_be_turned_on() {
    let core = ferrolight_core_new();

    assert!(turn(core, true));

    assert!(is_on(core));
    free(core);
}

#[test]
fn a_colour_is_written_in_each_notation() {
    let write = |notation: u32, capacity: usize| {
        let mut bytes = [0; 40];
        // SAFETY: `bytes` has room for the `capacity` it is said to have.
        let len =
            unsafe { ferrolight_write_colour(0xF5A5_2480, notation, bytes.as_mut_ptr(), capacity) };
        String::from_utf8(bytes[..len].to_vec()).unwrap()
    };

    assert_eq!(write(1, 40), "#F5A52480");
    assert_eq!(write(2, 40), "rgb(245 165 36 / 50%)");
    assert_eq!(write(3, 40), "hsl(37 91% 55% / 50%)");
    assert_eq!(write(4, 40), "oklch(78.2% 0.158 72.3 / 50%)");
    assert_eq!(write(1, 8), "", "no room");
    assert_eq!(write(5, 40), "", "no such notation");
    // SAFETY: null is allowed.
    assert_eq!(
        unsafe { ferrolight_write_colour(0, 1, ptr::null_mut(), 40) },
        0
    );
}

/// The parts of `text` as the file named `name`, or as copied code: where each
/// starts, how long it is and its code.
fn code(text: &str, name: Option<&str>) -> Vec<(u32, u32, u32)> {
    let (name, name_len) = name.map_or((ptr::null(), 0), |name| (name.as_ptr(), name.len()));
    // SAFETY: the texts outlive the call, and the parts are copied before they
    // are freed, once.
    unsafe {
        let code = ferrolight_read_code(text.as_ptr(), text.len(), name, name_len);
        let mut count = 9;
        let parts = ferrolight_code_parts(code, &mut count);
        let found = if parts.is_null() {
            assert_eq!(count, 0);
            Vec::new()
        } else {
            let parts = std::slice::from_raw_parts(parts, count).iter();
            parts
                .map(|part| (part.start, part.length, part.kind))
                .collect()
        };
        ferrolight_code_free(code);
        found
    }
}

#[test]
fn the_parts_of_code_cross_in_utf_16_units() {
    let text = "/* 😀 */ let a = \"b\" + 1";
    let parts = [(0, 8, 0), (9, 3, 3), (17, 3, 1), (23, 1, 2)];

    assert_eq!(code(text, Some("/Users/ana/a.swift")), parts);
    assert_eq!(code(text, None), parts, "copied");
    assert_eq!(code(text, Some("a.txt")), [], "no code");
    assert_eq!(
        code(text, Some("")),
        [],
        "a file with no name is not copied code"
    );
    // SAFETY: null is allowed everywhere it is passed.
    unsafe {
        assert!(ferrolight_code_parts(ptr::null(), ptr::null_mut()).is_null());
        ferrolight_code_free(ptr::null_mut());
    }
}
