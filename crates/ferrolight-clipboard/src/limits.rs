//! Every limit of the clipboard history, in one place.

/// The most entries the history holds. When recording would make more, the
/// least recently copied unpinned entries are deleted to make room.
pub const MAX_ENTRIES: usize = 5_000;

/// The most bytes of text an entry holds. Anything larger is refused.
pub const MAX_TEXT_BYTES: usize = 1024 * 1024;

/// The most bytes an image holds. Anything larger is refused.
pub const MAX_IMAGE_BYTES: usize = 20 * 1024 * 1024;

/// The most characters an entry's preview holds.
pub const PREVIEW_CHARACTERS: usize = 200;
