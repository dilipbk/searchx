//! The parts of a text drawn in the colours of code, found by ferrolight-core,
//! held for the app to read.

use ferrolight_core::{code_parts, CodeKind};

const CODE_COMMENT: u32 = 0;
const CODE_STRING: u32 = 1;
const CODE_NUMBER: u32 = 2;
const CODE_KEYWORD: u32 = 3;

/// A part of a text drawn in one of the colours of code.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FerrolightCodePart {
    /// Where it starts in the text, in UTF-16 units.
    pub start: u32,
    /// How long it is, in UTF-16 units; never 0.
    pub length: u32,
    /// What it is, as a `FERROLIGHT_CODE_` code.
    pub kind: u32,
}

/// The parts of one text.
pub struct FerrolightCode {
    parts: Vec<FerrolightCodePart>,
}

impl FerrolightCode {
    pub(crate) fn read(text: &str, file_name: Option<&str>) -> FerrolightCode {
        let parts = code_parts(text, file_name)
            .into_iter()
            .map(|part| FerrolightCodePart {
                start: part.start,
                length: part.length,
                kind: match part.kind {
                    CodeKind::Comment => CODE_COMMENT,
                    CodeKind::String => CODE_STRING,
                    CodeKind::Number => CODE_NUMBER,
                    CodeKind::Keyword => CODE_KEYWORD,
                },
            })
            .collect();
        FerrolightCode { parts }
    }

    pub(crate) fn parts(&self) -> &[FerrolightCodePart] {
        &self.parts
    }
}
