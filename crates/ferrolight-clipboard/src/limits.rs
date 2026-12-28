//! Every limit of the clipboard history, in one place.

/// The most entries the history holds. When recording would make more, the
/// least recently copied unpinned entries are deleted to make room.
pub const MAX_ENTRIES: usize = 5_000;

/// The most bytes the entries take on the disk together, encrypted: 1 GiB. When
/// recording would make more, the least recently copied unpinned entries are
/// deleted to make room.
pub const MAX_TOTAL_BYTES: usize = 1024 * 1024 * 1024;

/// The most bytes of text an entry holds. Anything larger is refused.
pub const MAX_TEXT_BYTES: usize = 1024 * 1024;

/// The most bytes an image holds. Anything larger is refused.
pub const MAX_IMAGE_BYTES: usize = 20 * 1024 * 1024;

/// How many bytes of an entry's text a Query is matched against: the first
/// 16 KiB of its text, of rich text's plain form or of its file paths, once
/// folded. Words past that point are not found, though the whole text is kept.
/// It bounds the copy of the history that searching keeps in memory to about
/// 80 MB for a full history, where the whole text could reach 5 GB.
pub const MAX_SEARCHED_BYTES: usize = 16 * 1024;

/// The most characters an entry's preview holds.
pub const PREVIEW_CHARACTERS: usize = 200;
