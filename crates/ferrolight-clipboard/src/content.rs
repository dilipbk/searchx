//! What was copied, and where from.
//!
//! The `Debug` output of every type here that holds what was copied shows only
//! its kind and size, so nothing copied ever reaches a log.

use std::fmt;
use std::path::PathBuf;

/// What a clipboard entry holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContentKind {
    Text,
    RichText,
    Image,
    Files,
}

/// How an image's bytes are encoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ImageFormat {
    Png,
    Tiff,
    Jpeg,
    Gif,
    Heic,
    Bmp,
}

/// An image's size in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Dimensions {
    pub width: u32,
    pub height: u32,
}

/// What was copied.
#[derive(Clone, PartialEq, Eq)]
pub enum Content {
    /// Plain text.
    Text(String),
    /// Formatted text: its plain form, which is what is listed and searched, and
    /// the formatted forms it was copied with, so a paste can keep the formatting.
    RichText {
        plain: String,
        html: Option<Vec<u8>>,
        rtf: Option<Vec<u8>>,
    },
    /// An image: its encoded bytes, how they are encoded, and its size if known.
    Image {
        bytes: Vec<u8>,
        format: ImageFormat,
        dimensions: Option<Dimensions>,
    },
    /// Files and folders, by their paths.
    Files(Vec<PathBuf>),
}

impl Content {
    /// What this content is.
    pub fn kind(&self) -> ContentKind {
        match self {
            Content::Text(_) => ContentKind::Text,
            Content::RichText { .. } => ContentKind::RichText,
            Content::Image { .. } => ContentKind::Image,
            Content::Files(_) => ContentKind::Files,
        }
    }

    /// How many bytes this content holds: the text, every form of rich text, the
    /// image, or the paths of the files.
    pub fn size(&self) -> usize {
        match self {
            Content::Text(text) => text.len(),
            Content::RichText { plain, html, rtf } => {
                plain.len() + html.as_ref().map_or(0, Vec::len) + rtf.as_ref().map_or(0, Vec::len)
            }
            Content::Image { bytes, .. } => bytes.len(),
            Content::Files(paths) => paths.iter().map(|path| path.as_os_str().len()).sum(),
        }
    }
}

impl fmt::Debug for Content {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} ({} bytes)", self.kind(), self.size())
    }
}

/// The app something was copied from, as far as the app knows it.
///
/// It is kept encrypted like what was copied, and its `Debug` output does not
/// show it.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct SourceApp {
    /// Its stable identifier, such as a macOS bundle identifier.
    pub identifier: Option<String>,
    /// Its name as a person sees it.
    pub name: Option<String>,
}

impl fmt::Debug for SourceApp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SourceApp").finish_non_exhaustive()
    }
}

/// Something the app saw copied, to be recorded.
#[derive(Debug)]
pub struct Copied {
    pub content: Content,
    pub source_app: SourceApp,
    /// The app that copied it marked it as concealed, as password managers do
    /// for passwords. The store never keeps it.
    pub concealed: bool,
    /// The app that copied it marked it as transient: meant to be pasted once and
    /// not remembered, as password managers do for one-time codes. The store
    /// never keeps it.
    pub transient: bool,
}

impl Copied {
    /// `content`, from an app that is not known.
    pub fn new(content: Content) -> Self {
        Copied {
            content,
            source_app: SourceApp::default(),
            concealed: false,
            transient: false,
        }
    }

    /// Plain text, from an app that is not known.
    pub fn text(text: impl Into<String>) -> Self {
        Copied::new(Content::Text(text.into()))
    }

    /// The same, copied from `source_app`.
    pub fn with_source_app(self, source_app: SourceApp) -> Self {
        Copied { source_app, ..self }
    }

    /// The same, marked as concealed.
    pub fn concealed(self) -> Self {
        Copied {
            concealed: true,
            ..self
        }
    }

    /// The same, marked as transient.
    pub fn transient(self) -> Self {
        Copied {
            transient: true,
            ..self
        }
    }
}
