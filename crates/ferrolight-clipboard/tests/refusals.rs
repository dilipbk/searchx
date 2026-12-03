//! What the history refuses to keep: what password managers mark as concealed
//! or transient, empty content, and content over the size limits.

mod support;

use ferrolight_clipboard::{Content, Copied, ImageFormat, Recorded, Refusal};
use support::{added, app, at, open, TempFolder};

#[test]
fn content_marked_as_concealed_is_never_kept() {
    let folder = TempFolder::new("concealed");
    {
        let store = open(&folder);

        let recorded = store
            .record(
                Copied::text("correct horse battery staple")
                    .with_source_app(app("com.1password.1password", "1Password"))
                    .concealed(),
                at(10),
            )
            .unwrap();

        assert_eq!(recorded, Recorded::Refused(Refusal::Concealed));
        assert!(store.search("", 10).is_empty());
    }
    assert!(open(&folder).search("", 10).is_empty());
}

#[test]
fn content_marked_as_transient_is_never_kept() {
    let folder = TempFolder::new("transient");
    {
        let store = open(&folder);

        let recorded = store
            .record(
                Copied::text("one-time code 913 552")
                    .with_source_app(app("com.bitwarden.desktop", "Bitwarden"))
                    .transient(),
                at(10),
            )
            .unwrap();

        assert_eq!(recorded, Recorded::Refused(Refusal::Transient));
        assert!(store.search("", 10).is_empty());
    }
    assert!(open(&folder).search("", 10).is_empty());
}

#[test]
fn empty_content_is_not_kept() {
    let folder = TempFolder::new("empty");
    let store = open(&folder);

    for empty in [
        Content::Text(String::new()),
        Content::RichText {
            plain: String::new(),
            html: Some(Vec::new()),
            rtf: None,
        },
        Content::Image {
            bytes: Vec::new(),
            format: ImageFormat::Png,
            dimensions: None,
        },
        Content::Files(Vec::new()),
    ] {
        assert_eq!(
            store.record(Copied::new(empty), at(10)).unwrap(),
            Recorded::Refused(Refusal::Empty)
        );
    }
    assert!(store.search("", 10).is_empty());
}

#[test]
fn text_of_more_than_1_mib_is_not_kept() {
    let folder = TempFolder::new("large-text");
    let store = open(&folder);

    added(
        store
            .record(Copied::text("a".repeat(1_048_576)), at(10))
            .unwrap(),
    );
    assert_eq!(
        store
            .record(Copied::text("b".repeat(1_048_577)), at(20))
            .unwrap(),
        Recorded::Refused(Refusal::TooLarge)
    );
    assert_eq!(store.search("", 10).len(), 1);
}

#[test]
fn rich_text_counts_every_one_of_its_forms_against_the_1_mib_limit() {
    let folder = TempFolder::new("large-rich");
    let store = open(&folder);
    let rich = |plain: usize, html: usize, rtf: usize| {
        Copied::new(Content::RichText {
            plain: "p".repeat(plain),
            html: Some(vec![b'h'; html]),
            rtf: Some(vec![b'r'; rtf]),
        })
    };

    added(
        store
            .record(rich(524_288, 262_144, 262_144), at(10))
            .unwrap(),
    );
    assert_eq!(
        store
            .record(rich(524_288, 262_144, 262_145), at(20))
            .unwrap(),
        Recorded::Refused(Refusal::TooLarge)
    );
    assert_eq!(store.search("", 10).len(), 1);
}

#[test]
fn an_image_of_more_than_20_mib_is_not_kept() {
    let folder = TempFolder::new("large-image");
    let store = open(&folder);
    let image = |bytes: usize, fill: u8| {
        Copied::new(Content::Image {
            bytes: vec![fill; bytes],
            format: ImageFormat::Tiff,
            dimensions: None,
        })
    };

    added(store.record(image(20_971_520, 1), at(10)).unwrap());
    assert_eq!(
        store.record(image(20_971_521, 2), at(20)).unwrap(),
        Recorded::Refused(Refusal::TooLarge)
    );
    assert_eq!(store.search("", 10).len(), 1);
}
