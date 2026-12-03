//! The history on disk: encrypted with the key the app supplies, refused with
//! another key, reported when damaged, and erased on request.

mod support;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use ferrolight_clipboard::{
    ClipboardStore, Content, Copied, ImageFormat, OpenError, Settings, SourceApp,
};
use support::{at, open, previews, TempFolder, KEY};

/// Distinctive strings copied in every place an entry can hold them.
const MARKERS: [&str; 9] = [
    "QUOKKATEXT",
    "QUOKKAPLAIN",
    "QUOKKAHTML",
    "QUOKKARTF",
    "QUOKKAIMAGE",
    "QUOKKAPATH",
    "QUOKKAFILE",
    "QUOKKAAPPNAME",
    "QUOKKAAPPID",
];

fn record_markers(store: &ferrolight_clipboard::ClipboardStore) {
    let source_app = SourceApp {
        identifier: Some("org.example.QUOKKAAPPID".to_string()),
        name: Some("QUOKKAAPPNAME Notes".to_string()),
    };
    store
        .record(
            Copied::text("note QUOKKATEXT").with_source_app(source_app.clone()),
            at(10),
        )
        .unwrap();
    store
        .record(
            Copied::new(Content::RichText {
                plain: "QUOKKAPLAIN summary".to_string(),
                html: Some(b"<b>QUOKKAHTML</b>".to_vec()),
                rtf: Some(b"{\\rtf1 QUOKKARTF}".to_vec()),
            })
            .with_source_app(source_app.clone()),
            at(20),
        )
        .unwrap();
    store
        .record(
            Copied::new(Content::Image {
                bytes: b"\x89PNG QUOKKAIMAGE".to_vec(),
                format: ImageFormat::Png,
                dimensions: None,
            }),
            at(30),
        )
        .unwrap();
    store
        .record(
            Copied::new(Content::Files(vec![PathBuf::from(
                "/Users/ana/QUOKKAPATH/QUOKKAFILE.pdf",
            )])),
            at(40),
        )
        .unwrap();
}

/// The files in `folder` that hold `marker` as UTF-8, as UTF-16, or lowercased.
fn files_holding(folder: &Path, marker: &str) -> Vec<PathBuf> {
    let forms: Vec<Vec<u8>> = [marker.to_string(), marker.to_lowercase()]
        .iter()
        .flat_map(|form| {
            [
                form.as_bytes().to_vec(),
                form.encode_utf16().flat_map(u16::to_le_bytes).collect(),
            ]
        })
        .collect();
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let bytes = fs::read(path).unwrap();
            forms.iter().any(|form| {
                bytes
                    .windows(form.len())
                    .any(|window| window == form.as_slice())
            })
        })
        .collect()
}

/// The name and bytes of every file in `folder`.
fn every_file(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fs::read_dir(folder)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            let bytes = fs::read(&path).unwrap();
            (path, bytes)
        })
        .collect()
}

fn assert_no_file_holds_a_marker(folder: &Path) {
    for marker in MARKERS {
        assert_eq!(
            files_holding(folder, marker),
            Vec::<PathBuf>::new(),
            "{marker} is readable on disk"
        );
    }
}

#[test]
fn nothing_copied_can_be_read_in_the_files_on_disk() {
    let folder = TempFolder::new("encrypted");
    {
        let store = open(&folder);
        record_markers(&store);

        assert!(fs::read_dir(folder.path()).unwrap().count() > 0);
        assert_no_file_holds_a_marker(folder.path());
    }
    assert_no_file_holds_a_marker(folder.path());

    let store = open(&folder);
    assert_eq!(
        previews(&store.search("quokkatext", 10)),
        ["note QUOKKATEXT"]
    );
    assert_eq!(
        previews(&store.search("quokkaplain", 10)),
        ["QUOKKAPLAIN summary"]
    );
    assert_eq!(
        previews(&store.search("quokkapath", 10)),
        ["QUOKKAFILE.pdf"]
    );
    assert_eq!(store.search("quokkaappname", 10).len(), 2);
}

#[test]
fn a_store_refuses_to_open_with_another_key_even_when_it_is_empty() {
    let folder = TempFolder::new("empty-other-key");
    drop(open(&folder));

    let opened = ClipboardStore::open(folder.path(), [9; 32], Settings::default());

    assert!(matches!(opened, Err(OpenError::WrongKey)));
}

#[test]
fn opening_with_another_key_changes_nothing_on_disk() {
    let folder = TempFolder::new("other-key");
    {
        let store = open(&folder);
        store
            .record(Copied::text("kept with the first key"), at(10))
            .unwrap();
    }
    let before = every_file(folder.path());

    let opened = ClipboardStore::open(folder.path(), [9; 32], Settings::default());

    assert!(matches!(opened, Err(OpenError::WrongKey)));
    assert_eq!(every_file(folder.path()), before);
    assert_eq!(
        previews(&open(&folder).search("", 10)),
        ["kept with the first key"]
    );
}

#[test]
fn a_damaged_store_is_reported_and_left_as_it_is() {
    let folder = TempFolder::new("damaged");
    {
        let store = open(&folder);
        store
            .record(Copied::text("soon to be damaged"), at(10))
            .unwrap();
    }
    for path in every_file(folder.path()).keys() {
        fs::write(path, b"this is not a clipboard history").unwrap();
    }
    let before = every_file(folder.path());

    let opened = ClipboardStore::open(folder.path(), KEY, Settings::default());

    assert!(matches!(opened, Err(OpenError::Damaged(_))));
    assert_eq!(every_file(folder.path()), before);
}

#[test]
fn a_store_cut_short_is_reported_as_damaged() {
    let folder = TempFolder::new("cut-short");
    {
        let store = open(&folder);
        for n in 0..200 {
            store
                .record(
                    Copied::text(format!("entry {n} {}", "padding ".repeat(50))),
                    at(n),
                )
                .unwrap();
        }
    }
    for (path, bytes) in every_file(folder.path()) {
        fs::write(path, &bytes[..bytes.len() / 2]).unwrap();
    }

    let opened = ClipboardStore::open(folder.path(), KEY, Settings::default());

    assert!(matches!(opened, Err(OpenError::Damaged(_))));
}

#[test]
fn erasing_a_store_starts_it_over_and_leaves_other_files_alone() {
    let folder = TempFolder::new("erased");
    {
        let store = open(&folder);
        store
            .record(Copied::text("before erasing"), at(10))
            .unwrap();
    }
    for path in every_file(folder.path()).keys() {
        fs::write(path, b"this is not a clipboard history").unwrap();
    }
    let settings_file = folder.path().join("settings.toml");
    fs::write(&settings_file, b"retention_days = 30\n").unwrap();

    ClipboardStore::erase(folder.path()).unwrap();

    assert_eq!(
        every_file(folder.path()),
        BTreeMap::from([(settings_file, b"retention_days = 30\n".to_vec())])
    );
    let store = open(&folder);
    assert!(store.search("", 10).is_empty());
    store.record(Copied::text("after erasing"), at(20)).unwrap();
    assert_eq!(previews(&store.search("", 10)), ["after erasing"]);
}
