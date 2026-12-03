//! Recording what was copied and listing it back: each kind of content, its
//! summary and full content, the order of the list, and copying something again.

mod support;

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
    assert_eq!(
        previews(&store.search("", 10)),
        ["invoice 4471", "something else"]
    );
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
