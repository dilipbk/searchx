//! Snippets in the settings file: reading and changing them, and filling in
//! their placeholders (ADR 0021).

mod support;

use std::fs;

use ferrolight_core::Kind;
use ferrolight_settings::{Filling, ItemKeys, SetError, SettingsFile, Snippet, Value};
use support::TempFolder;

const ADDRESS: &str = "12 Example Street\nKathmandu\n";

/// `keys`, such as `Alt+Shift+P`, as this system writes them.
fn keys(keys: &str) -> String {
    if cfg!(target_os = "macos") {
        keys.replace("Alt", "Option")
    } else {
        keys.to_string()
    }
}

fn snippet(name: &str, text: &str, keyword: &str, hotkey: &str) -> Snippet {
    let part = |part: &str| (!part.is_empty()).then(|| part.to_string());
    Snippet {
        name: name.to_string(),
        text: text.to_string(),
        keyword: part(keyword),
        hotkey: part(hotkey),
    }
}

fn load(text: &str) -> (TempFolder, SettingsFile) {
    let folder = TempFolder::with_settings("snippets", text);
    let file = SettingsFile::load(folder.path());
    (folder, file)
}

fn problems(file: &SettingsFile) -> Vec<(&str, Option<usize>, &str)> {
    file.problems()
        .iter()
        .map(|problem| (&*problem.key, problem.line, &*problem.message))
        .collect()
}

fn names(file: &SettingsFile) -> Vec<&str> {
    let snippets = file.settings().snippets.iter();
    snippets.map(|snippet| &*snippet.name).collect()
}

fn reason(result: Result<(), SetError>) -> String {
    match result {
        Err(SetError::Invalid(reason)) => reason,
        other => panic!("not refused: {other:?}"),
    }
}

#[test]
fn none_come_with_ferrolight_and_the_file_says_how_to_write_one() {
    let folder = TempFolder::new("snippets");
    let file = SettingsFile::load(folder.path());
    assert!(file.settings().snippets.is_empty());
    let written = fs::read_to_string(file.path()).expect("the file is written");
    let example: String = written
        .split_once("# [[snippets]]")
        .expect("an example is there")
        .1
        .lines()
        .map_while(|line| {
            line.strip_prefix('#')
                .or(Some(line).filter(|l| l.is_empty()))
        })
        .map(|line| format!("{line}\n"))
        .collect();
    let (_folder, file) = load(&format!("[[snippets]]{example}"));
    assert_eq!(problems(&file), []);
    assert_eq!(names(&file), ["Address"]);
}

#[test]
fn a_snippet_is_read_with_its_text_as_it_is_written() {
    let (_folder, file) = load(
        "[[snippets]]\nname = \" Address \"\ntext = \"\"\"\n12 Example Street\nKathmandu\n\"\"\"\n\
         keyword = \"addr\"\nhotkey = \"shift+alt+a\"\n\n\
         [[snippets]]\nname = \"Sign-off\"\ntext = \"  Kind regards, \"\n",
    );
    assert_eq!(problems(&file), []);
    assert_eq!(
        file.settings().snippets,
        [
            snippet("Address", ADDRESS, "addr", &keys("Alt+Shift+A")),
            snippet("Sign-off", "  Kind regards, ", "", ""),
        ]
    );
}

#[test]
fn a_wrong_snippet_is_left_out_with_its_line_and_the_others_still_apply() {
    let long = "a".repeat(10_001);
    let text = format!(
        "[[web.quicklinks]]\nname = \"Notes\"\nkeyword = \"n\"\naddress = \"https://example.com\"\n\
         [[snippets]]\ntext = \"a\"\n\
         [[snippets]]\nname = \"Empty\"\ntext = \" \\n\"\n\
         [[snippets]]\nname = \"Long\"\ntext = \"{long}\"\n\
         [[snippets]]\nname = \"Good\"\ntext = \"a\"\ncolour = \"red\"\n\
         [[snippets]]\nname = \"good\"\ntext = \"b\"\n\
         [[snippets]]\nname = \"Taken\"\ntext = \"b\"\nkeyword = \"N\"\n\
         [[snippets]]\nname = \"Number\"\ntext = 4\n"
    );
    let (_folder, file) = load(&text);
    assert_eq!(names(&file), ["Good"]);
    assert_eq!(
        problems(&file),
        [
            (
                "snippets",
                Some(5),
                "one Snippet is left out: a name is needed"
            ),
            (
                "snippets",
                Some(7),
                "\"Empty\" is left out: its text is needed"
            ),
            (
                "snippets",
                Some(10),
                "\"Long\" is left out: the text can have at most 10,000 characters, and this has 10,001"
            ),
            (
                "snippets",
                Some(16),
                "does not take colour; it is kept but does nothing \
                 (a Snippet has a name, a text, a keyword and a hotkey)"
            ),
            (
                "snippets",
                Some(17),
                "\"good\" is left out: another Snippet is called Good"
            ),
            (
                "snippets",
                Some(20),
                "\"Taken\" is left out: the keyword N is already used by Notes"
            ),
            (
                "snippets",
                Some(24),
                "\"Number\" is left out: its text must be text in quotes"
            ),
        ]
    );
    let (_folder, file) = load("snippets = 4\n");
    assert_eq!(
        problems(&file),
        [(
            "snippets",
            Some(1),
            "must be Snippets, each under a line [[snippets]] with a name and a text"
        )]
    );
}

#[test]
fn a_change_touches_only_the_lines_of_that_snippet() {
    let text = "# mine\n[general]\ntheme = \"dark\" # at night\n\n\
                # where I live\n[[snippets]]\nname = \"Address\" # home\ntext = \"old\"\n\n\
                [[snippets]]\nname = \"Sign-off\"\ntext = \"Kind regards\"\n";
    let (_folder, mut file) = load(text);
    file.change_snippet(Some("Address"), Some(snippet("Home", ADDRESS, "addr", "")))
        .expect("changed");
    assert_eq!(names(&file), ["Home", "Sign-off"]);
    assert_eq!(file.settings().snippets[0].text, ADDRESS);
    let written = fs::read_to_string(file.path()).expect("readable");
    assert_eq!(
        written,
        text.replace("\"Address\" # home", "\"Home\" # home")
            .replace(
                "text = \"old\"\n",
                "text = \"\"\"\n12 Example Street\nKathmandu\n\"\"\"\nkeyword = \"addr\"\n"
            )
    );

    file.change_snippet(Some("Home"), None).expect("removed");
    assert_eq!(names(&file), ["Sign-off"]);
    let written = fs::read_to_string(file.path()).expect("readable");
    assert!(written.contains("# where I live"), "{written}");

    file.change_snippet(None, Some(snippet("Home", ADDRESS, "addr", "")))
        .expect("added back");
    assert_eq!(names(&file), ["Sign-off", "Home"]);
    assert_eq!(problems(&file), []);
}

#[test]
fn a_text_comes_back_as_it_was_given_but_for_its_line_ends() {
    for text in [
        "one line",
        "  spaces kept  ",
        "\nstarts with a line",
        "quotes \"\"\" and ''' and \\ and \ttab\nnext",
        "नमस्ते 👋\n\n\nend",
        "\\{date} {cursor} {{",
    ] {
        let (_folder, mut file) = load("");
        file.change_snippet(None, Some(snippet("A", text, "", "")))
            .expect("added");
        assert_eq!(file.settings().snippets[0].text, text);
        // And when only the spaces around it change.
        let spaced = format!("{text} ");
        file.change_snippet(Some("A"), Some(snippet("A", &spaced, "", "")))
            .expect("changed");
        assert_eq!(file.settings().snippets[0].text, spaced);
    }
    let (_folder, mut file) = load("");
    file.change_snippet(None, Some(snippet("A", "a\r\nb\rc", "", "")))
        .expect("added");
    assert_eq!(file.settings().snippets[0].text, "a\nb\nc");
}

#[test]
fn a_change_that_cannot_be_used_is_refused_and_nothing_is_written() {
    let text = "[[snippets]]\nname = \"Address\"\ntext = \"a\"\nkeyword = \"addr\"\n\
                hotkey = \"Alt+Shift+A\"\n\n[[snippets]]\nname = \"Other\"\ntext = \"b\"\n";
    let (_folder, mut file) = load(text);
    let mut refused = |from: Option<&str>, to: Option<Snippet>| {
        let reason = reason(file.change_snippet(from, to));
        assert_eq!(fs::read_to_string(file.path()).expect("readable"), text);
        reason
    };
    assert_eq!(
        refused(None, Some(snippet("ADDRESS", "c", "", ""))),
        "another Snippet is called Address"
    );
    assert_eq!(
        refused(Some("Other"), Some(snippet("Other", "b", "Addr", ""))),
        "the keyword Addr is already used by Address"
    );
    assert_eq!(
        refused(
            Some("Other"),
            Some(snippet("Other", "b", "", "Alt+Shift+A"))
        ),
        format!(
            "{} is already used by Address; choose other keys",
            keys("Alt+Shift+A")
        )
    );
    assert_eq!(
        refused(Some("Gone"), None),
        "that Snippet is not in the settings file any more"
    );
    assert_eq!(
        refused(None, None),
        "that Snippet is not in the settings file any more"
    );
}

#[test]
fn what_a_snippet_has_is_taken_for_everything_else() {
    let text = "[[snippets]]\nname = \"Address\"\ntext = \"a\"\nkeyword = \"addr\"\n\
                hotkey = \"Alt+Shift+A\"\n\n[[items]]\nname = \"Notes\"\nkind = \"app\"\n\
                item = \"/Notes.app\"\nkeyword = \"addr\"\n";
    // An Item counts first when the file gives both the same Keyword.
    let (_folder, file) = load(text);
    assert_eq!(names(&file), [] as [&str; 0]);

    let (_folder, mut file) = load(text.split("[[items]]").next().unwrap_or_default());
    let item = |kind, keyword: &str| ItemKeys {
        name: "Notes".to_string(),
        kind,
        item: "/Notes.app".to_string(),
        keyword: Some(keyword.to_string()),
        hotkey: None,
    };
    assert_eq!(
        reason(file.change_item(item(Kind::App, "addr"))),
        "the keyword addr is already used by Address"
    );
    assert_eq!(
        reason(file.change_item(item(Kind::Snippet, "other"))),
        "a Snippet has its keyword and hotkey under its own line [[snippets]]"
    );
    assert_eq!(
        reason(file.set("clipboard.hotkey", Value::Text("Alt+Shift+A".to_string()))),
        format!(
            "{} is already used by Address; choose other keys",
            keys("Alt+Shift+A")
        )
    );
}

#[test]
fn placeholders_are_filled_in_once_and_everything_else_stays_as_written() {
    let filling = Filling {
        date: "1 Jan 2027",
        time: "15:05",
        iso_date: "2027-01-01",
        clipboard: Some("{date} ü"),
    };
    let filled = |text: &str| snippet("A", text, "", "").filled(&filling);
    assert_eq!(
        filled("{date}, {time} ({isodate}): {clipboard}{clipboard}"),
        "1 Jan 2027, 15:05 (2027-01-01): {date} ü{date} ü"
    );
    assert_eq!(filled("\\{date} {{date}}"), "{date} {1 Jan 2027}");
    // A `\` before a placeholder that is filled in is written twice.
    assert_eq!(filled(r"D:\Logs\\{isodate}"), r"D:\Logs\2027-01-01");
    assert_eq!(filled(r"\\\{date} \\\\{date}"), r"\{date} \\1 Jan 2027");
    for same in [
        "{cursor} {Date} { date } {}",
        "\\{cursor} \\ \\\\",
        "function () { return {date",
        "{",
        "",
    ] {
        assert_eq!(filled(same), same);
    }
    let shown = Filling {
        clipboard: None,
        ..filling
    };
    let asks = |text: &str| {
        let snippet = snippet("A", text, "", "");
        (snippet.asks_for_clipboard(), snippet.filled(&shown))
    };
    assert_eq!(
        asks("{time} {clipboard}"),
        (true, "15:05 {clipboard}".to_string())
    );
    assert_eq!(asks("\\{clipboard}"), (false, "{clipboard}".to_string()));
}

#[test]
fn what_is_written_in_place_of_the_list_is_never_lost_to_a_change() {
    for written in [
        "[snippets]\nname = \"Address\"\ntext = \"12 Example Street\"\n",
        "[snippets.address]\ntext = \"12 Example Street\"\n",
        "snippets = \"12 Example Street\"\n",
    ] {
        let (folder, mut file) = load(written);
        assert_eq!(problems(&file).len(), 1, "{written}");

        let refused = reason(file.change_snippet(None, Some(snippet("New", "x", "", ""))));

        assert_eq!(
            refused,
            "what the file has at snippets must be Snippets, each under a line [[snippets]] with \
             a name and a text"
        );
        let kept = fs::read_to_string(folder.path().join("settings.toml")).unwrap();
        assert_eq!(kept, written);
    }
}
