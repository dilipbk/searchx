//! What each entry is listed as, for the icon beside it.

mod support;

use std::fs;
use std::path::PathBuf;

use ferrolight_clipboard::{ClipboardStore, Content, Copied, EntryType, ImageFormat};
use support::{added, app, at, open, TempFolder};

fn listed(store: &ClipboardStore) -> Vec<(EntryType, bool)> {
    let entries = store.search("", 50);
    entries
        .iter()
        .map(|entry| (entry.entry_type, entry.has_picture))
        .collect()
}

#[test]
fn entries_are_listed_as_what_they_are_also_after_a_restart() {
    let folder = TempFolder::new("entry-types");
    let receipts = folder.path().join("Receipts");
    fs::create_dir_all(&receipts).unwrap();
    let files = |paths: &[PathBuf]| Copied::new(Content::Files(paths.to_vec()));
    let copies = [
        Copied::text("Hello"),
        Copied::new(Content::RichText {
            plain: "https://example.com".to_string(),
            html: Some(b"<a>".to_vec()),
            rtf: None,
        }),
        Copied::text("npm install").with_source_app(app("com.apple.Terminal", "Terminal")),
        Copied::new(Content::Image {
            bytes: vec![1],
            format: ImageFormat::Png,
            dimensions: None,
        }),
        files(&[receipts]),
        files(&[PathBuf::from("/a/clip.mp4")]),
        files(&[PathBuf::from("/a/one.jpg")]),
        files(&[PathBuf::from("/a/one.jpg"), PathBuf::from("/a/two.jpg")]),
        files(&[PathBuf::from("/a/gone")]),
    ];
    let expected = [
        (EntryType::File, false),
        (EntryType::Image, false),
        (EntryType::Image, true),
        (EntryType::Video, false),
        (EntryType::Folder, false),
        (EntryType::Image, true),
        (EntryType::Code, false),
        (EntryType::Link, false),
        (EntryType::Text, false),
    ];

    let store = open(&folder);
    for (seconds, copied) in (0..).zip(copies) {
        added(store.record(copied, at(seconds)).unwrap());
    }
    assert!(listed(&store) == expected);
    drop(store);

    assert!(listed(&open(&folder)) == expected);
}
