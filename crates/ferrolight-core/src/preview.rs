//! What the Preview beside the Results shows of one app, file or folder
//! (ADR 0012), and the only place in the core that reads what a file holds: the
//! index never opens one.

use std::fs::{self, File, Metadata};
use std::io::{self, Read};
use std::path::Path;

use crate::disk::{self, attributes};
use crate::files::seconds;
use crate::names::{class_of, AUDIO, DOCUMENT, IMAGE, VIDEO};

/// The most that is read of a file.
const MOST_READ: u64 = 16 * 1024;

/// The documents whose text is shown as written; every other document, and
/// every image, video and sound, gets a picture even if it holds text.
const TEXT_DOCUMENTS: &[&str] = &["csv", "markdown", "md", "tsv", "txt"];

/// Shortcuts, which can name a file or an icon on another computer: making a
/// picture of one, Windows could sign in to that computer.
const SHORTCUTS: &[&str] = &["lnk", "url"];

/// What the Preview shows in its large part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shows {
    /// The first lines of the file.
    Text(String),
    /// The picture the operating system makes of it, or its icon if it has none.
    Picture,
    /// Its icon. The operating system must not be asked for a picture, as
    /// that could download the file.
    Icon,
}

/// What the Preview of an app, file or folder shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    pub shows: Shows,
    /// Its size in bytes; `None` for a folder and for a package, which is one.
    pub size: Option<u64>,
    /// When it last changed, in seconds since 1970.
    pub modified: Option<i64>,
    /// Whether it is no longer there. False when that is not known, as for a
    /// file on another computer.
    pub is_gone: bool,
}

/// What the Preview of the app, file or folder at `path` shows. Reads the disk,
/// so it can take long on a slow one. A link is not followed, a file that is not
/// downloaded is never opened, on Windows no other computer is reached, and
/// nothing read is kept.
pub fn preview(path: &Path) -> Preview {
    // The thread is the interface's, so it is left as it was.
    let mode = disk::expose_placeholders();
    let preview = look(path);
    disk::restore_placeholders(mode);
    preview
}

fn look(path: &Path) -> Preview {
    let nothing = Preview {
        shows: Shows::Icon,
        size: None,
        modified: None,
        is_gone: false,
    };
    if !disk::is_on_this_computer(path) {
        return nothing;
    }
    // On Windows even asking a file for its size opens it, so its folder's
    // listing is asked first.
    if let Some(listed) = disk::listed(path).filter(|listed| not_downloaded(listed.attributes)) {
        let is_folder = listed.attributes & attributes::DIRECTORY != 0;
        return Preview {
            shows: Shows::Icon,
            size: (!is_folder).then_some(listed.size),
            modified: Some(listed.modified),
            is_gone: false,
        };
    }
    // Of a link itself, never of what it leads to: following it could reach
    // another computer, and on Windows sign in to it, with nothing opened.
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) => {
            return Preview {
                is_gone: error.kind() == io::ErrorKind::NotFound,
                ..nothing
            }
        }
    };
    Preview {
        shows: shows(path, &metadata),
        size: metadata.is_file().then_some(metadata.len()),
        modified: metadata.modified().ok().map(seconds),
        is_gone: false,
    }
}

fn shows(path: &Path, metadata: &Metadata) -> Shows {
    if not_downloaded(marks(metadata)) {
        return Shows::Icon;
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let name = name.to_lowercase();
    let extension = name.rsplit_once('.').map_or("", |(_, extension)| extension);
    if metadata.is_dir() {
        // Windows knows no packages, and a folder there can name an icon anywhere.
        return if cfg!(not(windows)) && disk::is_package(&name) && extension != "app" {
            Shows::Picture
        } else {
            Shows::Icon
        };
    }
    // A link is not followed, and opening a pipe would wait until something
    // writes to it.
    if !metadata.is_file() || metadata.len() == 0 || SHORTCUTS.contains(&extension) {
        return Shows::Icon;
    }
    let has_picture = matches!(class_of(name.as_bytes()), IMAGE | VIDEO | AUDIO | DOCUMENT);
    if has_picture && !TEXT_DOCUMENTS.contains(&extension) {
        return Shows::Picture;
    }
    match start(path) {
        Ok(bytes) => match text(&bytes, metadata.len() > MOST_READ) {
            Some(text) if text.trim().is_empty() => Shows::Icon,
            // So that its end is not taken for the file's.
            Some(text) if metadata.len() > MOST_READ => Shows::Text(text + "…"),
            Some(text) => Shows::Text(text),
            // A file of a type not known here could, like a shortcut, name an
            // icon on another computer.
            None if cfg!(windows) => Shows::Icon,
            None => Shows::Picture,
        },
        Err(_) => Shows::Icon,
    }
}

/// The first [`MOST_READ`] bytes of the file at `path`.
fn start(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    File::open(path)?.take(MOST_READ).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// `bytes` as text: UTF-8, or UTF-16 after a byte order mark, with no zero
/// character; `None` if they are not. When they were `cut` from a longer file,
/// a character the cut fell in is left out.
fn text(bytes: &[u8], cut: bool) -> Option<String> {
    let text = match bytes {
        [0xFF, 0xFE, rest @ ..] => utf_16(rest, cut, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => utf_16(rest, cut, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => utf_8(rest, cut),
        _ => utf_8(bytes, cut),
    }?;
    (!text.contains('\0')).then_some(text)
}

fn utf_8(bytes: &[u8], cut: bool) -> Option<String> {
    let whole = match std::str::from_utf8(bytes) {
        Ok(_) => bytes,
        Err(error) if cut && error.error_len().is_none() => &bytes[..error.valid_up_to()],
        Err(_) => return None,
    };
    String::from_utf8(whole.to_vec()).ok()
}

fn utf_16(bytes: &[u8], cut: bool, unit: fn([u8; 2]) -> u16) -> Option<String> {
    let pairs = bytes.chunks_exact(2);
    if !pairs.remainder().is_empty() && !cut {
        return None;
    }
    let mut units: Vec<u16> = pairs.map(|pair| unit([pair[0], pair[1]])).collect();
    // The first half of a character written as two units.
    if cut && matches!(units.last(), Some(0xD800..=0xDBFF)) {
        units.pop();
    }
    String::from_utf16(&units).ok()
}

/// The marks the operating system keeps on a file: macOS' file flags, or
/// Windows' file attributes.
#[cfg(target_os = "macos")]
fn marks(metadata: &Metadata) -> u32 {
    std::os::macos::fs::MetadataExt::st_flags(metadata)
}

#[cfg(not(target_os = "macos"))]
fn marks(metadata: &Metadata) -> u32 {
    disk::file_attributes(metadata)
}

/// Whether a file with these [`marks`] is not all on the computer, so reading
/// it would download it.
fn not_downloaded(marks: u32) -> bool {
    /// `SF_DATALESS` in macOS' sys/stat.h.
    #[cfg(target_os = "macos")]
    const ELSEWHERE: u32 = 0x4000_0000;
    #[cfg(not(target_os = "macos"))]
    const ELSEWHERE: u32 =
        attributes::OFFLINE | attributes::RECALL_ON_OPEN | attributes::RECALL_ON_DATA_ACCESS;
    marks & ELSEWHERE != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_marks_of_a_file_kept_elsewhere_count() {
        #[cfg(target_os = "macos")]
        let (elsewhere, here) = ([0x4000_0000], [0, 0x20, 0x8000]);
        #[cfg(not(target_os = "macos"))]
        let (elsewhere, here) = ([0x1000, 0x4_0000, 0x40_0000], [0, 0x20, 0x8_0000]);

        assert!(elsewhere.into_iter().all(not_downloaded));
        assert!(!here.into_iter().any(not_downloaded));
    }
}
