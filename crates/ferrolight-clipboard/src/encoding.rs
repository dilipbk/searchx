//! How an entry's content and source app are written into bytes to be kept,
//! and read back.
//!
//! An entry is kept in two parts. Its `about` part holds the source app and
//! what a list and a search need: the text, the plain form of rich text, an
//! image's format and dimensions, the file paths. Its `payload` part holds the
//! rest, which only fetching the whole entry needs: the formatted forms of rich
//! text and an image's bytes. Opening the store reads only the `about` parts.

use crate::{Content, ContentKind, SourceApp};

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
}

pub(crate) fn encode(content: &Content, source_app: &SourceApp) -> Encoded {
    let mut described = Writer::default();
    let payload = Writer::default();
    match content {
        Content::Text(text) => described.string(text),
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
    };
    reader.end()?;
    Some(About {
        source_app,
        described,
    })
}

/// Puts an entry's content back together from its two parts.
pub(crate) fn decode_content(described: Described, payload: &[u8]) -> Option<Content> {
    let reader = Reader(payload);
    let content = match described {
        Described::Text(text) => Content::Text(text),
    };
    reader.end()?;
    Some(content)
}

/// The number a kind of content is kept as.
pub(crate) fn kind_code(kind: ContentKind) -> u8 {
    match kind {
        ContentKind::Text => 1,
    }
}

/// The kind of content kept as `code`.
pub(crate) fn kind_from_code(code: i64) -> Option<ContentKind> {
    match code {
        1 => Some(ContentKind::Text),
        _ => None,
    }
}

#[derive(Default)]
struct Writer(Vec<u8>);

impl Writer {
    fn u8(&mut self, value: u8) {
        self.0.push(value);
    }

    fn raw(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    /// Bytes, after their length.
    fn bytes(&mut self, bytes: &[u8]) {
        let len = u64::try_from(bytes.len()).expect("a length fits in 64 bits");
        self.0.extend_from_slice(&len.to_le_bytes());
        self.0.extend_from_slice(bytes);
    }

    fn string(&mut self, text: &str) {
        self.bytes(text.as_bytes());
    }

    fn optional_string(&mut self, text: Option<&str>) {
        match text {
            None => self.u8(0),
            Some(text) => {
                self.u8(1);
                self.string(text);
            }
        }
    }
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn u8(&mut self) -> Option<u8> {
        let (&first, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(first)
    }

    fn bytes(&mut self) -> Option<&'a [u8]> {
        let (len, rest) = self.0.split_first_chunk::<8>()?;
        let len = usize::try_from(u64::from_le_bytes(*len)).ok()?;
        if rest.len() < len {
            return None;
        }
        let (bytes, rest) = rest.split_at(len);
        self.0 = rest;
        Some(bytes)
    }

    fn string(&mut self) -> Option<String> {
        String::from_utf8(self.bytes()?.to_vec()).ok()
    }

    fn optional_string(&mut self) -> Option<Option<String>> {
        match self.u8()? {
            0 => Some(None),
            1 => Some(Some(self.string()?)),
            _ => None,
        }
    }

    /// Checks that everything has been read.
    fn end(self) -> Option<()> {
        self.0.is_empty().then_some(())
    }
}
