//! Recording what was copied and listing it back: each kind of content, its
//! summary and full content, the order of the list, and copying something again.

mod support;

use std::path::PathBuf;
use std::time::Duration;

use ferrolight_clipboard::{
    Content, ContentKind, Copied, Dimensions, ImageFormat, Recorded, SourceApp,
};
use support::{added, app, at, open, previews, TempFolder};

#[test]
fn a_copied_text_is_listed() {
    let folder = TempFolder::new("listed");
    let store = open(&folder);

    let recorded = store
        .record(Copied::text("Meet at the north entrance"), at(0))
        .unwrap();

    let listed = store.search("", 10);
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].kind, ContentKind::Text);
    assert_eq!(listed[0].preview, "Meet at the north entrance");
    assert_eq!(recorded, Recorded::Added(listed[0].id));
}

#[test]
fn a_listed_entry_shows_the_app_it_was_copied_from_and_when() {
    let folder = TempFolder::new("summary");
    let store = open(&folder);

    store
        .record(
            Copied::text("tracking number 1Z999AA10123456784")
                .with_source_app(app("com.apple.mail", "Mail")),
            at(45),
        )
        .unwrap();

    let listed = store.search("", 10);
    assert_eq!(listed[0].source_app_name.as_deref(), Some("Mail"));
    assert_eq!(listed[0].copied_at, at(45));
    assert!(!listed[0].pinned);
}

#[test]
fn a_preview_is_the_start_of_the_text_on_one_line_of_at_most_200_characters() {
    let folder = TempFolder::new("preview");
    let store = open(&folder);

    store
        .record(
            Copied::text(
                "  Minutes of the café meeting\n\n\t- budget approved for the new roof\r\n\
                 - next meeting on Thursday at the library, bring the signed forms and the \
                 keys to the shed; anyone who cannot come should send a note to the \
                 secretary before the end of the week\n",
            ),
            at(0),
        )
        .unwrap();

    assert_eq!(
        store.search("", 10)[0].preview,
        concat!(
            "Minutes of the café meeting - budget approved for ",
            "the new roof - next meeting on Thursday at the lib",
            "rary, bring the signed forms and the keys to the s",
            "hed; anyone who cannot come should send a note to ",
        )
    );
}

#[test]
fn times_are_kept_to_the_millisecond() {
    let folder = TempFolder::new("milliseconds");
    let store = open(&folder);

    let id = added(
        store
            .record(
                Copied::text("lunch at noon"),
                at(10) + Duration::from_nanos(1_234_567),
            )
            .unwrap(),
    );

    assert_eq!(
        store.search("", 10)[0].copied_at,
        at(10) + Duration::from_millis(1)
    );
    assert_eq!(
        store.get(id).unwrap().unwrap().copied_at,
        at(10) + Duration::from_millis(1)
    );
}

#[test]
fn entries_are_listed_newest_first() {
    let folder = TempFolder::new("newest");
    let store = open(&folder);

    store.record(Copied::text("first"), at(10)).unwrap();
    store.record(Copied::text("second"), at(20)).unwrap();
    store.record(Copied::text("third"), at(30)).unwrap();

    assert_eq!(
        previews(&store.search("", 10)),
        ["third", "second", "first"]
    );
}

#[test]
fn copying_the_same_content_again_moves_it_to_the_top_instead_of_keeping_it_twice() {
    let folder = TempFolder::new("again");
    let store = open(&folder);

    let id = added(store.record(Copied::text("invoice 4471"), at(10)).unwrap());
    store
        .record(Copied::text("something else"), at(20))
        .unwrap();

    let again = store.record(Copied::text("invoice 4471"), at(30)).unwrap();

    assert_eq!(again, Recorded::MovedToTop(id));
    let listed = store.search("", 10);
    assert_eq!(previews(&listed), ["invoice 4471", "something else"]);
    assert_eq!(listed[0].copied_at, at(30));
    assert_eq!(store.get(id).unwrap().unwrap().copied_at, at(30));
}

#[test]
fn the_history_is_kept_when_the_store_is_opened_again() {
    let folder = TempFolder::new("reopened");
    let id = {
        let store = open(&folder);
        store.record(Copied::text("older"), at(10)).unwrap();
        added(
            store
                .record(
                    Copied::text("newer").with_source_app(app("com.apple.Notes", "Notes")),
                    at(20),
                )
                .unwrap(),
        )
    };

    let store = open(&folder);

    assert_eq!(previews(&store.search("", 10)), ["newer", "older"]);
    let entry = store.get(id).unwrap().unwrap();
    assert_eq!(entry.content, Content::Text("newer".to_string()));
    assert_eq!(entry.source_app, app("com.apple.Notes", "Notes"));
    assert_eq!(entry.copied_at, at(20));
}

#[test]
fn the_whole_entry_is_fetched_by_its_id() {
    let folder = TempFolder::new("fetched");
    let store = open(&folder);

    let id = added(
        store
            .record(
                Copied::text("ssh deploy@build-07.internal")
                    .with_source_app(app("com.apple.Terminal", "Terminal")),
                at(90),
            )
            .unwrap(),
    );

    let entry = store.get(id).unwrap().unwrap();
    assert_eq!(entry.id, id);
    assert_eq!(
        entry.content,
        Content::Text("ssh deploy@build-07.internal".to_string())
    );
    assert_eq!(
        entry.source_app,
        SourceApp {
            identifier: Some("com.apple.Terminal".to_string()),
            name: Some("Terminal".to_string()),
        }
    );
    assert_eq!(entry.copied_at, at(90));
    assert!(!entry.pinned);
}

#[test]
fn rich_text_is_listed_by_its_plain_form_and_keeps_its_formatting() {
    let folder = TempFolder::new("rich");
    let store = open(&folder);

    let id = added(
        store
            .record(
                Copied::new(Content::RichText {
                    plain: "Quarterly results".to_string(),
                    html: Some(b"<p>Quarterly <b>results</b></p>".to_vec()),
                    rtf: Some(b"{\\rtf1 Quarterly {\\b results}}".to_vec()),
                }),
                at(0),
            )
            .unwrap(),
    );

    let listed = store.search("", 10);
    assert_eq!(listed[0].kind, ContentKind::RichText);
    assert_eq!(listed[0].preview, "Quarterly results");
    assert_eq!(
        store.get(id).unwrap().unwrap().content,
        Content::RichText {
            plain: "Quarterly results".to_string(),
            html: Some(b"<p>Quarterly <b>results</b></p>".to_vec()),
            rtf: Some(b"{\\rtf1 Quarterly {\\b results}}".to_vec()),
        }
    );
}

#[test]
fn an_image_is_listed_with_its_dimensions_and_keeps_its_format() {
    let folder = TempFolder::new("image");
    let store = open(&folder);

    let id = added(
        store
            .record(
                Copied::new(Content::Image {
                    bytes: vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 1, 2],
                    format: ImageFormat::Png,
                    dimensions: Some(Dimensions {
                        width: 640,
                        height: 480,
                    }),
                }),
                at(0),
            )
            .unwrap(),
    );

    let listed = store.search("", 10);
    assert_eq!(listed[0].kind, ContentKind::Image);
    assert_eq!(listed[0].preview, "");
    assert_eq!(
        listed[0].dimensions,
        Some(Dimensions {
            width: 640,
            height: 480
        })
    );
    assert_eq!(
        store.get(id).unwrap().unwrap().content,
        Content::Image {
            bytes: vec![0x89, b'P', b'N', b'G', 13, 10, 26, 10, 0, 1, 2],
            format: ImageFormat::Png,
            dimensions: Some(Dimensions {
                width: 640,
                height: 480,
            }),
        }
    );
}

#[test]
fn copied_files_are_listed_by_their_names_and_keep_their_paths() {
    let folder = TempFolder::new("files");
    let store = open(&folder);

    let id = added(
        store
            .record(
                Copied::new(Content::Files(vec![
                    PathBuf::from("/Users/ana/Documents/report.pdf"),
                    PathBuf::from("/Users/ana/Pictures/site plan.png"),
                ])),
                at(0),
            )
            .unwrap(),
    );

    let listed = store.search("", 10);
    assert_eq!(listed[0].kind, ContentKind::Files);
    assert_eq!(listed[0].preview, "report.pdf, site plan.png");
    assert_eq!(
        store.get(id).unwrap().unwrap().content,
        Content::Files(vec![
            PathBuf::from("/Users/ana/Documents/report.pdf"),
            PathBuf::from("/Users/ana/Pictures/site plan.png"),
        ])
    );
}

#[test]
fn debug_output_shows_the_kind_and_size_of_what_was_copied_and_nothing_of_it() {
    let folder = TempFolder::new("debug");
    let store = open(&folder);
    let copied = || {
        Copied::new(Content::RichText {
            plain: "MARKERPLAIN".to_string(),
            html: Some(b"MARKERHTML".to_vec()),
            rtf: None,
        })
        .with_source_app(app("org.example.MARKERID", "MARKERNAME"))
    };
    let id = added(store.record(copied(), at(10)).unwrap());

    let shown = [
        format!("{:?}", copied()),
        format!("{:?}", copied().source_app),
        format!("{:?}", store.get(id).unwrap().unwrap()),
        format!("{:?}", store.search("", 10)),
    ];

    for text in shown {
        for marker in ["MARKERPLAIN", "MARKERHTML", "MARKERID", "MARKERNAME"] {
            assert!(!text.contains(marker), "{marker} shown in {text}");
        }
    }
    assert_eq!(format!("{:?}", copied().content), "RichText (21 bytes)");
}
