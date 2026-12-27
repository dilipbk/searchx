//! Which parts of a text the Preview colours as code (ADR 0018).

use ferrolight_core::{code_parts, CodeKind};

/// The parts of `text` as the file `name`, or as copied code for `None`, each
/// with its words; cut out in UTF-16 units, as the interfaces do.
fn parts(name: Option<&str>, text: &str) -> Vec<(CodeKind, String)> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let mut end = 0;
    code_parts(text, name)
        .into_iter()
        .map(|part| {
            assert!(part.start >= end, "parts are in order and never overlap");
            assert!(part.length > 0);
            end = part.start + part.length;
            let words = &units[part.start as usize..end as usize];
            (part.kind, String::from_utf16(words).unwrap())
        })
        .collect()
}

/// The parts of one kind.
fn only(kind: CodeKind, name: Option<&str>, text: &str) -> Vec<String> {
    let parts = parts(name, text).into_iter();
    parts.filter(|p| p.0 == kind).map(|p| p.1).collect()
}

fn comments(name: Option<&str>, text: &str) -> Vec<String> {
    only(CodeKind::Comment, name, text)
}

fn strings(name: Option<&str>, text: &str) -> Vec<String> {
    only(CodeKind::String, name, text)
}

fn numbers(text: &str) -> Vec<String> {
    only(CodeKind::Number, Some("a.rs"), text)
}

fn keywords(name: Option<&str>, text: &str) -> Vec<String> {
    only(CodeKind::Keyword, name, text)
}

const NONE: [&str; 0] = [];

#[test]
fn a_line_of_code_has_its_four_kinds_of_parts() {
    let of = |kind, words: &str| (kind, words.to_string());

    assert_eq!(
        parts(Some("a.rs"), "let é = \"😀 yes\" + 12; // why"),
        [
            of(CodeKind::Keyword, "let"),
            of(CodeKind::String, "\"😀 yes\""),
            of(CodeKind::Number, "12"),
            of(CodeKind::Comment, "// why"),
        ]
    );
}

#[test]
fn text_that_is_not_code_has_no_parts() {
    for name in ["a.txt", "a.md", "a.csv", "a.log", "README", "a.unknown", ""] {
        let prose = "if it's \"for\" 12 // of these";
        assert!(parts(Some(name), prose).is_empty(), "{name}");
    }
    assert!(parts(None, "").is_empty());
}

#[test]
fn a_language_has_its_own_comments() {
    assert_eq!(
        comments(Some("a.js"), "a /* b\nc */ d // e\nf"),
        ["/* b\nc */", "// e"]
    );
    assert_eq!(
        comments(Some("a.py"), "7 // 2 # half\n#x"),
        ["# half", "#x"]
    );
    assert_eq!(comments(Some("Makefile"), "# all"), ["# all"]);
    assert_eq!(comments(Some("/a.b/Makefile"), "# all"), ["# all"]);
    assert_eq!(comments(Some("C:\\a.b\\Makefile"), "# all"), ["# all"]);
    assert_eq!(comments(Some(".zshrc"), "echo ${#a} $# # c"), ["# c"]);
    assert_eq!(comments(Some("a.sql"), "select 1 --one"), ["--one"]);
    assert_eq!(
        comments(Some("a.css"), "a { color: #fff } /* b */"),
        ["/* b */"]
    );
    assert_eq!(
        comments(Some("A.HTML"), "<p>// no</p><!-- yes\n-->"),
        ["<!-- yes\n-->"]
    );
    assert_eq!(
        comments(Some("a.c"), "a /* cut"),
        ["/* cut"],
        "a file read in part"
    );
}

#[test]
fn addresses_paths_and_options_are_not_comments() {
    for text in [
        "curl https://example.com//a",
        "open file:///etc/hosts",
        "rm -rf build/*",
        "git checkout -- a.txt",
        "echo $# ${#a}",
        "#include <a.h>",
        "color: #fff",
    ] {
        assert_eq!(comments(None, text), NONE, "{text}");
    }
}

#[test]
fn copied_code_of_no_known_language_has_the_comments_that_are_certain() {
    assert_eq!(comments(None, "a(); // b"), ["// b"]);
    assert_eq!(comments(None, "npm install # first"), ["# first"]);
    assert_eq!(comments(None, "#!/bin/sh\nls"), ["#!/bin/sh"]);
    assert_eq!(comments(None, "-- all of them\nlet a"), ["-- all of them"]);
}

#[test]
fn a_string_ends_at_its_quote_or_with_its_line() {
    let js = Some("a.js");
    assert_eq!(strings(js, r#"a("b \" c", 'd')"#), [r#""b \" c""#, "'d'"]);
    assert_eq!(strings(js, "it is 5\" wide\nb(\"c\")"), ["\"c\""]);
    assert_eq!(strings(js, "`a\nb`"), ["`a\nb`"]);
    assert_eq!(strings(js, "a ` b"), NONE);
    assert_eq!(
        strings(Some("a.py"), "\"\"\"a\n'b\"\"\" + 'c'"),
        ["\"\"\"a\n'b\"\"\"", "'c'"]
    );
    assert_eq!(strings(js, "\"a // b\""), ["\"a // b\""]);
}

#[test]
fn an_apostrophe_or_a_lifetime_starts_no_string() {
    assert_eq!(strings(None, "don't; can't"), NONE);
    assert_eq!(strings(Some("a.py"), "f'a' + rb'c'"), ["'a'", "'c'"]);
    let rust = "fn a<'a>(b: &'a str, c: &'static str) { ['d', '\\'', '\\u{41}'] }";
    for name in [Some("a.rs"), None] {
        assert_eq!(strings(name, rust), ["'d'", "'\\''", "'\\u{41}'"]);
        assert_eq!(keywords(name, rust), ["fn"]);
    }
}

#[test]
fn numbers_are_whole_and_apart_from_names() {
    assert_eq!(
        numbers("1 2.5 0xFF_u8 1_000 3f32 10px 0..9 -4"),
        ["1", "2.5", "0xFF_u8", "1_000", "3f32", "10px", "0", "9", "4"]
    );
    assert_eq!(numbers("a1 v1.6.0 3f2a9c1 #12 b_2 é3"), NONE);
}

#[test]
fn keywords_are_whole_words_that_are_not_names() {
    let js = Some("a.js");
    assert_eq!(
        keywords(js, "if (a) return this.b; else format"),
        ["if", "return", "this", "else"]
    );
    assert_eq!(
        keywords(
            js,
            "a.default --if for-each { type: 1 } class=\"b\" a/for/b $if"
        ),
        NONE
    );
    assert_eq!(
        keywords(js, "switch (a) { default: b }"),
        ["switch", "default"]
    );
    assert_eq!(
        keywords(Some("a.py"), "x = None if not a else True"),
        ["None", "if", "not", "else", "True"]
    );
    assert_eq!(
        keywords(Some("a.sql"), "SELECT a from b"),
        ["SELECT", "from"]
    );
    assert_eq!(keywords(None, "select a FROM b"), ["select", "FROM"]);
}

#[test]
fn data_and_styles_have_no_keywords_but_their_constants() {
    assert_eq!(
        keywords(Some("a.json"), "{\"if\": true, \"b\": null}"),
        ["true", "null"]
    );
    assert_eq!(
        keywords(Some("a.yml"), "note: use this for that\non: false"),
        ["false"]
    );
    assert_eq!(keywords(Some("a.css"), "a { position: static }"), NONE);
}

#[test]
fn markup_has_its_tags_and_what_they_say_and_the_code_in_it() {
    let html = "<!doctype html><a href=\"b\" for='c'>it's \"for\" 12</a>\
        <script type=\"d\">if (1<b) \"e\" // f\n</script><i>if</i>";

    assert_eq!(
        keywords(Some("a.html"), html),
        ["doctype", "a", "a", "script", "if", "script", "i", "i"]
    );
    assert_eq!(strings(None, html), ["\"b\"", "'c'", "\"d\"", "\"e\""]);
    assert_eq!(comments(None, html), ["// f"]);
}

/// Whatever a text holds, its parts are cut out of it whole, and a text made to
/// be slow is read in one pass.
#[test]
fn any_text_is_read_whole_and_in_one_pass() {
    let pieces = [
        "\"", "'", "`", "\\", "/*", "*/", "//", "#", "--", "<", "<a ", ">", "<!--", "<script>",
        "é", "😀", "1", "if", " ", "\n", "\r\n", "&'", "'''", "\"\"\"", "$", "0x", "</script",
    ];
    let names = [
        None,
        Some("a.rs"),
        Some("a.py"),
        Some("a.sql"),
        Some("a.html"),
        Some("a.yml"),
    ];
    let mut seed = 7_u64;
    for _ in 0..2_000 {
        let text: String = (0..16)
            .map(|_| {
                seed = seed
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963);
                pieces[(seed >> 33) as usize % pieces.len()]
            })
            .collect();
        for name in names {
            parts(name, &text);
        }
    }
    let started = std::time::Instant::now();
    for piece in pieces
        .iter()
        .chain(&["\\\"", "' \\", "<a '", "<a \"\\", " /*", "<script"])
    {
        let text = piece.repeat(100_000 / piece.len());
        for name in names {
            code_parts(&text, name);
        }
    }
    let took = started.elapsed();
    assert!(took.as_secs() < 20, "took {took:?}");
}
