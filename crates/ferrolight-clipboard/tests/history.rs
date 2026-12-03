//! Recording what was copied and listing it back: each kind of content, its
//! summary and full content, the order of the list, and copying something again.

mod support;

use ferrolight_clipboard::{ContentKind, Copied, Recorded};
use support::{at, open, TempFolder};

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
