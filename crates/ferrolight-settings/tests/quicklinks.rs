//! Quicklinks in the settings file: reading them, what an address and a
//! Keyword may be, and changing the list (ADR 0019).

mod support;

use ferrolight_settings::{Quicklink, SetError, SettingsFile, Value};
use support::TempFolder;

fn link(name: &str, keyword: Option<&str>, address: &str) -> Quicklink {
    Quicklink {
        name: name.into(),
        keyword: keyword.map(Into::into),
        address: address.into(),
        hotkey: None,
    }
}

/// Changes the Quicklink at `at` in the settings to `link`, or adds it when
/// there is none there.
fn set(file: &mut SettingsFile, at: usize, link: Quicklink) -> Result<(), SetError> {
    let there = file.settings().quicklinks.get(at);
    let address = there.map(|there| there.address.clone());
    file.change_quicklink(address.as_deref(), Some(link))
}

/// Removes the Quicklink at `at` in the settings.
fn remove(file: &mut SettingsFile, at: usize) -> Result<(), SetError> {
    let address = file.settings().quicklinks[at].address.clone();
    file.change_quicklink(Some(&address), None)
}

/// The names of the Quicklinks in a settings file holding `text`, and what
/// was wrong with it: each problem's line and message.
fn read(text: &str) -> (Vec<String>, Vec<(Option<usize>, String)>) {
    let folder = TempFolder::with_settings("quicklinks", text);
    let file = SettingsFile::load(folder.path());
    let names = file.settings().quicklinks.iter();
    let problems = file.problems().iter();
    (
        names.map(|link| link.name.clone()).collect(),
        problems
            .map(|problem| {
                assert_eq!(problem.key, "web.quicklinks");
                (problem.line, problem.message.clone())
            })
            .collect(),
    )
}

/// What is wrong with a Quicklink to `address`, if anything.
fn refused(address: &str) -> Option<String> {
    let folder = TempFolder::new("address");
    let mut file = SettingsFile::load(folder.path());
    let count = file.settings().quicklinks.len();
    match set(&mut file, count, link("Test", Some("test"), address)) {
        Ok(()) => None,
        Err(SetError::Invalid(reason)) => Some(reason),
        Err(error) => panic!("{address}: {error}"),
    }
}

#[test]
fn a_file_that_lists_none_has_the_six_that_come_with_ferrolight() {
    let keywords = |file: &SettingsFile| -> Vec<String> {
        let links = file.settings().quicklinks.iter();
        links.filter_map(|link| link.keyword.clone()).collect()
    };
    let six = ["g", "ddg", "yt", "w", "gh", "maps"];

    let new = TempFolder::new("new");
    let file = SettingsFile::load(new.path());
    assert_eq!(keywords(&file), six);
    assert!(file.problems().is_empty(), "{:?}", file.problems());

    let old = TempFolder::with_settings("old", "[web]\nsearch_engine = \"kagi\"\n");
    assert_eq!(keywords(&SettingsFile::load(old.path())), six);
}

#[test]
fn the_ones_that_come_with_ferrolight_could_be_added_by_a_person() {
    let folder = TempFolder::with_settings("built-in", "[web]\nquicklinks = []\n");
    let mut file = SettingsFile::load(folder.path());
    let six = ferrolight_settings::Settings::default().quicklinks;
    for (at, link) in six.iter().enumerate() {
        set(&mut file, at, link.clone()).unwrap();
    }
    assert_eq!(file.settings().quicklinks, six);
}

#[test]
fn a_file_that_lists_some_has_only_those_and_an_empty_list_has_none() {
    let listed = "[[web.quicklinks]]\nname = \"Standup\"\naddress = \"https://notes.example/standup\"\n\n[[web.quicklinks]]\nname = \"Jira\"\nkeyword = \"j\"\naddress = \"https://jira.example/browse/{query}\"\n";
    assert_eq!(
        read(listed),
        (vec!["Standup".into(), "Jira".into()], vec![])
    );
    assert_eq!(read("[web]\nquicklinks = []\n"), (vec![], vec![]));
    let inline = "[web]\nquicklinks = [{ name = \"Notes\", address = \"obsidian://open\" }]\n";
    assert_eq!(read(inline), (vec!["Notes".into()], vec![]));
}

#[test]
fn a_mistake_leaves_out_that_quicklink_alone_and_says_where() {
    let text = "[[web.quicklinks]]\nname = \"Secret\"\naddress = \"file:///etc/passwd\"\n\n[[web.quicklinks]]\nname = \"Good\"\nkeyword = \"good\"\naddress = \"https://good.example/\"\n\n[[web.quicklinks]]\nkeyword = \"x\"\naddress = \"https://x.example/\"\n\n[[web.quicklinks]]\nname = \"Copy\"\nkeyword = \"GOOD\"\naddress = \"https://copy.example/\"\n";
    let (names, problems) = read(text);
    assert_eq!(names, ["Good"]);
    let lines: Vec<_> = problems.iter().map(|(line, _)| *line).collect();
    assert_eq!(lines, [Some(1), Some(10), Some(14)], "{problems:?}");
    assert!(problems[0].1.contains("Secret") && problems[0].1.contains("file:"));
    assert!(problems[1].1.contains("name"));
    assert!(problems[2].1.contains("GOOD") && problems[2].1.contains("Good"));
}

#[test]
fn what_is_not_a_quicklink_is_reported() {
    let (names, problems) = read("[web]\nquicklinks = \"google\"\n");
    assert_eq!(names.len(), 6, "the setting has its default");
    assert_eq!(problems.len(), 1);

    let (names, problems) = read("[web]\nquicklinks = [\"google\"]\n");
    assert!(names.is_empty());
    assert_eq!(problems.len(), 1);

    let (names, problems) =
        read("[[web.quicklinks]]\nname = \"A\"\naddress = \"https://a.example/\"\ncolour = 1\n");
    assert_eq!(names, ["A"], "a setting not known does no harm");
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].0, Some(4));
    assert!(problems[0].1.contains("colour"), "{problems:?}");

    let (names, problems) =
        read("[[web.quicklinks]]\nname = 5\naddress = \"https://a.example/\"\n");
    assert!(names.is_empty());
    assert_eq!(problems.len(), 1);
}

#[test]
fn web_addresses_and_app_links_may_be_opened() {
    for address in [
        "https://example.com/?q={query}",
        "http://localhost:8080/{query}/{query}",
        "HTTPS://Example.com",
        "slack://channel?id=C1",
        "obsidian://search?query={query}",
        "dict://{query}",
        "mailto:{query}",
        "x-apple.systempreferences:com.apple.preference",
    ] {
        assert_eq!(refused(address), None, "{address}");
    }
}

#[test]
fn files_scripts_and_what_runs_programs_are_refused() {
    for address in [
        "file:///Applications/Calculator.app",
        "FILE:///C:/Windows/System32/calc.exe",
        "javascript:alert(1)",
        "vbscript:msgbox",
        "data:text/html,x",
        "shell:startup",
        "ms-msdt:/id PCWDiagnostic",
        "search-ms:query=x",
        // The same search of a folder on the network as search-ms:.
        "search:query=x&crumb=location:\\\\server\\share",
        // Can stand before any other address.
        "URL:file:///C:/Windows/System32/calc.exe",
        // No scheme at all.
        "",
        "example.com",
        "/usr/bin/true",
        "\\\\server\\share",
        "calc.exe",
        "C:\\Windows\\System32\\calc.exe",
        "C:/Windows/System32/calc.exe",
        "://example.com",
        "1a://example.com",
        // No site.
        "https:",
        "https://",
        "https:///path",
        "https:example.com",
        // One site to a browser and another to macOS.
        "https://google.com\\@evil.example/",
        "https://example.com/a\\b",
        // White space and line ends.
        "https://example.com/a b",
        "https://example.com/\na",
        "https://example.com/\u{0}",
    ] {
        assert!(refused(address).is_some(), "{address:?}");
    }
}

#[test]
fn the_words_never_choose_the_site_or_the_app() {
    for address in [
        "{query}",
        "{query}://example.com",
        "https:{query}",
        "https://{query}",
        "https://{query}.example.com/",
        "https://example.com:{query}/",
        "https://{query}@example.com/",
        "https://example.com{query}",
    ] {
        assert!(refused(address).is_some(), "{address}");
    }
    assert_eq!(refused("https://example.com?q={query}"), None);
    assert_eq!(refused("https://example.com#{query}"), None);
}

#[test]
fn a_keyword_is_one_word_that_starts_with_a_letter() {
    let folder = TempFolder::new("keyword");
    let mut file = SettingsFile::load(folder.path());
    let count = file.settings().quicklinks.len();
    let mut set = |keyword: Option<&str>, address: &str| {
        set(&mut file, count, link("Test", keyword, address))
    };
    for keyword in ["", " ", "a b", "1a", "/a", "=", "-x", "a\tb"] {
        let refused = set(Some(keyword), "https://example.com/{query}");
        assert!(matches!(refused, Err(SetError::Invalid(_))), "{keyword:?}");
    }
    // Words need a Keyword to follow.
    assert!(matches!(
        set(None, "https://example.com/{query}"),
        Err(SetError::Invalid(_))
    ));
    set(None, "https://example.com/").unwrap();
    // It is in place of the one just added from here on.
    for keyword in ["x", "G2", "नेपाल", "é", "c++"] {
        set(Some(keyword), "https://example.com/{query}").unwrap();
    }
}

#[test]
fn a_keyword_that_is_taken_is_refused_and_says_by_what() {
    let folder = TempFolder::new("taken");
    let mut file = SettingsFile::load(folder.path());
    let before = folder.settings_text();
    let refused = set(
        &mut file,
        6,
        link("Gitea", Some("G"), "https://gitea.example/{query}"),
    );
    let Err(SetError::Invalid(reason)) = refused else {
        panic!("{refused:?}");
    };
    assert!(reason.contains("Google"), "{reason}");
    assert_eq!(folder.settings_text(), before, "nothing was written");
    // What the search takes for the same letter is the same Keyword.
    for (n, (keyword, same)) in [("é", "E"), ("Й", "и"), ("ｇ", "g")]
        .into_iter()
        .enumerate()
    {
        let (address, other) = ("https://a.example/{query}", "https://b.example/{query}");
        let text = format!("[[web.quicklinks]]\nname = \"Mine\"\nkeyword = \"{keyword}\"\naddress = \"{address}\"\n");
        let folder = TempFolder::with_settings(&format!("same-{n}"), &text);
        let mut file = SettingsFile::load(folder.path());
        let refused = set(&mut file, 1, link("Other", Some(same), other));
        assert!(
            matches!(refused, Err(SetError::Invalid(_))),
            "{keyword} {same}"
        );
    }
    // A Quicklink may keep its own.
    set(
        &mut file,
        0,
        link("Search", Some("G"), "https://www.google.com/{query}"),
    )
    .unwrap();
    assert_eq!(file.settings().quicklinks[0].name, "Search");
}

#[test]
fn the_first_change_writes_the_whole_list_and_keeps_the_rest_of_the_file() {
    let original = "# Mine\n[web]\n# The engine I like.\nsearch_engine = \"kagi\" # for now\n\n[privacy]\n# Rates\ndownload_exchange_rates = false\n";
    let folder = TempFolder::with_settings("first", original);
    let mut file = SettingsFile::load(folder.path());
    let jira = link("Jira", Some("j"), "https://jira.example/browse/{query}");
    set(&mut file, 6, jira.clone()).unwrap();

    let text = folder.settings_text();
    for line in original.lines() {
        assert!(text.contains(line), "{line:?} is kept in\n{text}");
    }
    assert_eq!(text.matches("[[web.quicklinks]]").count(), 7, "{text}");
    let reread = SettingsFile::load(folder.path());
    assert!(reread.problems().is_empty(), "{:?}", reread.problems());
    assert_eq!(reread.settings(), file.settings());
    assert_eq!(reread.settings().quicklinks.len(), 7);
    assert_eq!(reread.settings().quicklinks[6], jira);
    assert!(!reread.settings().download_exchange_rates);
}

#[test]
fn changing_one_quicklink_changes_only_its_lines() {
    let original = "[[web.quicklinks]]\n# For work\nname = \"Jira\" # ours\nkeyword = \"j\"\naddress = \"https://jira.example/{query}\"\ncolour = 1\n\n[[web.quicklinks]]\nname = \"Notes\"\naddress = \"obsidian://open\"\n";
    let folder = TempFolder::with_settings("one", original);
    let mut file = SettingsFile::load(folder.path());
    set(
        &mut file,
        0,
        link("Tickets", Some("j"), "https://jira.example/{query}"),
    )
    .unwrap();
    assert_eq!(
        folder.settings_text(),
        original.replace("\"Jira\"", "\"Tickets\"")
    );
    // A Keyword taken away leaves no line behind.
    set(&mut file, 0, link("Tickets", None, "https://jira.example/")).unwrap();
    assert!(!folder.settings_text().contains("keyword"));
    assert_eq!(file.settings().quicklinks[0].keyword, None);
}

#[test]
fn a_quicklink_left_out_for_a_mistake_is_kept_in_the_file_by_a_change_to_another() {
    let original = "[[web.quicklinks]]\nname = \"Bad\"\naddress = \"file:///etc\"\n\n[[web.quicklinks]]\nname = \"Good\"\naddress = \"https://good.example/\"\n";
    let folder = TempFolder::with_settings("bad", original);
    let mut file = SettingsFile::load(folder.path());
    // The first Ferrolight could use, which is the second in the file.
    set(&mut file, 0, link("Better", None, "https://good.example/")).unwrap();
    assert_eq!(
        folder.settings_text(),
        original.replace("\"Good\"", "\"Better\"")
    );
    remove(&mut file, 0).unwrap();
    assert!(folder.settings_text().contains("file:///etc"));
    assert!(file.settings().quicklinks.is_empty());
}

#[test]
fn removing_every_quicklink_leaves_none_and_not_the_six_again() {
    let folder = TempFolder::new("remove");
    let mut file = SettingsFile::load(folder.path());
    for left in (0..6).rev() {
        remove(&mut file, 0).unwrap();
        assert_eq!(file.settings().quicklinks.len(), left);
    }
    let reread = SettingsFile::load(folder.path());
    assert!(reread.settings().quicklinks.is_empty());
    assert!(reread.problems().is_empty(), "{:?}", reread.problems());
    // And one can be added again.
    let notes = link("Notes", None, "obsidian://open");
    set(&mut file, 0, notes.clone()).unwrap();
    assert_eq!(
        SettingsFile::load(folder.path()).settings().quicklinks,
        [notes]
    );
}

#[test]
fn comments_beside_a_quicklink_stay_when_it_goes() {
    // What a new file says about Quicklinks stands above the first of them.
    let new = TempFolder::new("comments");
    let mut file = SettingsFile::load(new.path());
    let comments = |text: &str| -> Vec<String> {
        let lines = text.lines().filter(|line| line.starts_with('#'));
        lines.map(str::to_string).collect()
    };
    let before = comments(&new.settings_text());
    while !file.settings().quicklinks.is_empty() {
        remove(&mut file, 0).unwrap();
        assert_eq!(comments(&new.settings_text()), before);
    }
    set(&mut file, 0, link("Notes", None, "obsidian://open")).unwrap();
    assert_eq!(comments(&new.settings_text()), before);

    let table = |name: &str| {
        format!("[[web.quicklinks]]\nname = \"{name}\"\naddress = \"https://{name}.example/\"\n")
    };
    let (one, two) = (table("one"), table("two"));
    let text = format!("# Mine\n{one}\n# Work\n{two}\n# The end\n");
    for (removed, left) in [
        (0, format!("# Mine\n\n# Work\n{two}\n# The end\n")),
        (1, format!("# Mine\n{one}\n# Work\n\n# The end\n")),
    ] {
        let folder = TempFolder::with_settings("comment", &text);
        let mut file = SettingsFile::load(folder.path());
        remove(&mut file, removed).unwrap();
        assert_eq!(folder.settings_text(), left);
    }

    for (text, at) in [
        ("[web]\n# Mine\nquicklinks = [] # none for now\n", 0),
        (
            "[web]\nquicklinks = [\n  # Mine\n  { name = \"One\", address = \"https://one.example/\" }, # none for now\n  { name = \"Two\", address = \"https://two.example/\" },\n]\n",
            2,
        ),
    ] {
        let folder = TempFolder::with_settings("comment", text);
        let mut file = SettingsFile::load(folder.path());
        set(&mut file, at, link("Notes", None, "obsidian://open"))
            .unwrap();
        while !file.settings().quicklinks.is_empty() {
            for comment in ["# Mine", "# none for now"] {
                let text = folder.settings_text();
                assert!(text.contains(comment), "{comment} is kept in\n{text}");
            }
            remove(&mut file, 0).unwrap();
        }
        let text = folder.settings_text();
        assert!(text.contains("# Mine") && text.contains("# none for now"), "{text}");
        assert!(SettingsFile::load(folder.path()).problems().is_empty());
    }
}

#[test]
fn a_list_written_in_one_line_or_with_dots_is_changed_too() {
    let notes = link("Notes", None, "obsidian://open");
    let mine = link("Mine", Some("m"), "https://mine.example/{query}");
    for text in [
        "[web]\nquicklinks = [{ name = \"Notes\", address = \"obsidian://open\" }]\n",
        "web.quicklinks = [{ name = \"Notes\", address = \"obsidian://open\" }]\n",
        "web = { quicklinks = [{ name = \"Notes\", address = \"obsidian://open\" }] }\n",
    ] {
        let folder = TempFolder::with_settings("inline", text);
        let mut file = SettingsFile::load(folder.path());
        set(&mut file, 1, mine.clone()).unwrap();
        let both = SettingsFile::load(folder.path());
        assert!(both.problems().is_empty(), "{:?}", both.problems());
        assert_eq!(both.settings().quicklinks, [notes.clone(), mine.clone()]);
        remove(&mut file, 0).unwrap();
        let one = SettingsFile::load(folder.path());
        assert_eq!(
            one.settings().quicklinks,
            std::slice::from_ref(&mine),
            "{text}"
        );
    }
    for text in [
        "web.search_engine = \"kagi\"\n",
        "web = { search_engine = \"kagi\" }\n",
        "",
    ] {
        let folder = TempFolder::with_settings("dotted", text);
        let mut file = SettingsFile::load(folder.path());
        set(&mut file, 6, mine.clone()).unwrap();
        let reread = SettingsFile::load(folder.path());
        assert!(reread.problems().is_empty(), "{:?}", reread.problems());
        assert_eq!(reread.settings().quicklinks.len(), 7, "{text}");
        assert_eq!(reread.settings(), file.settings());
    }
}

#[test]
fn a_change_is_to_the_quicklink_with_that_address_wherever_it_is_now() {
    let table = |name: &str| {
        format!("[[web.quicklinks]]\nname = \"{name}\"\naddress = \"https://{name}.example/\"\n\n")
    };
    let folder = TempFolder::with_settings("stale", &table("one"));
    let mut file = SettingsFile::load(folder.path());
    // Another one is first since, and another change has read the file since.
    let edited = [table("new"), table("one")].concat();
    std::fs::write(folder.settings_path(), edited).unwrap();
    file.set("general.theme", Value::Text("dark".into()))
        .unwrap();
    file.change_quicklink(Some("https://one.example/"), None)
        .unwrap();
    let names: Vec<_> = file.settings().quicklinks.iter().map(|l| &l.name).collect();
    assert_eq!(names, ["new"]);

    // It is gone since.
    let gone = table("other");
    std::fs::write(folder.settings_path(), &gone).unwrap();
    let notes = link("Notes", None, "obsidian://open");
    for change in [None, Some(notes)] {
        let refused = file.change_quicklink(Some("https://new.example/"), change);
        assert!(matches!(refused, Err(SetError::Invalid(_))), "{refused:?}");
        assert_eq!(folder.settings_text(), gone);
        assert_eq!(file.settings().quicklinks[0].name, "other");
    }
}

#[test]
fn no_two_have_the_same_address() {
    let one = "[[web.quicklinks]]\nname = \"One\"\naddress = \"https://a.example/\"\n\n";
    let text = format!("{one}{}", one.replace("One", "Two"));
    let (names, problems) = read(&text);
    assert_eq!(names, ["One"]);
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].0, Some(5));
    assert!(problems[0].1.contains("One"), "{}", problems[0].1);

    let folder = TempFolder::with_settings("address", one);
    let mut file = SettingsFile::load(folder.path());
    let same = link("Two", None, " https://a.example/ ");
    let refused = set(&mut file, 1, same.clone());
    let Err(SetError::Invalid(reason)) = refused else {
        panic!("{refused:?}");
    };
    assert!(reason.contains("One"), "{reason}");
    // A Quicklink may keep its own.
    set(&mut file, 0, same).unwrap();
    assert_eq!(file.settings().quicklinks[0].name, "Two");
}

#[test]
fn no_change_and_a_damaged_file_are_refused() {
    let folder = TempFolder::new("none");
    let mut file = SettingsFile::load(folder.path());
    assert!(file.change_quicklink(None, None).is_err());

    let damaged = TempFolder::with_settings("damaged", "[web\n");
    let mut file = SettingsFile::load(damaged.path());
    let notes = link("Notes", None, "obsidian://open");
    let refused = file.change_quicklink(None, Some(notes));
    assert!(matches!(refused, Err(SetError::Damaged)), "{refused:?}");
    assert_eq!(damaged.settings_text(), "[web\n");
}

#[test]
fn words_are_filled_in_encoded_wherever_the_address_asks_for_them() {
    let site = link("A", Some("a"), "https://example.com/{query}?q={query}");
    let filled = |words: &str| site.address_for(words);
    assert_eq!(
        filled("rust tauri"),
        "https://example.com/rust%20tauri?q=rust%20tauri"
    );
    assert_eq!(
        filled("a/../b?c=d&e#f%+\"{query}"),
        "https://example.com/a%2F..%2Fb%3Fc%3Dd%26e%23f%25%2B%22%7Bquery%7D?q=a%2F..%2Fb%3Fc%3Dd%26e%23f%25%2B%22%7Bquery%7D"
    );
    assert_eq!(
        link("Mail", Some("m"), "mailto:{query}").address_for("नेपाल"),
        "mailto:%E0%A4%A8%E0%A5%87%E0%A4%AA%E0%A4%BE%E0%A4%B2"
    );
}

#[test]
fn the_site_shown_is_the_one_the_words_go_to() {
    for (address, site) in [
        ("https://www.google.com/search?q={query}", "google.com"),
        ("https://en.wikipedia.org/w/index.php", "en.wikipedia.org"),
        ("http://localhost:8080/x", "localhost:8080"),
        ("HTTPS://WWW.Example.com", "Example.com"),
        ("https://example.com?q=1", "example.com"),
        // What is before an @ is a name to sign in with, not the site.
        ("https://google.com@evil.example/", "evil.example"),
        // Browsers read a backslash as a slash.
        ("https://evil.example\\@google.com/", "evil.example"),
        ("obsidian://open?vault=x", "obsidian:"),
        ("mailto:a@example.com", "mailto:"),
    ] {
        assert_eq!(link("A", None, address).site(), site, "{address}");
    }
}

#[test]
fn a_setting_added_beside_quicklinks_goes_in_its_own_table() {
    let folder = TempFolder::with_settings(
        "beside",
        "[general]\ntheme = \"dark\"\n\n[[web.quicklinks]]\nname = \"One\"\naddress = \"https://one.example/\"\n",
    );
    let mut file = SettingsFile::load(folder.path());
    let kagi = ferrolight_settings::Value::Text("kagi".into());
    file.set("web.search_engine", kagi).unwrap();
    let reread = SettingsFile::load(folder.path());
    assert!(reread.problems().is_empty(), "{:?}", reread.problems());
    assert_eq!(reread.settings().search_engine.key(), "kagi");
    assert_eq!(reread.settings().quicklinks.len(), 1);
}

#[test]
fn the_example_in_a_new_file_works_once_its_comment_marks_are_taken_away() {
    let folder = TempFolder::new("example");
    SettingsFile::load(folder.path());
    let text = folder.settings_text();
    let (before, example) = text.split_once("# [[web.quicklinks]]").unwrap();
    // What comes after it says how to write a Snippet.
    let (example, _) = example.split_once("\n#\n").unwrap();
    let text = format!(
        "{before}[[web.quicklinks]]{}",
        example.replace("\n# ", "\n")
    );
    std::fs::write(folder.settings_path(), text).unwrap();
    let file = SettingsFile::load(folder.path());
    assert!(file.problems().is_empty(), "{:?}", file.problems());
    let six = ferrolight_settings::Settings::default().quicklinks;
    assert_eq!(file.settings().quicklinks, six[..1]);
}
