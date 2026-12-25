//! What a Preview shows for real files and folders on disk (ADR 0012).

mod support;

use std::fs;

use ferrolight_core::{preview, Preview, Shows};

use crate::support::TempFolder;

/// The Preview of a file named `name` that holds `bytes`.
fn of(name: &str, bytes: &[u8]) -> Preview {
    let folder = TempFolder::new("preview");
    let path = folder.file(name);
    fs::write(&path, bytes).unwrap();
    preview(&path)
}

/// What a file that is not text, and not of a type known to have a picture,
/// shows: on Windows some such types can name an icon on another computer.
const UNKNOWN: Shows = if cfg!(windows) {
    Shows::Icon
} else {
    Shows::Picture
};

fn text(text: &str) -> Shows {
    Shows::Text(text.to_string())
}

#[test]
fn code_shows_its_text() {
    let shown = of("a.rs", b"fn main() {}");

    assert_eq!(shown.shows, text("fn main() {}"));
    assert_eq!(shown.size, Some(12));
    assert!(shown
        .modified
        .is_some_and(|seconds| seconds > 1_700_000_000));
}

#[test]
fn markdown_and_csv_show_their_text_although_they_are_documents() {
    for name in ["a.md", "a.MARKDOWN", "a.csv", "a.tsv", "a.txt"] {
        assert_eq!(of(name, b"# One, two").shows, text("# One, two"), "{name}");
    }
}

#[test]
fn an_svg_and_an_rtf_get_a_picture_although_they_hold_text() {
    for name in ["a.svg", "a.rtf", "a.PDF"] {
        assert_eq!(of(name, b"<svg/>").shows, Shows::Picture, "{name}");
    }
}

#[test]
fn a_file_with_a_zero_byte_is_not_text() {
    for name in ["a.bin", "a.scf", "a.library-ms"] {
        assert_eq!(of(name, b"one\0two").shows, UNKNOWN, "{name}");
    }
}

#[test]
fn bytes_that_are_not_utf_8_are_not_text() {
    assert_eq!(of("a.log", &[0x63, 0xE9, 0x20]).shows, UNKNOWN);
}

#[test]
fn utf_16_with_a_mark_is_text_in_both_byte_orders() {
    let units: Vec<u16> = "\u{FEFF}Añ 😀".encode_utf16().collect();
    let little: Vec<u8> = units.iter().flat_map(|unit| unit.to_le_bytes()).collect();
    let big: Vec<u8> = units.iter().flat_map(|unit| unit.to_be_bytes()).collect();

    assert_eq!(of("a.txt", &little).shows, text("Añ 😀"));
    assert_eq!(of("a.txt", &big).shows, text("Añ 😀"));
}

#[test]
fn a_utf_8_mark_is_left_out_of_the_text() {
    assert_eq!(of("a.txt", "\u{FEFF}one".as_bytes()).shows, text("one"));
}

#[test]
fn no_more_than_16_kb_is_shown_and_a_longer_file_is_said_to_go_on() {
    let shown = of("a.txt", &[b'a'; 20_000]);

    assert_eq!(shown.shows, text(&("a".repeat(16_384) + "…")));
    assert_eq!(shown.size, Some(20_000));
    let whole = "a".repeat(16_384);
    assert_eq!(of("a.txt", whole.as_bytes()).shows, text(&whole));
}

#[test]
fn a_character_cut_at_16_kb_is_left_out() {
    let start = "a".repeat(16_383);
    assert_eq!(
        of("a.txt", format!("{start}é").as_bytes()).shows,
        text(&format!("{start}…"))
    );

    let mut broken = b"one ".to_vec();
    broken.push("é".as_bytes()[0]);
    assert_eq!(of("a.txt", &broken).shows, UNKNOWN);
}

#[test]
fn a_utf_16_character_cut_at_16_kb_is_left_out() {
    // The mark and 8,190 letters, then a pair of which only half fits.
    let start = "a".repeat(8_190);
    let bytes: Vec<u8> = format!("\u{FEFF}{start}😀")
        .encode_utf16()
        .flat_map(u16::to_le_bytes)
        .collect();

    assert_eq!(of("a.txt", &bytes).shows, text(&format!("{start}…")));
}

#[test]
fn an_empty_file_gets_an_icon() {
    let shown = of("a.txt", b"");

    assert_eq!((shown.shows, shown.size), (Shows::Icon, Some(0)));
}

#[test]
fn a_file_of_only_blank_lines_gets_an_icon() {
    assert_eq!(of("a.txt", b" \n\t\r\n").shows, Shows::Icon);
}

/// Making a picture of one, Windows could reach the computer it names.
#[test]
fn a_shortcut_gets_an_icon() {
    for name in ["a.lnk", "a.URL"] {
        assert_eq!(of(name, b"L\0").shows, Shows::Icon, "{name}");
        assert_eq!(of(name, b"[InternetShortcut]").shows, Shows::Icon, "{name}");
    }
}

#[cfg(windows)]
#[test]
fn a_file_on_another_computer_gets_an_icon_and_is_not_asked_for() {
    // This computer's own share: were it asked for, the file would be found.
    let folder = TempFolder::new("preview-share");
    let path = folder.file("a.txt");
    fs::write(&path, b"one").unwrap();
    let local = path.to_str().unwrap();
    let share = format!(r"\\localhost\{}${}", &local[..1], &local[2..]);

    let shown = preview(std::path::Path::new(&share));

    assert_eq!(
        (shown.shows, shown.size, shown.modified),
        (Shows::Icon, None, None)
    );
}

#[test]
fn a_file_that_is_there_is_not_gone() {
    assert!(!of("there.bin", &[0, 1]).is_gone);
}

#[test]
fn a_missing_file_gets_an_icon_and_is_said_to_be_gone() {
    let folder = TempFolder::new("preview-missing");

    let shown = preview(&folder.at("gone.txt"));

    assert_eq!(
        shown,
        Preview {
            shows: Shows::Icon,
            size: None,
            modified: None,
            is_gone: true
        }
    );
}

#[test]
fn a_folder_and_an_app_get_an_icon_and_no_size() {
    let folder = TempFolder::new("preview-folders");
    for name in ["Notes", "A.app"] {
        let shown = preview(&folder.folder(name));

        assert_eq!((shown.shows, shown.size), (Shows::Icon, None), "{name}");
        assert!(shown.modified.is_some(), "{name}");
    }
}

#[test]
fn another_package_gets_a_picture_and_no_size() {
    let folder = TempFolder::new("preview-package");

    let shown = preview(&folder.folder("A.pages"));

    // Windows knows no packages: it is a folder there, like any other.
    let shows = if cfg!(windows) {
        Shows::Icon
    } else {
        Shows::Picture
    };
    assert_eq!((shown.shows, shown.size), (shows, None));
}

/// Following a link could reach another computer, and on Windows sign in to it,
/// only because the link was selected.
#[test]
fn a_link_gets_an_icon_and_is_not_followed() {
    #[cfg(unix)]
    use std::os::unix::fs::symlink;
    #[cfg(windows)]
    use std::os::windows::fs::symlink_file as symlink;
    let folder = TempFolder::new("preview-link");
    let target = folder.file("a.txt");
    fs::write(&target, b"one").unwrap();
    let link = folder.at("link.txt");
    if cfg!(windows) && symlink(&target, &link).is_err() {
        return; // Windows lets only some accounts make links.
    } else if cfg!(unix) {
        symlink(&target, &link).unwrap();
    }

    let shown = preview(&link);

    assert_eq!((shown.shows, shown.size), (Shows::Icon, None));
}

#[cfg(unix)]
#[test]
fn a_file_that_may_not_be_read_gets_an_icon() {
    use std::os::unix::fs::PermissionsExt;
    let folder = TempFolder::new("preview-unreadable");
    let path = folder.file("a.txt");
    fs::write(&path, b"one").unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    if fs::read(&path).is_ok() {
        return; // The administrator reads every file.
    }

    assert_eq!(preview(&path).shows, Shows::Icon);
}

#[cfg(unix)]
#[test]
fn a_pipe_gets_an_icon() {
    use std::sync::mpsc;
    use std::time::Duration;
    let folder = TempFolder::new("preview-pipe");
    let path = folder.at("pipe.txt");
    let made = std::process::Command::new("mkfifo").arg(&path).status();
    assert!(made.unwrap().success());

    // Opening a pipe nobody writes to waits for ever.
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || sender.send(preview(&path)));
    let shown = receiver.recv_timeout(Duration::from_secs(5)).unwrap();

    assert_eq!(shown.shows, Shows::Icon);
}

#[cfg(windows)]
#[test]
fn an_offline_file_gets_an_icon_with_its_details() {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::{SetFileAttributesW, FILE_ATTRIBUTE_OFFLINE};
    let folder = TempFolder::new("preview-offline");
    let path = folder.file("a.txt");
    fs::write(&path, b"one").unwrap();
    let online = preview(&path);
    assert_eq!(online.shows, text("one"));
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    // SAFETY: `wide` is a NUL-terminated path.
    assert_ne!(
        unsafe { SetFileAttributesW(wide.as_ptr(), FILE_ATTRIBUTE_OFFLINE) },
        0
    );

    let shown = preview(&path);

    assert_eq!(shown.shows, Shows::Icon);
    assert_eq!((shown.size, shown.modified), (Some(3), online.modified));
}
