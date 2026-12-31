//! The Keywords and hotkeys of Items in the settings file: reading them,
//! changing them, and what has a Keyword or keys already (ADR 0020).

mod support;

use ferrolight_core::Kind;
use ferrolight_settings::{ItemKeys, Quicklink, SetError, SettingsFile, Value};
use support::TempFolder;

const PHOTOSHOP: &str = "/Applications/Adobe Photoshop.app";

/// `keys`, such as `Alt+Shift+P`, as this system writes them.
fn keys(keys: &str) -> String {
    if cfg!(target_os = "macos") {
        keys.replace("Alt", "Option")
    } else {
        keys.to_string()
    }
}

fn item(name: &str, kind: Kind, item: &str, keyword: &str, hotkey: &str) -> ItemKeys {
    let part = |part: &str| (!part.is_empty()).then(|| part.to_string());
    ItemKeys {
        name: name.to_string(),
        kind,
        item: item.to_string(),
        keyword: part(keyword),
        hotkey: part(hotkey),
    }
}

fn photoshop(keyword: &str, hotkey: &str) -> ItemKeys {
    item("Photoshop", Kind::App, PHOTOSHOP, keyword, hotkey)
}

fn load(text: &str) -> (TempFolder, SettingsFile) {
    let folder = TempFolder::with_settings("items", text);
    let file = SettingsFile::load(folder.path());
    (folder, file)
}

/// The names of the Items and of the Quicklinks in `file`, and the key, line
/// and message of each problem.
#[allow(clippy::type_complexity)]
fn told(file: &SettingsFile) -> (Vec<&str>, Vec<&str>, Vec<(&str, Option<usize>, &str)>) {
    let settings = file.settings();
    (
        settings.items.iter().map(|item| &*item.name).collect(),
        settings.quicklinks.iter().map(|link| &*link.name).collect(),
        file.problems()
            .iter()
            .map(|problem| (&*problem.key, problem.line, &*problem.message))
            .collect(),
    )
}

fn reason(result: Result<(), SetError>) -> String {
    match result {
        Err(SetError::Invalid(reason)) => reason,
        other => panic!("not refused: {other:?}"),
    }
}

/// One entry of the file, with `more` lines.
fn entry(name: &str, more: &str) -> String {
    format!("[[items]]\nname = \"{name}\"\nkind = \"app\"\nitem = \"/{name}\"\n{more}\n")
}

#[test]
fn a_file_lists_none_until_a_person_adds_one() {
    let folder = TempFolder::new("none");
    let file = SettingsFile::load(folder.path());
    assert!(file.settings().items.is_empty());
    assert!(file.problems().is_empty(), "{:?}", file.problems());
}

#[test]
fn an_entry_says_its_item_and_its_keyword_and_keys() {
    let (_folder, file) = load(
        "[[items]]\nname = \" Photoshop \"\nkind = \"app\"\nitem = \"/Applications/Adobe Photoshop.app\"\nkeyword = \"ps\"\nhotkey = \"alt + shift + p\"\n\n\
         [[web.quicklinks]]\nname = \"Google\"\nkeyword = \"g\"\naddress = \"https://www.google.com/search?q={query}\"\nhotkey = \"shift+alt+g\"\n\n\
         [[items]]\nname = \"Displays\"\nkind = \"settings\"\nitem = \"displays\"\nkeyword = \"mon\"\n\n\
         [[items]]\nname = \"Lock screen\"\nkind = \"command\"\nitem = \"lock\"\nhotkey = \"F5\"\n",
    );
    assert!(file.problems().is_empty(), "{:?}", file.problems());
    assert_eq!(
        file.settings().items,
        [
            photoshop("ps", &keys("Alt+Shift+P")),
            item("Displays", Kind::SettingsPage, "displays", "mon", ""),
            item("Lock screen", Kind::Command, "lock", "", "F5"),
        ]
    );
    let google = &file.settings().quicklinks[0];
    assert_eq!(google.hotkey, Some(keys("Alt+Shift+G")));
}

#[test]
fn a_mistake_leaves_out_that_entry_alone_and_says_where() {
    for (more, says) in [
        ("", "a keyword or a hotkey is needed"),
        ("keyword = \"two words\"", "one word"),
        ("keyword = \"1st\"", "one word"),
        ("keyword = 3", "its keyword must be text in quotes"),
        ("hotkey = \"P\"", "needs a modifier key"),
        ("hotkey = \"Alt+Tab\"", "cannot be used"),
    ] {
        let text = format!(
            "{}{}{}",
            entry("One", "keyword = \"one\""),
            entry("Bad", more),
            entry("Two", "keyword = \"two\"")
        );
        let (_folder, file) = load(&text);
        let (items, _, problems) = told(&file);
        assert_eq!(items, ["One", "Two"], "{more}");
        let [("items", Some(line), message)] = problems[..] else {
            panic!("{more}: {problems:?}");
        };
        let bad = text.lines().position(|line| line.contains("Bad")).unwrap();
        assert_eq!(line, bad, "the line [[items]] above its name: {more}");
        assert!(message.starts_with("\"Bad\" is left out: "), "{message}");
        assert!(message.contains(says), "{more}: {message}");
    }
    for (text, says) in [
        (
            "[[items]]\nkind = \"app\"\nitem = \"/a\"\nkeyword = \"a\"\n",
            "a name is needed",
        ),
        (
            "[[items]]\nname = \"A\"\nkind = \"app\"\nkeyword = \"a\"\n",
            "its item is needed",
        ),
        (
            "[[items]]\nname = \"A\"\nitem = \"/a\"\nkeyword = \"a\"\n",
            "its kind must be app, file, folder, settings or command",
        ),
        (
            "[[items]]\nname = \"A\"\nkind = \"quicklink\"\nitem = \"/a\"\nkeyword = \"a\"\n",
            "[[web.quicklinks]]",
        ),
        ("[items]\nname = \"A\"\n", "[[items]]"),
        ("items = 3\n", "[[items]]"),
        ("items = [3]\n", "[[items]]"),
        (
            "[[items]]\nname = \"A\"\nkind = \"app\"\nitem = \"/a\"\nkeyword = \"a\"\ncolour = 1\n",
            "does not take colour",
        ),
    ] {
        let (_folder, file) = load(text);
        let (_, _, problems) = told(&file);
        assert_eq!(problems.len(), 1, "{text}: {problems:?}");
        assert!(problems[0].2.contains(says), "{text}: {problems:?}");
    }
}

#[test]
fn of_two_with_the_same_word_or_keys_one_counts_and_the_other_is_reported() {
    let link = "[[web.quicklinks]]\nname = \"Link\"\nkeyword = \"x\"\naddress = \"https://x.example/\"\nhotkey = \"Alt+X\"\n";
    // A Quicklink counts first wherever it is, then the first in the file.
    let text = format!(
        "{}{}{}{}{link}",
        entry("Word", "keyword = \"X\""),
        entry("Keys", "hotkey = \"Alt+X\""),
        entry("First", "keyword = \"f\"\nhotkey = \"Alt+F\""),
        entry("Later", "keyword = \"F\""),
    );
    let (_folder, file) = load(&text);
    let (items, links, problems) = told(&file);
    assert_eq!((items, links), (vec!["First"], vec!["Link"]));
    let messages: Vec<_> = problems.iter().map(|(_, _, message)| *message).collect();
    assert_eq!(
        messages,
        [
            "\"Word\" is left out: the keyword X is already used by Link".to_string(),
            format!(
                "\"Keys\" is left out: {} is already used by Link; choose other keys",
                keys("Alt+X")
            ),
            "\"Later\" is left out: the keyword F is already used by First".to_string(),
        ]
    );

    // The keys that show Ferrolight and the clipboard history count before all.
    let text = format!(
        "{}{}{}[general]\nhotkey = \"Alt+A\"\n[clipboard]\nhotkey = \"Alt+B\"\n",
        entry("A", "hotkey = \"Alt+A\""),
        entry("B", "hotkey = \"Alt+B\""),
        link.replace("Alt+X", "Alt+A"),
    );
    let (_folder, file) = load(&text);
    let (items, links, problems) = told(&file);
    assert!(items.is_empty() && links.is_empty(), "{items:?} {links:?}");
    assert!(
        problems[0].2.contains("already shows Ferrolight"),
        "{problems:?}"
    );
    assert!(problems[1]
        .2
        .contains("already shows the clipboard history"));
    assert_eq!(file.settings().hotkey, keys("Alt+A"));
    assert_eq!(file.settings().clipboard_hotkey, keys("Alt+B"));

    // The Quicklinks that come with Ferrolight count too.
    let (_folder, file) = load(&entry("G", "keyword = \"g\""));
    assert!(told(&file).2[0].2.contains("already used by Google"));

    let twice = entry("One", "keyword = \"a\"") + &entry("One", "keyword = \"b\"");
    let (_folder, file) = load(&twice);
    assert!(told(&file).2[0].2.contains("is listed above already"));
    assert_eq!(file.settings().items[0].keyword.as_deref(), Some("a"));
}

#[test]
fn an_item_gets_a_keyword_and_keys_and_loses_them() {
    let folder = TempFolder::new("set");
    let mut file = SettingsFile::load(folder.path());
    let before = folder.settings_text();
    let read = |folder: &TempFolder| {
        let file = SettingsFile::load(folder.path());
        assert!(file.problems().is_empty(), "{:?}", file.problems());
        file.settings().items.clone()
    };
    file.change_item(photoshop(" ps ", "")).unwrap();
    assert_eq!(file.settings().items, [photoshop("ps", "")]);
    assert_eq!(read(&folder), [photoshop("ps", "")]);

    file.change_item(photoshop("ps", "shift+alt+p")).unwrap();
    let both = photoshop("ps", &keys("Alt+Shift+P"));
    assert_eq!(read(&folder), std::slice::from_ref(&both));
    let folder_item = item("Work", Kind::Folder, r"C:\Users\me\Work", "job", "");
    file.change_item(folder_item.clone()).unwrap();
    assert_eq!(read(&folder), [both, folder_item.clone()]);
    file.change_item(photoshop("", "Alt+F1")).unwrap();
    assert_eq!(read(&folder)[0], photoshop("", &keys("Alt+F1")));

    // Left with neither, it is removed.
    file.change_item(photoshop("", " ")).unwrap();
    assert_eq!(read(&folder), std::slice::from_ref(&folder_item));
    file.change_item(ItemKeys {
        keyword: None,
        ..folder_item
    })
    .unwrap();
    assert_eq!(read(&folder), []);
    assert_eq!(folder.settings_text(), before);
    // As is one that never had any.
    file.change_item(photoshop("", "")).unwrap();
    assert_eq!(folder.settings_text(), before);
}

#[test]
fn changing_one_entry_changes_only_its_lines_and_keeps_every_comment() {
    let original = "# Mine\n[general]\ntheme = \"dark\" # at night\n\n# Work\n[[items]]\nname = \"Bad\"\nkind = \"app\"\nitem = \"/bad\"\n\n# Pictures\n[[items]]\n# Its place\nitem = \"/Applications/Adobe Photoshop.app\"\nname = \"Photoshop\" # ours\nkind = \"app\"\nkeyword = \"ps\"\n\n# The rest\n[privacy]\ndownload_exchange_rates = false\n";
    let (folder, mut file) = load(original);
    file.change_item(photoshop("pics", "")).unwrap();
    assert_eq!(
        folder.settings_text(),
        original.replace("\"ps\"", "\"pics\"")
    );
    file.change_item(photoshop("", "")).unwrap();
    let text = folder.settings_text();
    for comment in ["# Mine", "# at night", "# Work", "# Pictures", "# The rest"] {
        assert!(text.contains(comment), "{comment} is kept in\n{text}");
    }
    assert!(
        text.contains("\"/bad\"") && !text.contains("Photoshop"),
        "{text}"
    );

    let (folder, mut file) = load("items = [\n  # Pictures\n  { name = \"Photoshop\", kind = \"app\", item = \"/Applications/Adobe Photoshop.app\", keyword = \"ps\" },\n]\n");
    file.change_item(item("Notes", Kind::App, "/Notes", "n", ""))
        .unwrap();
    file.change_item(photoshop("", "")).unwrap();
    let text = folder.settings_text();
    assert!(text.contains("# Pictures"), "{text}");
    let reread = SettingsFile::load(folder.path());
    assert!(
        reread.problems().is_empty(),
        "{:?}\n{text}",
        reread.problems()
    );
    assert_eq!(told(&reread).0, ["Notes"]);
}

#[test]
fn an_entry_left_out_for_a_mistake_is_the_one_changed() {
    let one = |more: &str| entry("One", more);
    let text = one("hotkey = \"P\"") + "# Again\n" + &one("keyword = \"b\"");
    let (folder, mut file) = load(&text);
    assert_eq!(file.problems().len(), 1);
    let set = |keyword: &str| item("One", Kind::App, "/One", keyword, "");
    file.change_item(set("a")).unwrap();
    assert_eq!(
        folder.settings_text(),
        one("keyword = \"a\"") + "# Again\n",
        "one entry is left"
    );
    let (folder, mut file) = load(&text);
    file.change_item(set("")).unwrap();
    assert_eq!(folder.settings_text(), "# Again\n");
}

#[test]
fn what_anything_in_ferrolight_has_is_refused_with_what_has_it() {
    let (folder, mut file) = load("[clipboard]\nhotkey = \"Alt+C\"\n");
    file.change_item(photoshop("ps", "Alt+P")).unwrap();
    let text = folder.settings_text();
    let other = |keyword: &str, hotkey: &str| item("Notes", Kind::App, "/Notes", keyword, hotkey);

    assert!(reason(file.change_item(other("PS", ""))).contains("Photoshop"));
    assert!(reason(file.change_item(other("g", ""))).contains("Google"));
    assert!(reason(file.change_item(other("", "Alt+P"))).contains("Photoshop"));
    assert!(reason(file.change_item(other("", "Alt+Space"))).contains("shows Ferrolight"));
    assert!(reason(file.change_item(other("", "Alt+C"))).contains("clipboard history"));
    assert!(reason(file.change_item(other("two words", ""))).contains("one word"));
    assert!(reason(file.change_item(other("", "Q"))).contains("modifier"));

    let link = |keyword: &str, hotkey: &str| Quicklink {
        name: "Site".to_string(),
        keyword: Some(keyword.to_string()),
        address: "https://site.example/".to_string(),
        hotkey: Some(hotkey.to_string()),
    };
    assert!(reason(file.change_quicklink(None, Some(link("ps", "")))).contains("Photoshop"));
    assert!(reason(file.change_quicklink(None, Some(link("s", "Alt+P")))).contains("Photoshop"));
    for key in ["general.hotkey", "clipboard.hotkey"] {
        let taken = file.set(key, Value::Text("Alt+P".to_string()));
        assert!(reason(taken).contains("Photoshop"), "{key}");
    }
    assert_eq!(folder.settings_text(), text, "nothing was written");

    file.change_quicklink(None, Some(link("s", "shift+alt+s")))
        .unwrap();
    let site = file.settings().quicklinks.last().unwrap();
    assert_eq!(site.hotkey, Some(keys("Alt+Shift+S")));
    assert!(reason(file.change_item(other("", "Alt+Shift+S"))).contains("Site"));
    // Each may keep its own.
    file.change_item(photoshop("PS", "Alt+P")).unwrap();
    file.change_quicklink(
        Some("https://site.example/"),
        Some(link("S", "Alt+Shift+S")),
    )
    .unwrap();
    assert!(SettingsFile::load(folder.path()).problems().is_empty());
}

#[test]
fn an_entry_that_could_not_be_written_as_one_is_refused() {
    let folder = TempFolder::new("refused");
    let mut file = SettingsFile::load(folder.path());
    let link = item("Google", Kind::Quicklink, "https://g.example/", "x", "");
    assert!(reason(file.change_item(link)).contains("Quicklink"));
    assert!(reason(file.change_item(item("", Kind::App, "/a", "a", ""))).contains("name"));
    assert!(reason(file.change_item(item("A", Kind::App, " ", "a", ""))).contains("item"));
    std::fs::write(folder.settings_path(), "not = = toml").unwrap();
    let damaged = file.change_item(photoshop("ps", ""));
    assert!(matches!(damaged, Err(SetError::Damaged)), "{damaged:?}");
}

#[test]
fn the_example_in_a_new_file_works_once_its_comment_marks_are_taken_away() {
    let folder = TempFolder::new("example");
    SettingsFile::load(folder.path());
    let text = folder.settings_text();
    let (_, example) = text.split_once("# [[items]]").unwrap();
    let (example, _) = example.split_once("\n#\n").unwrap();
    let (_folder, file) = load(&format!("[[items]]{}\n", example.replace("\n# ", "\n")));
    assert!(file.problems().is_empty(), "{:?}", file.problems());
    let [item] = &file.settings().items[..] else {
        panic!("{:?}", file.settings().items);
    };
    assert!(item.keyword.is_some() && item.hotkey.is_some());
}
