//! What a clipboard entry is to a person, so the interface can show it with a
//! fitting icon: a link, a colour, a video. Worked out from what was copied
//! whenever an entry is listed, and never stored.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ferrolight_core::FileType;

/// What a clipboard entry is to a person.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum EntryType {
    /// Text that is nothing below, plain or formatted.
    Text,
    /// One web or other address, and nothing else.
    Link,
    /// One email address, and nothing else.
    Email,
    /// One colour as style sheets write it, as `0xRRGGBBAA`.
    Colour(u32),
    /// Text that looks like code. A guess: what is in doubt is text.
    Code,
    /// An image, or image files.
    Image,
    Video,
    Audio,
    Document,
    Folder,
    Archive,
    App,
    /// A file of any other type, or files of several.
    File,
}

/// How much of a text is looked at to tell whether it is code.
const LOOKED_AT_BYTES: usize = 4 * 1024;

/// How long the disk may take to say which copied files are folders, so that
/// one that does not answer never holds up the history.
const FOLDERS_WAIT: Duration = Duration::from_millis(100);

const ARCHIVE_EXTENSIONS: &[&str] = &[
    "7z", "bz2", "gz", "rar", "tar", "tbz2", "tgz", "txz", "xz", "zip", "zst",
];

/// The extension of an app's bundle or program on this system.
const APP_EXTENSION: &str = if cfg!(windows) { "exe" } else { "app" };

/// The names, in lower case, of apps whose text is mostly code. A name with
/// more words after one of these is that app too, as "IntelliJ IDEA Ultimate".
const CODE_APPS: &[&str] = &[
    "alacritty",
    "android studio",
    "bbedit",
    "clion",
    "code",
    "command prompt",
    "cursor",
    "datagrip",
    "ghostty",
    "goland",
    "intellij idea",
    "iterm",
    "iterm2",
    "kitty",
    "nova",
    "phpstorm",
    "powershell",
    "pycharm",
    "rider",
    "rubymine",
    "rustrover",
    "sublime text",
    "terminal",
    "visual studio",
    "vscodium",
    "warp",
    "webstorm",
    "wezterm",
    "windows powershell",
    "windows terminal",
    "windsurf",
    "xcode",
    "zed",
];

/// Words that start a line of code. One counts only with the punctuation code
/// has on the same line, as many start a line of prose too.
const CODE_WORDS: &[&str] = &[
    "async",
    "class",
    "const",
    "def",
    "enum",
    "export",
    "final",
    "fn",
    "for",
    "func",
    "function",
    "if",
    "impl",
    "import",
    "interface",
    "let",
    "mod",
    "namespace",
    "package",
    "private",
    "protected",
    "pub",
    "public",
    "return",
    "static",
    "struct",
    "switch",
    "type",
    "use",
    "using",
    "val",
    "var",
    "void",
    "while",
];

const COMMANDS: &[&str] = &[
    "apt", "brew", "cargo", "cd", "chmod", "cp", "curl", "docker", "dotnet", "gh", "git", "grep",
    "kubectl", "ls", "make", "mkdir", "mv", "node", "npm", "npx", "pip", "pnpm", "python",
    "python3", "rm", "ssh", "sudo", "swift", "yarn",
];

/// The commands above that take a command of their own after them.
const COMMANDS_WITH_SUBCOMMANDS: &[&str] = &[
    "apt", "brew", "cargo", "docker", "dotnet", "gh", "git", "kubectl", "npm", "pip", "pnpm",
    "yarn",
];

/// What follows one of `COMMANDS_WITH_SUBCOMMANDS`, whichever it is: together
/// they are a command, with or without an option.
const SUBCOMMANDS: &[&str] = &[
    "add",
    "apply",
    "bisect",
    "blame",
    "branch",
    "build",
    "check",
    "checkout",
    "cherry-pick",
    "clean",
    "clippy",
    "clone",
    "commit",
    "compose",
    "config",
    "create",
    "delete",
    "describe",
    "diff",
    "exec",
    "fetch",
    "fmt",
    "get",
    "images",
    "init",
    "install",
    "issue",
    "log",
    "logs",
    "merge",
    "mv",
    "pr",
    "ps",
    "publish",
    "pull",
    "push",
    "rebase",
    "reflog",
    "release",
    "remote",
    "repo",
    "reset",
    "restore",
    "rev-parse",
    "revert",
    "rm",
    "run",
    "show",
    "start",
    "stash",
    "status",
    "stop",
    "submodule",
    "switch",
    "tag",
    "test",
    "uninstall",
    "update",
    "upgrade",
    "worktree",
];

const OPERATORS: &[&str] = &[
    "=>", "->", "==", "!=", "&&", "||", "::", "()", "+=", ":=", " = ",
];

/// What `text`, copied from the app named `source`, is.
pub(crate) fn of_text(text: &str, source: Option<&str>) -> EntryType {
    let text = text.trim();
    if text.is_empty() {
        return EntryType::Text;
    }
    if !text.contains(char::is_whitespace) {
        if is_email(text) {
            return EntryType::Email;
        }
        if is_link(text) {
            return EntryType::Link;
        }
    }
    if let Some(colour) = colour(text) {
        return EntryType::Colour(colour);
    }
    let needed = if source.is_some_and(is_code_app) {
        1
    } else {
        2
    };
    if signs_of_code(text) >= needed {
        EntryType::Code
    } else {
        EntryType::Text
    }
}

/// What the files at `paths` are together: what each of them is, when that is
/// the same. `folders` are the paths among them known to be folders.
pub(crate) fn of_files(paths: &[PathBuf], folders: &HashSet<PathBuf>) -> EntryType {
    let mut types = paths.iter().map(|path| {
        by_name(path).unwrap_or(if folders.contains(path) {
            EntryType::Folder
        } else {
            EntryType::File
        })
    });
    let first = types.next().unwrap_or(EntryType::File);
    if types.all(|other| other == first) {
        first
    } else {
        EntryType::File
    }
}

/// Which of `paths` are folders, of those whose name does not say what they
/// are. One the disk is slow to answer for is taken for a file.
pub(crate) fn folders<'a>(paths: impl IntoIterator<Item = &'a PathBuf>) -> HashSet<PathBuf> {
    let unknown: Vec<PathBuf> = paths
        .into_iter()
        .filter(|path| by_name(path).is_none())
        .cloned()
        .collect();
    let mut found = HashSet::new();
    if unknown.is_empty() {
        return found;
    }
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        for path in unknown {
            let is_folder = ferrolight_core::is_folder(&path);
            // Fails once nobody waits any more.
            if sender.send((path, is_folder)).is_err() {
                return;
            }
        }
    });
    let until = Instant::now() + FOLDERS_WAIT;
    while let Ok((path, is_folder)) =
        receiver.recv_timeout(until.saturating_duration_since(Instant::now()))
    {
        if is_folder {
            found.insert(path);
        }
    }
    found
}

/// What the name of the file at `path` says it is, if anything.
fn by_name(path: &Path) -> Option<EntryType> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    match FileType::of(&name) {
        Some(FileType::Video) => return Some(EntryType::Video),
        Some(FileType::Image) => return Some(EntryType::Image),
        Some(FileType::Audio) => return Some(EntryType::Audio),
        Some(FileType::Document) => return Some(EntryType::Document),
        None => {}
    }
    let (stem, extension) = name.rsplit_once('.')?;
    if stem.is_empty() {
        None
    } else if extension == APP_EXTENSION {
        Some(EntryType::App)
    } else if ARCHIVE_EXTENSIONS.contains(&extension) {
        Some(EntryType::Archive)
    } else {
        None
    }
}

/// Whether `text`, which has no spaces, is an address with its scheme, or one
/// that starts with "www.". "main.rs" is as much a file as a site, so nothing
/// less will do.
fn is_link(text: &str) -> bool {
    if let Some((scheme, rest)) = text.split_once("://") {
        return !rest.is_empty()
            && scheme.starts_with(|first: char| first.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    }
    text.get(..4)
        .is_some_and(|start| start.eq_ignore_ascii_case("www."))
        && text[4..].contains('.')
}

/// Whether `text`, which has no spaces, is an email address, with or without
/// "mailto:".
fn is_email(text: &str) -> bool {
    let address = text.strip_prefix("mailto:").unwrap_or(text);
    let Some((name, domain)) = address.split_once('@') else {
        return false;
    };
    let labels: Vec<&str> = domain.split('.').collect();
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || "!#$%&'*+-/=?^_`{|}~.".contains(c))
        && labels.len() >= 2
        && labels.iter().all(|label| {
            !label.is_empty() && label.chars().all(|c| c.is_alphanumeric() || c == '-')
        })
}

/// The colour `text` writes as style sheets do, as `0xRRGGBBAA`: "#F5A524",
/// "#fff", "rgb(245, 165, 36)" or "hsl(37 91% 55% / 50%)".
fn colour(text: &str) -> Option<u32> {
    if let Some(digits) = text.strip_prefix('#') {
        return hex_colour(digits);
    }
    // Longer than any colour is written.
    if text.len() > 64 {
        return None;
    }
    let text = text.to_ascii_lowercase();
    let (function, rest) = text.split_once('(')?;
    let parts: Vec<&str> = rest
        .strip_suffix(')')?
        .split([',', ' ', '/'])
        .filter(|part| !part.is_empty())
        .collect();
    if !(3..=4).contains(&parts.len()) {
        return None;
    }
    let alpha = match parts.get(3) {
        Some(alpha) => share(alpha, 1.0)?,
        None => 1.0,
    };
    let (red, green, blue) = match function {
        "rgb" | "rgba" => (
            share(parts[0], 255.0)?,
            share(parts[1], 255.0)?,
            share(parts[2], 255.0)?,
        ),
        "hsl" | "hsla" => {
            let hue = number(parts[0].strip_suffix("deg").unwrap_or(parts[0]))?;
            let percent = |part: &str| part.ends_with('%').then(|| share(part, 1.0)).flatten();
            from_hsl(hue, percent(parts[1])?, percent(parts[2])?)
        }
        _ => return None,
    };
    let byte = |part: f64| (part * 255.0).round() as u32;
    Some(byte(red) << 24 | byte(green) << 16 | byte(blue) << 8 | byte(alpha))
}

fn hex_colour(digits: &str) -> Option<u32> {
    if !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return None;
    }
    let whole = match digits.len() {
        // "#226" is the number of an issue far more often than a colour, but
        // "#333" is a grey.
        3 | 4 => {
            let first = digits.as_bytes()[0];
            let is_number = digits.bytes().all(|digit| digit.is_ascii_digit());
            if is_number && digits.bytes().any(|digit| digit != first) {
                return None;
            }
            digits.chars().flat_map(|digit| [digit, digit]).collect()
        }
        6 | 8 => digits.to_string(),
        _ => return None,
    };
    let value = u32::from_str_radix(&whole, 16).ok()?;
    Some(if whole.len() == 6 {
        value << 8 | 0xFF
    } else {
        value
    })
}

/// `part`, a percentage or a number up to `whole`, as a share from 0 to 1.
fn share(part: &str, whole: f64) -> Option<f64> {
    let share = match part.strip_suffix('%') {
        Some(percent) => number(percent)? / 100.0,
        None => number(part)? / whole,
    };
    (0.0..=1.0).contains(&share).then_some(share)
}

/// `part` as a plain decimal number: not "inf" or "1e3", which parse as well.
fn number(part: &str) -> Option<f64> {
    part.bytes()
        .all(|byte| byte.is_ascii_digit() || matches!(byte, b'.' | b'-'))
        .then(|| part.parse().ok())
        .flatten()
}

/// The red, green and blue of a hue in degrees at a saturation and lightness.
fn from_hsl(hue: f64, saturation: f64, lightness: f64) -> (f64, f64, f64) {
    let reach = saturation * lightness.min(1.0 - lightness);
    let part = |offset: f64| {
        let at = (offset + hue.rem_euclid(360.0) / 30.0) % 12.0;
        lightness - reach * (at - 3.0).min(9.0 - at).clamp(-1.0, 1.0)
    };
    (part(0.0), part(8.0), part(4.0))
}

fn is_code_app(name: &str) -> bool {
    let name = name.to_lowercase();
    CODE_APPS.iter().any(|app| {
        name.strip_prefix(app)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(' '))
    })
}

/// How many signs that it is code `text` has. Prose has one now and then, such
/// as an arrow, and seldom two.
fn signs_of_code(text: &str) -> usize {
    let looked_at = &text[..text.floor_char_boundary(LOOKED_AT_BYTES)];
    if ["#!/", "#include", "<?php", "<?xml", "<!DOCTYPE"]
        .iter()
        .any(|start| looked_at.starts_with(start))
    {
        return 2;
    }
    let wrapped = |open: char, close: char| text.starts_with(open) && text.ends_with(close);
    let is_json = (wrapped('{', '}') || wrapped('[', ']')) && looked_at.contains("\":");
    let is_markup =
        wrapped('<', '>') && (text.contains("</") || text.ends_with("/>")) && !text.contains("<<");
    if is_json || is_markup {
        return 2;
    }

    let lines: Vec<&str> = looked_at
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let ends_as_code = |line: &&&str| line.ends_with([';', '{', '}']) || line.ends_with("):");
    let word_lines = lines
        .iter()
        .filter(|line| {
            let word = line
                .split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
                .next()
                .unwrap_or_default();
            CODE_WORDS.contains(&word)
                && (line.contains(['(', '{', ';', '=', '<', '"'])
                    || line.contains("::")
                    || (line.ends_with(':') && line.len() > word.len() + 1))
        })
        .count();
    let mut signs = word_lines.min(2);
    signs += usize::from(lines.iter().filter(ends_as_code).count() * 2 >= lines.len());
    signs += usize::from(OPERATORS.iter().any(|sign| looked_at.contains(sign)));
    signs += usize::from(looked_at.contains('{') && looked_at.contains('}'));
    signs += usize::from(is_call(lines[0]));
    if looked_at.starts_with("SELECT ") && looked_at.contains(" FROM ") {
        signs += 2;
    }
    // A command, and its own command or an option given to it.
    let is_option = |word: &str| {
        word.starts_with('-')
            && word
                .trim_start_matches('-')
                .starts_with(|first: char| first.is_ascii_alphabetic())
    };
    let mut words = lines[0].trim_start_matches("$ ").split_whitespace();
    if let Some(command) = words.next().filter(|word| COMMANDS.contains(word)) {
        let has_subcommand = COMMANDS_WITH_SUBCOMMANDS.contains(&command)
            && words
                .clone()
                .next()
                .is_some_and(|word| SUBCOMMANDS.contains(&word));
        signs += 1 + usize::from(has_subcommand || words.any(is_option));
    }
    signs
}

/// Whether `line` is a call and nothing else: `print("hello")`.
fn is_call(line: &str) -> bool {
    line.ends_with(')')
        && line.split_once('(').is_some_and(|(name, _)| {
            !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.'))
        })
}

#[cfg(test)]
mod tests {
    use super::EntryType::*;
    use super::*;

    fn text(text: &str) -> EntryType {
        of_text(text, None)
    }

    /// Checks each text is of `expected`, saying which is not. An `EntryType`
    /// has no `Debug`, as a colour is what was copied.
    fn all_are(expected: EntryType, texts: &[&str]) {
        for copied in texts {
            assert!(text(copied) == expected, "{copied}");
        }
    }

    #[test]
    fn an_address_alone_is_a_link() {
        all_are(
            Link,
            &[
                "https://thumbs.dreamstime.com/z/a-1.jpg",
                " http://localhost:8080 \n",
                "www.example.com",
                "figma://file/abc",
                "https://example.com/?email=ana@example.com",
            ],
        );
        all_are(
            Text,
            &[
                "See https://example.com for more",
                "https://a.com https://b.com",
                "main.rs",
                "://",
                "www.",
                "wwwé.x",
            ],
        );
    }

    #[test]
    fn an_email_address_alone_is_an_email() {
        all_are(Email, &["ana.silva+news@mail.example.com", "mailto:a@b.co"]);
        all_are(
            Text,
            &[
                "@ana",
                "ana@home",
                "a@b@c.com",
                "ana@example.",
                "Mail ana@example.com",
                "git@github.com:ana/notes.git",
            ],
        );
    }

    #[test]
    fn a_colour_alone_is_that_colour() {
        for (copied, expected) in [
            ("#F5A524", 0xF5A524FF),
            ("#f5a52480", 0xF5A52480),
            ("#fff", 0xFFFFFFFF),
            ("#333", 0x333333FF),
            ("#0f08", 0x00FF0088),
            ("rgb(245, 165, 36)", 0xF5A524FF),
            ("RGBA(255, 0, 0, 0.5)", 0xFF000080),
            ("rgb(100% 0% 0% / 50%)", 0xFF000080),
            ("hsl(120, 100%, 50%)", 0x00FF00FF),
            ("hsl(0deg 0% 100%)", 0xFFFFFFFF),
            ("hsl(240 100% 25%)", 0x000080FF),
        ] {
            assert!(text(copied) == Colour(expected), "{copied}");
        }
        all_are(
            Text,
            &[
                "#226",
                "#12",
                "#12345",
                "#ferrolight",
                "F5A524",
                "rgb(300, 0, 0)",
                "rgb(inf 0 0)",
                "#é1",
                "hsl(1, 2, 3)",
            ],
        );
    }

    #[test]
    fn what_looks_like_code_is_code() {
        all_are(
            Code,
            &[
                "let total = items.iter().sum();",
                "const x = 5",
                "fn main() {\n    println!(\"hello\");\n}",
                "def add(a, b):\n    return a + b",
                "import os\nfor name in os.listdir():\n    print(name)",
                "{\"name\": \"Ana\", \"age\": 3}",
                "<div class=\"a\">Hello</div>",
                ".card { color: red; }",
                "SELECT name FROM people",
                "#!/bin/sh\necho hello",
                "git commit -m \"Fix it\"",
                "git push origin v1.6.0",
                "git remote -v",
                "git tag v1.6.0 7571e17a935b751943e8723674dc476ff4280e55",
                "$ git status",
                "npm install react",
                "docker compose up",
                "if (a == b) { return; }",
            ],
        );
    }

    #[test]
    fn prose_is_text_even_with_a_sign_of_code() {
        all_are(
            Text,
            &[
                "",
                "  \n",
                "Release is right. Now undoing the temporary build",
                "Price -> value",
                "let me know if that works",
                "Hello {name}, your order is on its way",
                "import duties rose",
                "for example: bread, milk",
                "return the book (it is late)",
                "Buy milk;",
                "Meeting moved to 3 pm (room 4B)",
                "make sure to call Ana -- today",
                "export figures (March)",
                "public transport\nprivate cars",
                "Invoice 2291 for March: 1,240.00 EUR due 15 April",
                "<3 you <3",
                "git is hard to learn",
                "make install notes for Ana",
            ],
        );
    }

    #[test]
    fn a_code_app_makes_one_sign_enough() {
        for app in [
            "Terminal",
            "Xcode",
            "Visual Studio Code",
            "IntelliJ IDEA CE",
        ] {
            assert!(of_text("cd notes", Some(app)) == Code, "{app}");
            assert!(of_text("Hello there", Some(app)) == Text, "{app}");
        }
        for app in ["Mail", "Codex Notes", "Novation"] {
            assert!(of_text("cd notes", Some(app)) == Text, "{app}");
        }
    }

    #[test]
    fn a_long_text_is_cut_between_characters() {
        assert!(text(&"é".repeat(LOOKED_AT_BYTES)) == Text);
        assert!(text(&format!("a{}", "é".repeat(LOOKED_AT_BYTES))) == Text);
    }

    fn files(paths: &[&str]) -> EntryType {
        let paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        of_files(&paths, &HashSet::from([PathBuf::from("/a/Receipts")]))
    }

    #[test]
    fn files_are_what_their_names_say() {
        for (name, expected) in [
            ("/a/Designing a Dashboard.MP4", Video),
            ("/a/b.jpg", Image),
            ("/a/b.mp3", Audio),
            ("/a/b.pdf", Document),
            ("/a/b.tar.gz", Archive),
            ("/a/b.zip", Archive),
            ("/a/Receipts", Folder),
            ("/a/Makefile", File),
            ("/a/.zip", File),
            ("/a/main.rs", File),
        ] {
            assert!(files(&[name]) == expected, "{name}");
        }
        assert!(files(&[&format!("/a/Notes.{APP_EXTENSION}")]) == App);
    }

    #[test]
    fn several_files_are_what_they_all_are() {
        assert!(files(&["/a/b.jpg", "/a/c.png"]) == Image);
        assert!(files(&["/a/b.jpg", "/a/c.pdf"]) == File);
        assert!(files(&["/a/Receipts", "/a/Makefile"]) == File);
        assert!(files(&[]) == File);
    }
}
