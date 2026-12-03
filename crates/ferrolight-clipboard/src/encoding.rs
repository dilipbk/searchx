//! How an entry's content and source app are written into bytes to be kept,
//! and read back.
//!
//! An entry is kept in two parts. Its `about` part holds the source app and
//! what a list and a search need: the text, the plain form of rich text, an
//! image's format and dimensions, the file paths. Its `payload` part holds the
//! rest, which only fetching the whole entry needs: the formatted forms of rich
//! text and an image's bytes. Opening the store reads only the `about` parts.

use std::path::{Path, PathBuf};

use crate::{Content, ContentKind, Dimensions, ImageFormat, SourceApp};

/// An entry's content and source app, written as its two kept parts.
pub(crate) struct Encoded {
    pub about: Vec<u8>,
    pub payload: Vec<u8>,
    /// The content alone, which is the same however and wherever it was copied.
    pub content: Vec<u8>,
}

/// What an entry's `about` part holds.
pub(crate) struct About {
    pub source_app: SourceApp,
    pub described: Described,
}

/// The part of an entry's content that its `about` part holds.
pub(crate) enum Described {
    Text(String),
    RichText(String),
    Image {
        format: ImageFormat,
        dimensions: Option<Dimensions>,
    },
    Files(Vec<PathBuf>),
}

pub(crate) fn encode(content: &Content, source_app: &SourceApp) -> Encoded {
    let mut described = Writer::default();
    let mut payload = Writer::default();
    match content {
        Content::Text(text) => described.string(text),
        Content::RichText { plain, html, rtf } => {
            described.string(plain);
            payload.optional_bytes(html.as_deref());
            payload.optional_bytes(rtf.as_deref());
        }
        Content::Image {
            bytes,
            format,
            dimensions,
        } => {
            described.u8(format_code(*format));
            match dimensions {
                None => described.u8(0),
                Some(dimensions) => {
                    described.u8(1);
                    described.u32(dimensions.width);
                    described.u32(dimensions.height);
                }
            }
            payload.bytes(bytes);
        }
        Content::Files(paths) => {
            described.u64(paths.len());
            for path in paths {
                described.bytes(&path_bytes(path));
            }
        }
    }
    let described = described.0;
    let payload = payload.0;

    let mut about = Writer::default();
    about.optional_string(source_app.identifier.as_deref());
    about.optional_string(source_app.name.as_deref());
    about.raw(&described);

    let mut whole = Writer::default();
    whole.u8(kind_code(content.kind()));
    whole.bytes(&described);
    whole.bytes(&payload);

    Encoded {
        about: about.0,
        payload,
        content: whole.0,
    }
}

/// The part of `content` that an entry's `about` part holds.
pub(crate) fn described(content: Content) -> Described {
    match content {
        Content::Text(text) => Described::Text(text),
        Content::RichText { plain, .. } => Described::RichText(plain),
        Content::Image {
            format, dimensions, ..
        } => Described::Image { format, dimensions },
        Content::Files(paths) => Described::Files(paths),
    }
}

/// Reads an entry's `about` part, or `None` if it is not one this version wrote.
pub(crate) fn decode_about(kind: ContentKind, about: &[u8]) -> Option<About> {
    let mut reader = Reader(about);
    let source_app = SourceApp {
        identifier: reader.optional_string()?,
        name: reader.optional_string()?,
    };
    let described = match kind {
        ContentKind::Text => Described::Text(reader.string()?),
        ContentKind::RichText => Described::RichText(reader.string()?),
        ContentKind::Image => Described::Image {
            format: format_from_code(reader.u8()?)?,
            dimensions: match reader.u8()? {
                0 => None,
                1 => Some(Dimensions {
                    width: reader.u32()?,
                    height: reader.u32()?,
                }),
                _ => return None,
            },
        },
        ContentKind::Files => {
            let count = reader.u64()?;
            let mut paths = Vec::new();
            for _ in 0..count {
                paths.push(path_from_bytes(reader.bytes()?)?);
            }
            Described::Files(paths)
        }
    };
    reader.end()?;
    Some(About {
        source_app,
        described,
    })
}

/// Puts an entry's content back together from its two parts.
pub(crate) fn decode_content(described: Described, payload: &[u8]) -> Option<Content> {
    let mut reader = Reader(payload);
    let content = match described {
        Described::Text(text) => Content::Text(text),
        Described::RichText(plain) => Content::RichText {
            plain,
            html: reader.optional_bytes()?,
            rtf: reader.optional_bytes()?,
        },
        Described::Image { format, dimensions } => Content::Image {
            bytes: reader.bytes()?.to_vec(),
            format,
            dimensions,
        },
        Described::Files(paths) => Content::Files(paths),
    };
    reader.end()?;
    Some(content)
}

/// The number a kind of content is kept as.
pub(crate) fn kind_code(kind: ContentKind) -> u8 {
    match kind {
        ContentKind::Text => 1,
        ContentKind::RichText => 2,
        ContentKind::Image => 3,
        ContentKind::Files => 4,
    }
}

/// The kind of content kept as `code`.
pub(crate) fn kind_from_code(code: i64) -> Option<ContentKind> {
    match code {
        1 => Some(ContentKind::Text),
        2 => Some(ContentKind::RichText),
        3 => Some(ContentKind::Image),
        4 => Some(ContentKind::Files),
        _ => None,
    }
}

/// A path's bytes exactly as the operating system holds them: bytes on Unix,
/// UTF-16 code units on Windows.
#[cfg(unix)]
fn path_bytes(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(unix)]
fn path_from_bytes(bytes: &[u8]) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStrExt;
    Some(PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
}

#[cfg(windows)]
fn path_bytes(path: &Path) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .flat_map(u16::to_le_bytes)
        .collect()
}

#[cfg(windows)]
fn path_from_bytes(bytes: &[u8]) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let (units, rest) = bytes.as_chunks::<2>();
    if !rest.is_empty() {
        return None;
    }
    let units: Vec<u16> = units.iter().map(|unit| u16::from_le_bytes(*unit)).collect();
    Some(PathBuf::from(std::ffi::OsString::from_wide(&units)))
}

#[cfg(not(any(unix, windows)))]
fn path_bytes(path: &Path) -> Vec<u8> {
    path.to_string_lossy().into_owned().into_bytes()
}

#[cfg(not(any(unix, windows)))]
fn path_from_bytes(bytes: &[u8]) -> Option<PathBuf> {
    Some(PathBuf::from(std::str::from_utf8(bytes).ok()?))
}

fn format_code(format: ImageFormat) -> u8 {
    match format {
        ImageFormat::Png => 1,
        ImageFormat::Tiff => 2,
        ImageFormat::Jpeg => 3,
        ImageFormat::Gif => 4,
        ImageFormat::Heic => 5,
        ImageFormat::Bmp => 6,
    }
}

fn format_from_code(code: u8) -> Option<ImageFormat> {
    match code {
        1 => Some(ImageFormat::Png),
        2 => Some(ImageFormat::Tiff),
        3 => Some(ImageFormat::Jpeg),
        4 => Some(ImageFormat::Gif),
        5 => Some(ImageFormat::Heic),
        6 => Some(ImageFormat::Bmp),
        _ => None,
    }
}

#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, value: u8) {
        self.0.push(value);
    }

    fn u32(&mut self, value: u32) {
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    fn u64(&mut self, value: usize) {
        let value = u64::try_from(value).expect("a count fits in 64 bits");
        self.0.extend_from_slice(&value.to_le_bytes());
    }

    fn raw(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    /// Bytes, after their length.
    fn bytes(&mut self, bytes: &[u8]) {
        self.u64(bytes.len());
        self.0.extend_from_slice(bytes);
    }

    fn string(&mut self, text: &str) {
        self.bytes(text.as_bytes());
    }

    fn optional_bytes(&mut self, bytes: Option<&[u8]>) {
        match bytes {
            None => self.u8(0),
            Some(bytes) => {
                self.u8(1);
                self.bytes(bytes);
            }
        }
    }

    fn optional_string(&mut self, text: Option<&str>) {
        self.optional_bytes(text.map(str::as_bytes));
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn u8(&mut self) -> Option<u8> {
        let (&first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(first)
    }

    fn u32(&mut self) -> Option<u32> {
        let (value, rest) = self.0.split_first_chunk::<4>()?;
        self.0 = rest;
        Some(u32::from_le_bytes(*value))
    }

    fn u64(&mut self) -> Option<usize> {
        let (value, rest) = self.0.split_first_chunk::<8>()?;
        self.0 = rest;
        usize::try_from(u64::from_le_bytes(*value)).ok()
    }

    fn bytes(&mut self) -> Option<&'a [u8]> {
        let len = self.u64()?;
        if self.0.len() < len {
            return None;
        }
        let (bytes, rest) = self.0.split_at(len);
        self.0 = rest;
        Some(bytes)
    }

    fn string(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()?.to_vec()).ok()
    }

    fn optional_bytes(&mut self) -> Option<Option<Vec<u8>>> {
        match self.u8()? {
            0 => Some(None),
            1 => Some(Some(self.bytes()?.to_vec())),
            _ => None,
        }
    }

    fn optional_string(&mut self) -> Option<Option<String>> {
        match self.optional_bytes()? {
            None => Some(None),
            Some(bytes) => Some(Some(String::from_utf8(bytes).ok()?)),
        }
    }

    /// Checks that everything has been read.
    fn end(self) -> Option<()> {
        self.0.is_empty().then_some(())
    }
}
