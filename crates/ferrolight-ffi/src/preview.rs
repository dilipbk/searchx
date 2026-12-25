//! The Preview of one app, file or folder, decided on and read by
//! ferrolight-core, held for the app to read.

use std::path::Path;

use ferrolight_core::{preview, Preview, Shows};

/// What [`crate::ferrolight_preview_contents`] reports.
pub(crate) const PREVIEW_ICON: u32 = 0;
pub(crate) const PREVIEW_TEXT: u32 = 1;
pub(crate) const PREVIEW_PICTURE: u32 = 2;

/// What the Preview of one app, file or folder shows, owning its text.
pub struct FerrolightPreview {
    preview: Preview,
}

impl FerrolightPreview {
    /// Reads the Preview of what is at `path`; an icon with no details for
    /// `None`, a path that is not UTF-8.
    pub(crate) fn read(path: Option<&str>) -> FerrolightPreview {
        FerrolightPreview {
            preview: preview(Path::new(path.unwrap_or_default())),
        }
    }

    /// The `FERROLIGHT_PREVIEW_` code of what it shows, and its text, empty
    /// unless it shows text.
    pub(crate) fn shows(&self) -> (u32, &str) {
        match &self.preview.shows {
            Shows::Icon => (PREVIEW_ICON, ""),
            Shows::Text(text) => (PREVIEW_TEXT, text),
            Shows::Picture => (PREVIEW_PICTURE, ""),
        }
    }

    pub(crate) fn size(&self) -> Option<u64> {
        self.preview.size
    }

    pub(crate) fn is_gone(&self) -> bool {
        self.preview.is_gone
    }

    pub(crate) fn modified(&self) -> Option<i64> {
        self.preview.modified
    }
}
