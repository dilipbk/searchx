//! The C-compatible boundary through which each native interface calls the
//! Ferrolight core (ADR 0004).
//!
//! Every function here is declared by hand in `include/ferrolight.h`, which the
//! macOS app imports as the `FerrolightCore` module; the header documents each
//! call, its numeric codes and which calls may run at the same time.
//!
//! Text crosses as UTF-8 pointer and length pairs, never NUL-terminated. A null
//! pointer reads as empty text, and bytes that are not UTF-8 are read with
//! replacement characters, except in a path, which is refused instead. No panic
//! leaves this crate: every exported function runs its body inside [`guard`] and
//! returns an empty or null answer instead.
//!
//! The Core synchronises itself, so every call but [`ferrolight_core_free`] may
//! run on one Core from many threads at once.

mod answers;
mod clipboard;
mod code;
mod folders;
mod history;
mod items;
mod preview;
mod quicklinks;
mod scope;
mod settings;
mod snippets;
mod tips;
mod updates;
mod web;
mod windows;

use std::io;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use std::{ptr, slice};

use ferrolight_answers::EXCHANGE_RATES_URL;
use ferrolight_clipboard::{
    Content, ContentKind, Copied, Dimensions, Entry, EntryType, ImageFormat, Notation, Recorded,
    Refusal, SourceApp,
};
use ferrolight_core::{
    Core, Corrected, IndexState, Item, Kind, OpenWindow, Picked, SearchResult, Tier, WindowPlace,
};
use ferrolight_settings::{Filling, ItemKeys, Quicklink, Snippet, Value};
use ferrolight_updates::LATEST_RELEASE_URL;
use zeroize::Zeroize;

use crate::answers::{AnswerRow, Answers};
use crate::clipboard::{Clipboard, ClipboardRow, NotRecorded, Opening};
pub use crate::code::{FerrolightCode, FerrolightCodePart};
use crate::folders::Folders;
pub use crate::preview::FerrolightPreview;
use crate::scope::{Chosen, Scope};
use crate::settings::{Settings, Snapshot, SET_SETTING_FAILED, SET_SETTING_INVALID};
pub use crate::snippets::FerrolightSnippetText;
use crate::tips::Tips;
use crate::windows::Windows;

/// The version of this boundary. A native interface checks it before making any
/// other call; it changes whenever a function is added, removed or changed.
pub const ABI_VERSION: u32 = 30;

/// What [`ferrolight_core_index_folder`] returns: indexing started.
const INDEX_FOLDER_STARTED: u32 = 0;
/// The root is not UTF-8 text naming a folder that can be reached.
const INDEX_FOLDER_NOT_A_FOLDER: u32 = 1;
/// Indexing could not start for another reason.
const INDEX_FOLDER_COULD_NOT_START: u32 = 2;

/// The Kind code of an answer Result, which points at no Item.
const KIND_ANSWER: u32 = 3;
/// The Kind code of a clipboard entry, or of a notice about the clipboard history.
const KIND_CLIPBOARD: u32 = 4;
/// The Kind code of a settings page.
const KIND_SETTINGS: u32 = 5;
/// The Kind code of a Suggestion: a past Query to type again.
const KIND_SUGGESTION: u32 = 6;
/// The Kind code of a Command.
const KIND_COMMAND: u32 = 7;
/// The Kind code of the row that offers to search the web for the Query.
const KIND_WEB_SEARCH: u32 = 8;
/// The Kind code of a Scope offered to be entered.
const KIND_SCOPE: u32 = 9;
/// The Kind code of a Quicklink.
const KIND_QUICKLINK: u32 = 10;
/// The Kind code of a Snippet.
const KIND_SNIPPET: u32 = 11;
/// The Kind code of an open window, or of what its Scope says while none is listed.
const KIND_WINDOW: u32 = 12;

/// The most past Queries offered as Suggestions, after the top Result.
const SUGGESTIONS: usize = 2;
/// The Tier code of a Result that is matched by no name: an answer or a
/// clipboard entry.
const TIER_NONE: u32 = u32::MAX;

/// What [`ferrolight_core_open_clipboard`] returns.
const OPEN_CLIPBOARD_OPENED: u32 = 0;
const OPEN_CLIPBOARD_WRONG_KEY: u32 = 1;
const OPEN_CLIPBOARD_DAMAGED: u32 = 2;
const OPEN_CLIPBOARD_FAILED: u32 = 3;

/// What [`ferrolight_core_record_clipboard`] returns.
const RECORD_CLIPBOARD_ADDED: u32 = 0;
const RECORD_CLIPBOARD_MOVED_TO_TOP: u32 = 1;
const RECORD_CLIPBOARD_CONCEALED: u32 = 2;
const RECORD_CLIPBOARD_TRANSIENT: u32 = 3;
const RECORD_CLIPBOARD_PAUSED: u32 = 4;
const RECORD_CLIPBOARD_EMPTY: u32 = 5;
const RECORD_CLIPBOARD_TOO_LARGE: u32 = 6;
const RECORD_CLIPBOARD_FULL: u32 = 7;
const RECORD_CLIPBOARD_OFF: u32 = 8;
const RECORD_CLIPBOARD_FAILED: u32 = 9;

/// The content codes of what was copied; none for a Result that is not a
/// clipboard entry.
const CONTENT_NONE: u32 = 0;
const CONTENT_TEXT: u32 = 1;
const CONTENT_RICH_TEXT: u32 = 2;
const CONTENT_IMAGE: u32 = 3;
const CONTENT_FILES: u32 = 4;

const ENTRY_NONE: u32 = 0;
const ENTRY_TEXT: u32 = 1;
const ENTRY_LINK: u32 = 2;
const ENTRY_EMAIL: u32 = 3;
const ENTRY_COLOUR: u32 = 4;
const ENTRY_CODE: u32 = 5;
const ENTRY_IMAGE: u32 = 6;
const ENTRY_VIDEO: u32 = 7;
const ENTRY_AUDIO: u32 = 8;
const ENTRY_DOCUMENT: u32 = 9;
const ENTRY_FOLDER: u32 = 10;
const ENTRY_ARCHIVE: u32 = 11;
const ENTRY_APP: u32 = 12;
const ENTRY_FILE: u32 = 13;

// The `FERROLIGHT_NOTATION_` codes for the ways of writing a colour.
const NOTATION_HEX: u32 = 1;
const NOTATION_RGB: u32 = 2;
const NOTATION_HSL: u32 = 3;
const NOTATION_OKLCH: u32 = 4;

/// The length of the clipboard history's key, in bytes.
const CLIPBOARD_KEY_BYTES: usize = 32;

/// A Core owned by a native interface, created by [`ferrolight_core_new`].
pub struct FerrolightCore {
    core: Core,
    answers: Answers,
    clipboard: Clipboard,
    settings: Settings,
    folders: Folders,
    tips: Tips,
    windows: Windows,
}

/// The Results of one search, owning their text, created by [`ferrolight_core_search`].
pub struct FerrolightResults {
    rows: Vec<Row>,
    /// The text that would finish the Query as the top Result's name
    /// (Completion); empty when there is none.
    completion: String,
    /// The spelling the Query was searched for as, in its place, when it found
    /// nothing solid (Correction); empty when there is none.
    correction: String,
    /// The Scope the Query is narrowed to: its label and the byte offset in the
    /// Query where the words after it start.
    scope: Option<(&'static str, usize)>,
    /// The row selected at first: not a Scope offered above a real match.
    selected: usize,
}

#[derive(Default)]
struct Row {
    name: String,
    locator: String,
    kind: u32,
    tier: u32,
    copied: String,
    note: String,
    lead: String,
    entry_id: i64,
    copied_at_ms: i64,
    source_app: String,
    content_kind: u32,
    entry_type: u32,
    colour: u32,
    has_picture: bool,
    pinned: bool,
    forgettable: bool,
    /// A notice, which cannot be chosen: an answer with nothing to copy, or a
    /// clipboard Result without an entry. Every other Result can be.
    notice: bool,
    /// An Instant Answer that may be drawn in the search field after the Query
    /// instead of as a row; false for every other Result.
    may_show_in_field: bool,
    /// The words typed for a Quicklink, shown after its name; empty for every
    /// other Result.
    words: String,
    /// What choosing it puts in the search field in place of the Query, while a
    /// Quicklink waits for its words; empty when it is opened.
    fill: String,
    /// A Quicklink's address as the settings have it, without any words; empty
    /// for every other Result.
    saved_address: String,
    /// An Item's Keyword; empty without one, and for a Quicklink, whose note has it.
    keyword: String,
    /// An Item that is first for its Keyword, which no Scope is offered above.
    by_keyword: bool,
    /// What the interface knows an open window by; 0 for every other Result.
    window_id: u64,
}

impl From<AnswerRow> for Row {
    fn from(answer: AnswerRow) -> Row {
        Row {
            name: answer.shown,
            locator: answer.query,
            kind: KIND_ANSWER,
            tier: TIER_NONE,
            note: answer.note,
            lead: answer.lead,
            notice: answer.copied.is_empty(),
            may_show_in_field: answer.may_show_in_field,
            copied: answer.copied,
            ..Row::default()
        }
    }
}

impl From<ClipboardRow> for Row {
    fn from(entry: ClipboardRow) -> Row {
        let colour = match entry.entry_type {
            Some(EntryType::Colour(colour)) => colour,
            _ => 0,
        };
        Row {
            name: entry.name,
            kind: KIND_CLIPBOARD,
            tier: TIER_NONE,
            note: entry.note,
            entry_id: entry.entry_id,
            copied_at_ms: entry.copied_at_ms,
            source_app: entry.source_app,
            content_kind: entry.content_kind.map_or(CONTENT_NONE, content_code),
            entry_type: entry.entry_type.map_or(ENTRY_NONE, entry_code),
            colour,
            has_picture: entry.has_picture,
            pinned: entry.pinned,
            notice: entry.entry_id == 0,
            ..Row::default()
        }
    }
}

fn content_code(kind: ContentKind) -> u32 {
    match kind {
        ContentKind::Text => CONTENT_TEXT,
        ContentKind::RichText => CONTENT_RICH_TEXT,
        ContentKind::Image => CONTENT_IMAGE,
        ContentKind::Files => CONTENT_FILES,
    }
}

fn entry_code(entry_type: EntryType) -> u32 {
    match entry_type {
        EntryType::Text => ENTRY_TEXT,
        EntryType::Link => ENTRY_LINK,
        EntryType::Email => ENTRY_EMAIL,
        EntryType::Colour(_) => ENTRY_COLOUR,
        EntryType::Code => ENTRY_CODE,
        EntryType::Image => ENTRY_IMAGE,
        EntryType::Video => ENTRY_VIDEO,
        EntryType::Audio => ENTRY_AUDIO,
        EntryType::Document => ENTRY_DOCUMENT,
        EntryType::Folder => ENTRY_FOLDER,
        EntryType::Archive => ENTRY_ARCHIVE,
        EntryType::App => ENTRY_APP,
        EntryType::File => ENTRY_FILE,
    }
}

fn image_format_from_code(code: u32) -> Option<ImageFormat> {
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

fn image_format_code(format: ImageFormat) -> u32 {
    match format {
        ImageFormat::Png => 1,
        ImageFormat::Tiff => 2,
        ImageFormat::Jpeg => 3,
        ImageFormat::Gif => 4,
        ImageFormat::Heic => 5,
        ImageFormat::Bmp => 6,
        // A format the store learned after this boundary was written.
        _ => 0,
    }
}

/// One clipboard entry, whole, owning its bytes, created by
/// [`ferrolight_core_clipboard_entry`] and read by [`ferrolight_clipboard_entry_read`].
pub struct FerrolightClipboardEntry {
    content_kind: u32,
    text: String,
    html: Vec<u8>,
    rtf: Vec<u8>,
    image: Vec<u8>,
    image_format: u32,
    image_width: u32,
    image_height: u32,
    paths: Vec<String>,
    /// `paths` as the boundary hands them out, pointing into their text.
    path_texts: Vec<FerrolightText>,
    source_app_id: String,
    source_app_name: String,
    copied_at_ms: i64,
}

impl FerrolightClipboardEntry {
    fn new(entry: Entry) -> Self {
        let mut whole = FerrolightClipboardEntry {
            content_kind: content_code(entry.content.kind()),
            text: String::new(),
            html: Vec::new(),
            rtf: Vec::new(),
            image: Vec::new(),
            image_format: 0,
            image_width: 0,
            image_height: 0,
            paths: Vec::new(),
            path_texts: Vec::new(),
            source_app_id: entry.source_app.identifier.unwrap_or_default(),
            source_app_name: entry.source_app.name.unwrap_or_default(),
            copied_at_ms: clipboard::millis(entry.copied_at),
        };
        match entry.content {
            Content::Text(text) => whole.text = text,
            Content::RichText { plain, html, rtf } => {
                whole.text = plain;
                whole.html = html.unwrap_or_default();
                whole.rtf = rtf.unwrap_or_default();
            }
            Content::Image {
                bytes,
                format,
                dimensions,
            } => {
                whole.image = bytes;
                whole.image_format = image_format_code(format);
                if let Some(size) = dimensions {
                    whole.image_width = size.width;
                    whole.image_height = size.height;
                }
            }
            Content::Files(paths) => {
                whole.paths = paths
                    .iter()
                    .map(|path| path.to_string_lossy().into_owned())
                    .collect();
            }
        }
        // Each String's text stays where it is when the entry moves.
        whole.path_texts = whole
            .paths
            .iter()
            .map(|path| FerrolightText {
                text: path.as_ptr(),
                len: path.len(),
            })
            .collect();
        whole
    }
}

/// The start of `bytes`, or null when there are none.
fn start_or_null(bytes: &[u8]) -> *const u8 {
    if bytes.is_empty() {
        ptr::null()
    } else {
        bytes.as_ptr()
    }
}

/// One Item handed to the core: its name and locator as UTF-8 pointer and length pairs.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FerrolightItem {
    pub name: *const u8,
    pub name_len: usize,
    pub locator: *const u8,
    pub locator_len: usize,
}

/// One Result read back from the core. The text stays valid until its Results are freed.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
pub struct FerrolightResult {
    pub name: *const u8,
    pub name_len: usize,
    pub locator: *const u8,
    pub locator_len: usize,
    /// The Item's Kind, as a `FERROLIGHT_KIND_` code.
    pub kind: u32,
    /// The Tier the Item matched with, as a `FERROLIGHT_TIER_` code.
    pub tier: u32,
    /// An answer's text to copy when it is chosen; empty for an Item.
    pub copied: *const u8,
    pub copied_len: usize,
    /// A short note shown beside an answer, such as the date of the exchange
    /// rates; empty for an Item and for an answer without one.
    pub note: *const u8,
    pub note_len: usize,
    /// The Keyword of an app, file, folder, settings page, Command or Snippet, to
    /// start the line under its name with; empty without one, and for every other
    /// Result (a Quicklink's note has its own).
    pub keyword: *const u8,
    pub keyword_len: usize,
    /// Text shown before the name in a quieter style: for a recalled
    /// calculation, its Query and an equals sign; empty otherwise.
    pub lead: *const u8,
    pub lead_len: usize,
    /// The words typed for a Quicklink, to show after its name in a quieter
    /// style; empty otherwise.
    pub words: *const u8,
    pub words_len: usize,
    /// What to put in the search field in place of the Query when it is chosen,
    /// for a Quicklink that waits for its words; empty otherwise.
    pub fill: *const u8,
    pub fill_len: usize,
    /// A Quicklink's address as the settings have it, which
    /// [`ferrolight_core_change_quicklink`] takes; empty otherwise.
    pub saved_address: *const u8,
    pub saved_address_len: usize,
    /// A clipboard entry's id, which the clipboard calls take; 0 for a notice
    /// and for every Result that is not a clipboard entry.
    pub entry_id: i64,
    /// When a clipboard entry was last copied, in milliseconds since
    /// 1970-01-01 UTC; 0 for every other Result.
    pub copied_at_ms: i64,
    /// The name of the app a clipboard entry was copied from; empty when it is
    /// not known and for every other Result.
    pub source_app: *const u8,
    pub source_app_len: usize,
    /// What a clipboard entry holds, as a `FERROLIGHT_CONTENT_` code;
    /// `FERROLIGHT_CONTENT_NONE` for every other Result.
    pub content_kind: u32,
    /// What a clipboard entry is to a person, as a `FERROLIGHT_ENTRY_` code;
    /// `FERROLIGHT_ENTRY_NONE` for every other Result.
    pub entry_type: u32,
    /// The colour a clipboard entry names, as `0xRRGGBBAA`; 0 for every other
    /// Result.
    pub colour: u32,
    /// Whether a clipboard entry has a picture of its own to show in place of
    /// its type's icon; false for every other Result.
    pub has_picture: bool,
    /// Whether a clipboard entry is pinned; false for every other Result.
    pub pinned: bool,
    /// Whether what was learned put an app, file or folder where it is, so
    /// [`ferrolight_core_forget`] can undo it: it was chosen for this very
    /// Query, or it is listed with nothing typed. False for every other Result.
    pub forgettable: bool,
    /// Whether choosing it does anything: true for every Result but a notice,
    /// an answer with nothing to copy or a clipboard Result without an entry.
    pub choosable: bool,
    /// Whether it is an Instant Answer that may be drawn in the search field
    /// after the Query, when it fits there, instead of as a row: false for a
    /// recalled calculation, a notice, an answer converting money at an old
    /// exchange rate, and every Result that is not an answer.
    pub may_show_in_field: bool,
    /// The id [`ferrolight_core_set_windows`] was given for an open window; 0 for
    /// every other Result.
    pub window_id: u64,
}

/// An open window handed to the core by [`ferrolight_core_set_windows`].
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FerrolightWindow {
    /// What the interface knows it by while it is open; never 0.
    pub id: u64,
    /// Its title as its app gives it; empty without one.
    pub title: *const u8,
    pub title_len: usize,
    /// Its app's name.
    pub app_name: *const u8,
    pub app_name_len: usize,
    /// Its app's locator, as the interface gives the app itself.
    pub app: *const u8,
    pub app_len: usize,
    /// Where it is, as a `FERROLIGHT_WINDOW_` code.
    pub place: u32,
}

/// UTF-8 text as a pointer and a length, one of a list.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FerrolightText {
    pub text: *const u8,
    pub len: usize,
}

/// The settings at one moment, owning their text, created by
/// [`ferrolight_core_settings`] and freed by [`ferrolight_settings_free`].
pub struct FerrolightSettings {
    snapshot: Snapshot,
}

/// Something in the settings file that could not be used, read by
/// [`ferrolight_settings_problem`]. The text stays valid until its settings
/// are freed.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FerrolightSettingsProblem {
    /// The dotted key of the setting, such as `general.theme`, or the name of a
    /// table; empty when the problem is with the whole file.
    pub key: *const u8,
    pub key_len: usize,
    /// What is wrong, in a sentence a person can act on.
    pub message: *const u8,
    pub message_len: usize,
    /// The line it is on, counting from 1; 0 when not known.
    pub line: u32,
}

/// A Quicklink of the settings: what [`ferrolight_settings_quicklink`] gives,
/// its text valid until its settings are freed, and what
/// [`ferrolight_core_change_quicklink`] takes.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FerrolightQuicklink {
    /// The name shown and searched for.
    pub name: *const u8,
    pub name_len: usize,
    /// The one word that finds it at once; empty for none.
    pub keyword: *const u8,
    pub keyword_len: usize,
    /// What it opens, with `{query}` where the words go.
    pub address: *const u8,
    pub address_len: usize,
    /// The keys that open it from any app; empty for none.
    pub hotkey: *const u8,
    pub hotkey_len: usize,
}

/// A Snippet of the settings: what [`ferrolight_settings_snippet`] gives, its
/// text valid until its settings are freed, and what
/// [`ferrolight_core_change_snippet`] takes.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FerrolightSnippet {
    /// The name shown and searched for, which no other Snippet has.
    pub name: *const u8,
    pub name_len: usize,
    /// What it pastes, with its placeholders as written.
    pub text: *const u8,
    pub text_len: usize,
    /// The one word that finds it at once; empty for none.
    pub keyword: *const u8,
    pub keyword_len: usize,
    /// The keys that paste it into any app; empty for none.
    pub hotkey: *const u8,
    pub hotkey_len: usize,
}

/// What [`ferrolight_core_fill_snippet`] fills a Snippet's placeholders with.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FerrolightFilling {
    /// Today and now, as this computer writes them.
    pub date: *const u8,
    pub date_len: usize,
    pub time: *const u8,
    pub time_len: usize,
    /// Today as `2027-01-01`.
    pub iso_date: *const u8,
    pub iso_date_len: usize,
    /// The text on the clipboard; null leaves `{clipboard}` as written.
    pub clipboard: *const u8,
    pub clipboard_len: usize,
}

/// An Item other than a Quicklink or a Snippet with a Keyword, a hotkey or both: what
/// [`ferrolight_settings_item`] gives, its text valid until its settings are
/// freed, and what [`ferrolight_core_change_item`] takes.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FerrolightItemKeys {
    /// What to call it where it is listed, even when it is gone.
    pub name: *const u8,
    pub name_len: usize,
    /// Where it is: the locator its Results have.
    pub locator: *const u8,
    pub locator_len: usize,
    /// The one word that finds it at once; empty for none.
    pub keyword: *const u8,
    pub keyword_len: usize,
    /// The keys that open it from any app; empty for none.
    pub hotkey: *const u8,
    pub hotkey_len: usize,
    /// Its Kind, as a `FERROLIGHT_KIND_` code.
    pub kind: u32,
    /// Whether it is not found any more; ignored when it is taken.
    pub gone: bool,
}

/// Something copied: what the app hands to [`ferrolight_core_record_clipboard`],
/// and what [`ferrolight_clipboard_entry_read`] gives back of a kept entry.
/// Fields a content kind does not use are null, zero or false.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FerrolightCopied {
    /// A `FERROLIGHT_CONTENT_` code other than none.
    pub content_kind: u32,
    /// Text: the text; rich text: its plain form.
    pub text: *const u8,
    pub text_len: usize,
    /// Rich text: its HTML form, if it has one.
    pub html: *const u8,
    pub html_len: usize,
    /// Rich text: its RTF form, if it has one.
    pub rtf: *const u8,
    pub rtf_len: usize,
    /// An image: its encoded bytes, how they are encoded (a
    /// `FERROLIGHT_IMAGE_` code) and its size in pixels, 0 by 0 if not known.
    pub image: *const u8,
    pub image_len: usize,
    pub image_format: u32,
    pub image_width: u32,
    pub image_height: u32,
    /// Files and folders: their full paths.
    pub paths: *const FerrolightText,
    pub path_count: usize,
    /// The app it was copied from, as far as the app knows it: its stable
    /// identifier, such as a bundle identifier, and its name as shown.
    pub source_app_id: *const u8,
    pub source_app_id_len: usize,
    pub source_app_name: *const u8,
    pub source_app_name_len: usize,
    /// When it was copied, in milliseconds since 1970-01-01 UTC.
    pub copied_at_ms: i64,
    /// Marked as concealed, as password managers mark passwords.
    pub concealed: bool,
    /// Marked as transient: to be pasted once and not remembered.
    pub transient: bool,
}

/// What the file index holds and what it is doing, read by
/// [`ferrolight_core_index_status`].
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FerrolightIndexStatus {
    /// File Items in the index, links and packages included.
    pub files: u64,
    /// Folder Items in the index.
    pub folders: u64,
    /// Folders whose contents could not be read, as last counted.
    pub unreadable_folders: u64,
    /// Names left out because they are not valid Unicode, as last counted.
    pub non_unicode_names: u64,
    /// What the index is doing, as a `FERROLIGHT_INDEX_STATE_` code.
    pub state: u32,
    /// Whether the index started from a saved index rather than from nothing.
    pub loaded_saved_index: bool,
}

/// Runs `body`, returning `fallback` instead if it panics, so no panic unwinds
/// into the caller's language.
fn guard<T>(fallback: T, body: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(body)).unwrap_or(fallback)
}

/// The Kind of the Items an interface gives the core: apps, settings pages
/// and Commands.
fn kind_from_code(code: u32) -> Option<Kind> {
    match code {
        0 => Some(Kind::App),
        KIND_SETTINGS => Some(Kind::SettingsPage),
        KIND_COMMAND => Some(Kind::Command),
        _ => None,
    }
}

/// The Kind of an Item that can be chosen: an app, a file, a folder, a
/// settings page, a Command, a Quicklink or a Snippet.
fn chosen_kind_from_code(code: u32) -> Option<Kind> {
    match code {
        0 => Some(Kind::App),
        1 => Some(Kind::File),
        2 => Some(Kind::Folder),
        KIND_SETTINGS => Some(Kind::SettingsPage),
        KIND_COMMAND => Some(Kind::Command),
        KIND_QUICKLINK => Some(Kind::Quicklink),
        KIND_SNIPPET => Some(Kind::Snippet),
        _ => None,
    }
}

fn kind_code(kind: Kind) -> u32 {
    match kind {
        Kind::App => 0,
        Kind::File => 1,
        Kind::Folder => 2,
        Kind::SettingsPage => KIND_SETTINGS,
        Kind::Command => KIND_COMMAND,
        Kind::Quicklink => KIND_QUICKLINK,
        Kind::Snippet => KIND_SNIPPET,
    }
}

fn state_code(state: IndexState) -> u32 {
    match state {
        IndexState::Idle => 0,
        IndexState::Scanning => 1,
        IndexState::Watching => 2,
        IndexState::NotWatching => 3,
    }
}

fn tier_code(tier: Tier) -> u32 {
    match tier {
        Tier::ExactName => 0,
        Tier::NamePrefix => 1,
        Tier::WordPrefix => 2,
        Tier::Initials => 3,
        Tier::Substring => 4,
        Tier::Loose => 5,
    }
}

/// Copies `len` bytes at `pointer` as text, replacing bytes that are not UTF-8.
///
/// # Safety
///
/// If `pointer` is not null, it must be valid for reads of `len` bytes.
unsafe fn text(pointer: *const u8, len: usize) -> String {
    // No allocation is larger than isize::MAX bytes, so such a length cannot be read.
    if pointer.is_null() || len == 0 || len > isize::MAX as usize {
        return String::new();
    }
    // SAFETY: `pointer` is not null and, by this function's contract, valid for
    // reads of `len` bytes, which is at most isize::MAX.
    let bytes = unsafe { slice::from_raw_parts(pointer, len) };
    String::from_utf8_lossy(bytes).into_owned()
}

/// Copies `len` bytes at `pointer` as a path; `None` if they are not UTF-8,
/// since replacing any of them would name another path.
///
/// # Safety
///
/// If `pointer` is not null, it must be valid for reads of `len` bytes.
unsafe fn path_text(pointer: *const u8, len: usize) -> Option<String> {
    if pointer.is_null() || len == 0 {
        return Some(String::new());
    }
    if len > isize::MAX as usize {
        return None;
    }
    // SAFETY: `pointer` is not null and, by this function's contract, valid for
    // reads of `len` bytes, which is at most isize::MAX.
    let bytes = unsafe { slice::from_raw_parts(pointer, len) };
    std::str::from_utf8(bytes).ok().map(str::to_string)
}

/// Copies `len` bytes at `pointer`; empty for null.
///
/// # Safety
///
/// If `pointer` is not null, it must be valid for reads of `len` bytes.
unsafe fn bytes(pointer: *const u8, len: usize) -> Vec<u8> {
    if pointer.is_null() || len == 0 || len > isize::MAX as usize {
        return Vec::new();
    }
    // SAFETY: `pointer` is not null and, by this function's contract, valid for
    // reads of `len` bytes, which is at most isize::MAX.
    unsafe { slice::from_raw_parts(pointer, len) }.to_vec()
}

/// Borrows the `count` items at `items` as a slice; `None` if `items` is null
/// while `count` is not zero, or they would span more than isize::MAX bytes.
///
/// # Safety
///
/// If `items` is not null, it must be valid for reads of `count` items.
unsafe fn list<'a, T>(items: *const T, count: usize) -> Option<&'a [T]> {
    if count == 0 {
        return Some(&[]);
    }
    if items.is_null() || count.checked_mul(size_of::<T>())? > isize::MAX as usize {
        return None;
    }
    // SAFETY: `items` is not null and, by this function's contract, valid for
    // reads of `count` items, which span at most isize::MAX bytes.
    Some(unsafe { slice::from_raw_parts(items, count) })
}

/// Reads what the app handed over as something copied; `None` if it is not
/// one: a content code that is unknown (or none, unless the copy is marked
/// concealed or transient, whose content the app never reads), an unknown image
/// format, a path that is not UTF-8, or a time this system's clock cannot hold.
///
/// # Safety
///
/// Each non-null pointer in `copied` is valid for reads of its length, and
/// `paths` is null or valid for reads of `path_count` texts, each likewise.
unsafe fn copied_from(copied: &FerrolightCopied) -> Option<(Copied, SystemTime)> {
    // SAFETY: by this function's contract, each pointer is null or valid for
    // reads of its length.
    let read_text = |pointer, len| unsafe { text(pointer, len) };
    // SAFETY: as for the text.
    let read_bytes = |pointer, len| unsafe { bytes(pointer, len) };
    let optional = |bytes: Vec<u8>| (!bytes.is_empty()).then_some(bytes);
    let content = match copied.content_kind {
        CONTENT_TEXT => Content::Text(read_text(copied.text, copied.text_len)),
        CONTENT_RICH_TEXT => Content::RichText {
            plain: read_text(copied.text, copied.text_len),
            html: optional(read_bytes(copied.html, copied.html_len)),
            rtf: optional(read_bytes(copied.rtf, copied.rtf_len)),
        },
        CONTENT_IMAGE => Content::Image {
            bytes: read_bytes(copied.image, copied.image_len),
            format: image_format_from_code(copied.image_format)?,
            dimensions: (copied.image_width > 0 && copied.image_height > 0).then_some(Dimensions {
                width: copied.image_width,
                height: copied.image_height,
            }),
        },
        CONTENT_FILES => {
            // SAFETY: by this function's contract, `paths` is null or valid for
            // reads of `path_count` texts.
            let paths = unsafe { list(copied.paths, copied.path_count) }?;
            let paths = paths
                .iter()
                // SAFETY: by this function's contract, each text is valid for
                // reads of its length.
                .map(|path| unsafe { path_text(path.text, path.len) }.map(PathBuf::from))
                .collect::<Option<Vec<_>>>()?;
            Content::Files(paths)
        }
        CONTENT_NONE if copied.concealed || copied.transient => Content::Text(String::new()),
        _ => return None,
    };
    let known = |text: String| (!text.is_empty()).then_some(text);
    let source_app = SourceApp {
        identifier: known(read_text(copied.source_app_id, copied.source_app_id_len)),
        name: known(read_text(
            copied.source_app_name,
            copied.source_app_name_len,
        )),
    };
    let copied_at = clipboard::time_from_millis(copied.copied_at_ms)?;
    let mut recorded = Copied::new(content).with_source_app(source_app);
    if copied.concealed {
        recorded = recorded.concealed();
    }
    if copied.transient {
        recorded = recorded.transient();
    }
    Some((recorded, copied_at))
}

/// Returns [`ABI_VERSION`].
// The symbol name is unique to this crate and matches the C header.
#[unsafe(no_mangle)]
pub extern "C" fn ferrolight_abi_version() -> u32 {
    guard(0, || ABI_VERSION)
}

/// Creates a Core holding no Items. Null only if it could not be created.
#[unsafe(no_mangle)]
pub extern "C" fn ferrolight_core_new() -> *mut FerrolightCore {
    guard(ptr::null_mut(), || {
        let core = FerrolightCore {
            core: Core::new(),
            answers: Answers::default(),
            clipboard: Clipboard::default(),
            settings: Settings::default(),
            folders: Folders::default(),
            tips: Tips::default(),
            windows: Windows::default(),
        };
        apply_keywords(&core, &core.settings.values());
        Box::into_raw(Box::new(core))
    })
}

/// Frees a Core. Null is ignored.
///
/// # Safety
///
/// `core` is null or came from [`ferrolight_core_new`] and has not been freed;
/// no other call is using it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_free(core: *mut FerrolightCore) {
    guard((), || {
        if !core.is_null() {
            // SAFETY: by this function's contract, `core` came from Box::into_raw in
            // ferrolight_core_new and is freed only here, once.
            drop(unsafe { Box::from_raw(core) });
        }
    })
}

/// Replaces every Item of the Kind with code `kind` by the `count` Items at `items`.
/// Returns false, changing nothing, if `core` is null, the Kind code is not an
/// app's, a settings page's or a Command's, `items` is null while `count` is
/// not zero, or the replacement failed.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `items` is null or
/// valid for reads of `count` Items, and each Item's non-null pointers are valid
/// for reads of their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_replace_items(
    core: *mut FerrolightCore,
    kind: u32,
    items: *const FerrolightItem,
    count: usize,
) -> bool {
    guard(false, || {
        let Some(kind) = kind_from_code(kind) else {
            return false;
        };
        if core.is_null() || (items.is_null() && count != 0) {
            return false;
        }
        let Some(bytes) = count.checked_mul(size_of::<FerrolightItem>()) else {
            return false;
        };
        if bytes > isize::MAX as usize {
            return false;
        }
        let items = if count == 0 {
            &[][..]
        } else {
            // SAFETY: `items` is not null and, by this function's contract, valid for
            // reads of `count` Items, which span at most isize::MAX bytes.
            unsafe { slice::from_raw_parts(items, count) }
        };
        let replacements: Vec<Item> = items
            .iter()
            .map(|item| Item {
                kind,
                // SAFETY: by this function's contract, each non-null pointer is valid
                // for reads of its length.
                name: unsafe { text(item.name, item.name_len) },
                // SAFETY: as for the name.
                locator: unsafe { text(item.locator, item.locator_len) },
            })
            .collect();
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let core = unsafe { &(*core).core };
        core.replace(kind, replacements);
        true
    })
}

/// Replaces the open windows by the `count` at `windows`, front to back, with
/// `current` the id of the one the person is in, or 0 when they are in none, and
/// `across_desktops` whether that order holds for the windows on other desktops too,
/// not only for those in sight. Only in memory: nothing about a window is ever
/// saved or learned. Returns false, changing nothing, if `core` is null, `windows`
/// is null while `count` is not zero, or a window's id is 0 or its place no
/// `FERROLIGHT_WINDOW_` code.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `windows` is null or
/// valid for reads of `count` windows, and each window's non-null pointers are
/// valid for reads of their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_set_windows(
    core: *mut FerrolightCore,
    windows: *const FerrolightWindow,
    count: usize,
    current: u64,
    across_desktops: bool,
) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: by this function's contract, `windows` is null or valid for
        // reads of `count` windows.
        let Some(given) = (unsafe { list(windows, count) }) else {
            return false;
        };
        let read = |window: &FerrolightWindow| {
            let place = match window.place {
                0 => WindowPlace::Here,
                1 => WindowPlace::Minimized,
                2 => WindowPlace::OnAnotherDesktop,
                _ => return None,
            };
            // SAFETY: by this function's contract, each non-null pointer is valid
            // for reads of its length.
            let (title, app_name, app) = unsafe {
                (
                    text(window.title, window.title_len),
                    text(window.app_name, window.app_name_len),
                    text(window.app, window.app_len),
                )
            };
            (window.id != 0).then_some(OpenWindow {
                id: window.id,
                title,
                app_name,
                app,
                place,
            })
        };
        let Some(open) = given.iter().map(read).collect::<Option<Vec<_>>>() else {
            return false;
        };
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its windows synchronise every other call.
        let core = unsafe { &*core };
        core.windows
            .replace(open, (current != 0).then_some(current), across_desktops);
        true
    })
}

/// Says that the system does not let Ferrolight read the open windows, as macOS
/// does not until the person allows it: those held are forgotten, ordinary Queries
/// find none, and their Scope offers to ask. Ends with the next
/// [`ferrolight_core_set_windows`]. Null is ignored.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_hide_windows(core: *mut FerrolightCore) {
    guard((), || {
        // SAFETY: by this function's contract, `core` is null or a live Core that
        // is not being freed; its windows synchronise every other call.
        if let Some(core) = unsafe { core.as_ref() } {
            core.windows.hide();
        }
    })
}

/// Starts indexing the folder at `root`, saving its index in `data_dir`, and
/// returns a `FERROLIGHT_INDEX_FOLDER_` code.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `root` and `data_dir`
/// are each null or valid for reads of their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_index_folder(
    core: *mut FerrolightCore,
    root: *const u8,
    root_len: usize,
    data_dir: *const u8,
    data_dir_len: usize,
) -> u32 {
    guard(INDEX_FOLDER_COULD_NOT_START, || {
        if core.is_null() {
            return INDEX_FOLDER_COULD_NOT_START;
        }
        // SAFETY: by this function's contract, `root` is null or valid for reads
        // of `root_len` bytes.
        let Some(root) = (unsafe { path_text(root, root_len) }) else {
            return INDEX_FOLDER_NOT_A_FOLDER;
        };
        // The core reports only that it could not index the folder; a path that
        // leads to no folder is told apart here, so the interface can say why.
        if !Path::new(&root).is_dir() {
            return INDEX_FOLDER_NOT_A_FOLDER;
        }
        // SAFETY: as for `root`.
        let Some(data_dir) = (unsafe { path_text(data_dir, data_dir_len) }) else {
            return INDEX_FOLDER_COULD_NOT_START;
        };
        let data_dir = (!data_dir.is_empty()).then(|| Path::new(&data_dir));
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let core = unsafe { &*core };
        core.folders.stop_following();
        match core.core.index_folder(Path::new(&root), data_dir) {
            Ok(()) => INDEX_FOLDER_STARTED,
            Err(_) => INDEX_FOLDER_COULD_NOT_START,
        }
    })
}

/// Sets the person's own folders, such as Documents and Downloads, at the
/// `count` paths at `items`, wherever the system says they are. When the
/// settings index the home folder (`~`), [`ferrolight_core_index_folders`]
/// also indexes them, so one moved out of the home folder, as Documents moved
/// to another drive, is found. Takes effect the next time the folders are
/// indexed. False
/// if `core` is null, `items` is null while `count` is not 0, or a path is not
/// UTF-8.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed, and `items` is null
/// or valid for reads of `count` texts, each of whose non-null pointers is
/// valid for reads of its length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_set_own_folders(
    core: *mut FerrolightCore,
    items: *const FerrolightText,
    count: usize,
) -> bool {
    guard(false, || {
        // SAFETY: this function's contract is the same.
        unsafe { set_paths(core, items, count, Folders::set_own) }
    })
}

/// Sets the computer's built-in drives, at the `count` paths at `items`, and
/// any other place on it a person keeps files outside the home folder. While
/// the settings index the home folder (`~`) and `files.built_in_drives` is
/// true, [`ferrolight_core_index_folders`] also indexes them, leaving out the
/// system's and programs' own folders. Takes effect the next time the folders
/// are indexed. False as for [`ferrolight_core_set_own_folders`].
///
/// # Safety
///
/// As for [`ferrolight_core_set_own_folders`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_set_drives(
    core: *mut FerrolightCore,
    items: *const FerrolightText,
    count: usize,
) -> bool {
    guard(false, || {
        // SAFETY: this function's contract is the same.
        unsafe { set_paths(core, items, count, Folders::set_drives) }
    })
}

/// Hands the `count` paths at `items` to `set`; false as
/// [`ferrolight_core_set_own_folders`] is.
///
/// # Safety
///
/// As for [`ferrolight_core_set_own_folders`].
unsafe fn set_paths(
    core: *mut FerrolightCore,
    items: *const FerrolightText,
    count: usize,
    set: impl FnOnce(&Folders, Vec<PathBuf>),
) -> bool {
    if core.is_null() {
        return false;
    }
    // SAFETY: by this function's contract, `items` is null or valid for reads
    // of `count` texts.
    let Some(items) = (unsafe { list(items, count) }) else {
        return false;
    };
    let Some(paths) = items
        .iter()
        // SAFETY: by this function's contract, each non-null pointer is valid
        // for reads of its length.
        .map(|item| unsafe { path_text(item.text, item.len) })
        .collect::<Option<Vec<String>>>()
    else {
        return false;
    };
    // SAFETY: `core` is not null and, by this function's contract, a live Core
    // that is not being freed; its folders synchronise every other call.
    let core = unsafe { &*core };
    let paths = paths.into_iter().filter(|path| !path.is_empty());
    set(&core.folders, paths.map(PathBuf::from).collect());
    true
}

/// Starts indexing the folders the settings name (`files.indexed_folders`,
/// leaving out `files.excluded_folders`), with `~` standing for the folder at
/// `home`, saving the index in `data_dir`, and returns a
/// `FERROLIGHT_INDEX_FOLDER_` code. From then on the folders are indexed again
/// whenever those settings change.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `home` and
/// `data_dir` are each null or valid for reads of their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_index_folders(
    core: *mut FerrolightCore,
    home: *const u8,
    home_len: usize,
    data_dir: *const u8,
    data_dir_len: usize,
) -> u32 {
    guard(INDEX_FOLDER_COULD_NOT_START, || {
        if core.is_null() {
            return INDEX_FOLDER_COULD_NOT_START;
        }
        // SAFETY: by this function's contract, `home` is null or valid for reads
        // of `home_len` bytes.
        let Some(home) = (unsafe { path_text(home, home_len) }) else {
            return INDEX_FOLDER_NOT_A_FOLDER;
        };
        if !Path::new(&home).is_dir() {
            return INDEX_FOLDER_NOT_A_FOLDER;
        }
        // SAFETY: as for `home`.
        let Some(data_dir) = (unsafe { path_text(data_dir, data_dir_len) }) else {
            return INDEX_FOLDER_COULD_NOT_START;
        };
        let data_dir = (!data_dir.is_empty()).then(|| Path::new(&data_dir));
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let core = unsafe { &*core };
        let values = core.settings.values();
        match core
            .folders
            .index(&core.core, &values, Path::new(&home), data_dir)
        {
            Ok(()) => INDEX_FOLDER_STARTED,
            Err(error) if error.kind() == io::ErrorKind::InvalidInput => INDEX_FOLDER_NOT_A_FOLDER,
            Err(_) => INDEX_FOLDER_COULD_NOT_START,
        }
    })
}

/// Saves the file index to the data directory now. Returns false if `core` is
/// null, no folder is indexed, it is indexed without a data directory, or the
/// file could not be written.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_save_index(core: *mut FerrolightCore) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let core = unsafe { &(*core).core };
        core.save_index().is_ok()
    })
}

/// Writes the file index's status to `out` and returns true; returns false,
/// writing nothing, if `core` or `out` is null.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `out` is null or valid
/// for writing one status.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_index_status(
    core: *const FerrolightCore,
    out: *mut FerrolightIndexStatus,
) -> bool {
    guard(false, || {
        if core.is_null() || out.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let status = unsafe { &(*core).core }.index_status();
        let status = FerrolightIndexStatus {
            files: status.files as u64,
            folders: status.folders as u64,
            unreadable_folders: status.unreadable_folders as u64,
            non_unicode_names: status.non_unicode_names as u64,
            state: state_code(status.state),
            loaded_saved_index: status.loaded_saved_index,
        };
        // SAFETY: `out` is not null and, by this function's contract, valid for
        // writing one status.
        unsafe { out.write(status) };
        true
    })
}

/// Searches for the Query of `query_len` bytes at `query`, returning at most
/// `limit` Results, best first. Null if `core` is null or the search failed;
/// otherwise the caller frees the Results with [`ferrolight_results_free`].
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `query` is null or
/// valid for reads of `query_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_search(
    core: *const FerrolightCore,
    query: *const u8,
    query_len: usize,
    limit: usize,
) -> *mut FerrolightResults {
    guard(ptr::null_mut(), || {
        if core.is_null() {
            return ptr::null_mut();
        }
        // SAFETY: by this function's contract, `query` is null or valid for
        // reads of `query_len` bytes.
        let query = unsafe { text(query, query_len) };
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let core = unsafe { &*core };
        let chosen = scope::choose(&query);
        let scope = named_scope(&query, &chosen);
        let mut selected = 0;
        let (mut rows, completion, correction) = match chosen {
            Chosen::One {
                scope: Scope::Clipboard,
                words,
            } => (
                core.clipboard
                    .rows(words, limit)
                    .into_iter()
                    .map(Row::from)
                    .collect(),
                String::new(),
                None,
            ),
            Chosen::One {
                scope: Scope::Windows,
                words,
            } => (core.windows.rows(words), String::new(), None),
            Chosen::One {
                scope: Scope::Items(items),
                words,
            } => {
                let found = match items {
                    ferrolight_core::Scope::Snippets => core
                        .settings
                        .with_snippets(|all| snippets::search(&core.core, all, words, limit)),
                    _ => core.core.search_correcting(words, Some(items), limit),
                };
                let first = found.results.first();
                let completion = first.map_or_else(String::new, |it| completion(words, it));
                let mut rows: Vec<Row> = found.results.into_iter().map(item_row).collect();
                if rows.is_empty() && words.trim().is_empty() && limit > 0 {
                    rows.extend(none_yet_row(items));
                }
                (
                    with_suggestions(core, &query, rows, limit),
                    completion,
                    found.correction,
                )
            }
            // The Scopes that fit are offered, then the Query is searched as
            // typed, so a path or an app of the same name is still found.
            Chosen::Offered { scopes, words } => {
                let offered = offered_rows(core, &query, &scopes, words, limit);
                selected = offered.selected;
                (offered.rows, offered.completion, None)
            }
            Chosen::None => {
                let (rows, completion, correction) = ordinary_rows(core, &query, limit, true);
                let found_nothing = rows.is_empty();
                let mut rows = with_suggestions(core, &query, rows, limit);
                // Last, after any past Queries, when nothing on this device matches.
                if found_nothing && rows.len() < limit {
                    let engine = core.settings.search_engine();
                    rows.extend(web::web_search(&query, engine).map(web_search_row));
                }
                (rows, completion, correction)
            }
        };
        say_texts(core, &mut rows);
        Box::into_raw(Box::new(FerrolightResults {
            rows,
            completion,
            correction: correction.unwrap_or_default(),
            scope,
            selected,
        }))
    })
}

/// The Results of a Query that `scopes` are offered for, and which is selected.
struct Offered {
    rows: Vec<Row>,
    completion: String,
    selected: usize,
}

/// The rows of a Query that offers `scopes`: each of them, to be entered with
/// `words`, then what the Query finds as an ordinary one, never corrected, as
/// the Scopes are for what was typed. The Completion is the rest of the name of
/// a Scope offered alone.
///
/// The first real match is selected, so Return on "photos" opens the app of
/// that name; a Scope is selected when nothing solid matches (a loose match
/// never picked does not count), or after a `/`, which only a Scope is typed
/// with. A plain word with an answer, such as a currency, or that is the whole
/// Keyword of an Item offers no Scope: that stays first.
fn offered_rows(
    core: &FerrolightCore,
    query: &str,
    scopes: &[Scope],
    words: &str,
    limit: usize,
) -> Offered {
    let slash = query.trim_start().starts_with('/');
    let (mut found, _, _) = ordinary_rows(core, query, limit, false);
    let answered = found.first().is_some_and(|row| row.kind == KIND_ANSWER);
    let meant = answered || found.iter().any(|row| row.by_keyword);
    let scopes = if !slash && meant { &[] } else { scopes };
    let mut rows: Vec<Row> = scopes
        .iter()
        .take(limit)
        .map(|scope| scope_row(*scope, words))
        .collect();
    let room = limit - rows.len();
    let solid = found
        .first()
        .is_some_and(|row| row.tier != tier_code(Tier::Loose) || row.forgettable);
    let selected = if solid && !slash && room > 0 {
        rows.len()
    } else {
        0
    };
    let found_nothing = found.is_empty();
    found.truncate(room);
    rows.extend(with_suggestions(core, query, found, room));
    if found_nothing && !slash && rows.len() < limit {
        let engine = core.settings.search_engine();
        rows.extend(web::web_search(query, engine).map(web_search_row));
    }
    let typed = query.trim_start().trim_start_matches('/');
    let completion = match scopes {
        [scope] if !typed.is_empty() => scope::named(*scope).rest_after(typed).to_string(),
        _ => String::new(),
    };
    Offered {
        rows,
        completion,
        selected,
    }
}

/// The label of the Scope `query` is narrowed to, as `chosen` from it, and the
/// byte offset in `query` where the words after the Scope start.
fn named_scope(query: &str, chosen: &Chosen<'_>) -> Option<(&'static str, usize)> {
    let Chosen::One { scope, words } = chosen else {
        return None;
    };
    // The words are the end of the Query.
    Some((scope::named(*scope).label, query.len() - words.len()))
}

/// The Results of a Query narrowed to no Scope: its Instant Answer or the
/// calculations it recalls, then the apps, files, folders, settings pages and
/// Commands it finds, or a Correction of it finds, with the open windows it finds
/// among them; the Completion of the Query, if the first of them is an Item; and
/// the Correction, if one was used. Only when `correcting` is a Correction looked for.
fn ordinary_rows(
    core: &FerrolightCore,
    query: &str,
    limit: usize,
    correcting: bool,
) -> (Vec<Row>, String, Option<String>) {
    let mut rows: Vec<Row> = core
        .answers
        .rows(query)
        .into_iter()
        .take(limit)
        .map(Row::from)
        .collect();
    // A Query that recalls past calculations finds no Items, and one with an
    // answer, or that finds a window, is not corrected: it means what was typed.
    let recalls = answers::recalls(query);
    let windows = if recalls || !core.settings.show_windows_in_search() {
        Vec::new()
    } else {
        core.windows.in_ordinary_search(query)
    };
    let found = if recalls {
        Corrected::default()
    } else if correcting && rows.is_empty() && windows.is_empty() {
        core.core.search_correcting(query, None, limit)
    } else {
        Corrected {
            results: core.core.search(query, limit - rows.len()),
            correction: None,
        }
    };
    let room = limit - rows.len();
    let items = windows::among(found.results, windows, room);
    let completion = match items.first() {
        Some(windows::Among::Item(first)) if rows.is_empty() => completion(query, first),
        _ => String::new(),
    };
    rows.extend(items.into_iter().map(Row::from));
    (rows, completion, found.correction)
}

/// The text that would finish `typed` as the name of `first`, the first Result,
/// when that was chosen before and its name starts with what was typed; empty
/// otherwise.
fn completion(typed: &str, first: &SearchResult) -> String {
    if !first.why.opened_before || first.tier.is_none() {
        return String::new();
    }
    ferrolight_core::completion(typed, &first.name).unwrap_or_default()
}

/// `rows` with up to [`SUGGESTIONS`] past Queries that start with `query`
/// after the first of them, or after one that is first for its Keyword,
/// all within `limit`.
fn with_suggestions(
    core: &FerrolightCore,
    query: &str,
    mut rows: Vec<Row>,
    limit: usize,
) -> Vec<Row> {
    let by_keyword = rows.iter().position(|row| row.by_keyword);
    let at = by_keyword.map_or(rows.len().min(1), |place| place + 1);
    let room = limit.saturating_sub(at);
    let suggestions = core.core.suggestions(query, room.min(SUGGESTIONS));
    if suggestions.is_empty() {
        return rows;
    }
    rows.truncate(limit - suggestions.len());
    rows.splice(at..at, suggestions.into_iter().map(suggestion_row));
    rows
}

fn item_row(result: SearchResult) -> Row {
    let text = match result.kind {
        Kind::Quicklink => quicklinks::row_text(&result),
        _ => quicklinks::RowText {
            address: result.locator,
            ..Default::default()
        },
    };
    Row {
        kind: kind_code(result.kind),
        tier: result.tier.map_or(TIER_NONE, tier_code),
        keyword: match result.kind {
            Kind::Quicklink => String::new(),
            _ => result.keyword.unwrap_or_default(),
        },
        // Picked for this very Query, or listed with nothing typed because it
        // was opened before.
        forgettable: result.why.picked == Some(Picked::ThisQuery)
            || (result.tier.is_none() && result.why.opened_before),
        name: result.name,
        locator: text.address,
        note: text.note,
        words: text.words,
        fill: text.fill,
        saved_address: text.saved_address,
        by_keyword: result.why.by_keyword,
        ..Row::default()
    }
}

/// Gives each Snippet among `rows` the start of its text as its note.
fn say_texts(core: &FerrolightCore, rows: &mut [Row]) {
    let is_snippet = |row: &&mut Row| row.kind == KIND_SNIPPET && !row.notice;
    let mut found = rows.iter_mut().filter(is_snippet).peekable();
    if found.peek().is_none() {
        return;
    }
    core.settings.with_snippets(|snippets| {
        for row in found {
            let snippet = snippets.iter().find(|snippet| snippet.name == row.locator);
            row.note = snippet.map_or_else(String::new, |snippet| snippets::note(&snippet.text));
        }
    });
}

/// What the Scope of the Quicklinks or the Snippets lists while there are none:
/// a notice of how to add one. Nothing for every other Scope.
fn none_yet_row(scope: ferrolight_core::Scope) -> Option<Row> {
    let (name, kind) = match scope {
        ferrolight_core::Scope::Quicklinks => (quicklinks::NONE_YET, KIND_QUICKLINK),
        ferrolight_core::Scope::Snippets => (snippets::NONE_YET, KIND_SNIPPET),
        _ => return None,
    };
    Some(Row {
        name: name.to_string(),
        note: quicklinks::HOW_TO_ADD_ONE.to_string(),
        kind,
        tier: TIER_NONE,
        notice: true,
        ..Row::default()
    })
}

/// The row that offers to search the web for the Query: the Query, led by
/// what choosing it does, with the search engine as its note and the address
/// to open as its locator.
fn web_search_row(search: web::WebSearch) -> Row {
    Row {
        name: search.query,
        locator: search.address,
        kind: KIND_WEB_SEARCH,
        tier: TIER_NONE,
        note: search.engine.to_string(),
        lead: web::LEAD.to_string(),
        ..Row::default()
    }
}

/// A past Query offered to run again; forgettable, from the Query History.
fn suggestion_row(query: String) -> Row {
    Row {
        name: query.clone(),
        locator: query,
        kind: KIND_SUGGESTION,
        tier: TIER_NONE,
        forgettable: true,
        ..Row::default()
    }
}

/// A Scope offered to be entered: what it lists, and as its locator the Query
/// that narrows to it, `words` kept after its name.
fn scope_row(scope: Scope, words: &str) -> Row {
    let named = scope::named(scope);
    Row {
        name: named.label.to_string(),
        locator: format!("/{} {words}", named.name),
        kind: KIND_SCOPE,
        tier: TIER_NONE,
        ..Row::default()
    }
}

/// The number of Results; zero for null.
///
/// # Safety
///
/// `results` is null or came from [`ferrolight_core_search`] and has not been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_results_count(results: *const FerrolightResults) -> usize {
    guard(0, || {
        // SAFETY: by this function's contract, `results` is null or live.
        match unsafe { results.as_ref() } {
            Some(results) => results.rows.len(),
            None => 0,
        }
    })
}

/// Writes Result `index` to `out` and returns true; returns false, writing
/// nothing, if `results` or `out` is null or `index` is not below the count.
///
/// # Safety
///
/// `results` is null or came from [`ferrolight_core_search`] and has not been
/// freed. `out` is null or valid for writing one Result.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_results_get(
    results: *const FerrolightResults,
    index: usize,
    out: *mut FerrolightResult,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `results` is null or live.
        let Some(results) = (unsafe { results.as_ref() }) else {
            return false;
        };
        let Some(row) = results.rows.get(index) else {
            return false;
        };
        if out.is_null() {
            return false;
        }
        let result = FerrolightResult {
            name: row.name.as_ptr(),
            name_len: row.name.len(),
            locator: row.locator.as_ptr(),
            locator_len: row.locator.len(),
            kind: row.kind,
            tier: row.tier,
            copied: row.copied.as_ptr(),
            copied_len: row.copied.len(),
            note: row.note.as_ptr(),
            note_len: row.note.len(),
            keyword: row.keyword.as_ptr(),
            keyword_len: row.keyword.len(),
            lead: row.lead.as_ptr(),
            lead_len: row.lead.len(),
            words: row.words.as_ptr(),
            words_len: row.words.len(),
            fill: row.fill.as_ptr(),
            fill_len: row.fill.len(),
            saved_address: row.saved_address.as_ptr(),
            saved_address_len: row.saved_address.len(),
            entry_id: row.entry_id,
            copied_at_ms: row.copied_at_ms,
            source_app: row.source_app.as_ptr(),
            source_app_len: row.source_app.len(),
            content_kind: row.content_kind,
            entry_type: row.entry_type,
            colour: row.colour,
            has_picture: row.has_picture,
            pinned: row.pinned,
            forgettable: row.forgettable,
            choosable: !row.notice,
            may_show_in_field: row.may_show_in_field,
            window_id: row.window_id,
        };
        // SAFETY: `out` is not null and, by this function's contract, valid for
        // writing one Result.
        unsafe { out.write(result) };
        true
    })
}

/// Returns the Completion of the Query the Results were found for: the text
/// that would finish it as the top Result's name, valid until the Results are
/// freed; writes its length to `len` unless it is null. Null, with a length of
/// 0, when there is none or `results` is null.
///
/// # Safety
///
/// `results` is null or came from [`ferrolight_core_search`] and has not been
/// freed. `len` is null or valid for writing one length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_results_completion(
    results: *const FerrolightResults,
    len: *mut usize,
) -> *const u8 {
    guard(ptr::null(), || {
        // SAFETY: by this function's contract, `results` is null or live.
        let completion = unsafe { results.as_ref() }.map_or("", |results| &results.completion);
        if !len.is_null() {
            // SAFETY: `len` is not null and, by this function's contract, valid
            // for writing one length.
            unsafe { len.write(completion.len()) };
        }
        start_or_null(completion.as_bytes())
    })
}

/// Returns the Correction the Query the Results were found for was searched for
/// as, in its place, because as typed it found nothing solid: the corrected
/// Query, folded, valid until the Results are freed; writes its length to
/// `len` unless it is null. Null, with a length of 0, when there is none or
/// `results` is null.
///
/// # Safety
///
/// `results` is null or came from [`ferrolight_core_search`] and has not been
/// freed. `len` is null or valid for writing one length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_results_correction(
    results: *const FerrolightResults,
    len: *mut usize,
) -> *const u8 {
    guard(ptr::null(), || {
        // SAFETY: by this function's contract, `results` is null or live.
        let correction = unsafe { results.as_ref() }.map_or("", |results| &results.correction);
        if !len.is_null() {
            // SAFETY: `len` is not null and, by this function's contract, valid
            // for writing one length.
            unsafe { len.write(correction.len()) };
        }
        start_or_null(correction.as_bytes())
    })
}

/// Returns the label of the Scope the Query the Results were found for is
/// narrowed to ("Files", "Clipboard history"), valid for as long as the
/// program runs; writes its length to `len` and, to `words_start`, the byte
/// offset in the Query where the words after the Scope start, unless either is
/// null. Null, writing 0 to both, when the Query is narrowed to no Scope, also
/// while one is only offered, or `results` is null.
///
/// # Safety
///
/// `results` is null or came from [`ferrolight_core_search`] and has not been
/// freed. `len` and `words_start` are each null or valid for writing one length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_results_scope(
    results: *const FerrolightResults,
    len: *mut usize,
    words_start: *mut usize,
) -> *const u8 {
    guard(ptr::null(), || {
        // SAFETY: by this function's contract, `results` is null or live.
        let scope = unsafe { results.as_ref() }.and_then(|results| results.scope);
        let (label, start) = scope.unwrap_or(("", 0));
        if !len.is_null() {
            // SAFETY: `len` is not null and, by this function's contract, valid
            // for writing one length.
            unsafe { len.write(label.len()) };
        }
        if !words_start.is_null() {
            // SAFETY: `words_start` is not null and, by this function's
            // contract, valid for writing one length.
            unsafe { words_start.write(start) };
        }
        start_or_null(label.as_bytes())
    })
}

/// The position of the Result to select first: 0, or after the Scopes offered
/// when a real match follows them. Zero for null or no Results.
///
/// # Safety
///
/// `results` is null or came from [`ferrolight_core_search`] and has not been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_results_selected(results: *const FerrolightResults) -> usize {
    guard(0, || {
        // SAFETY: by this function's contract, `results` is null or live.
        unsafe { results.as_ref() }.map_or(0, |results| results.selected)
    })
}

/// Frees Results. Null is ignored.
///
/// # Safety
///
/// `results` is null or came from [`ferrolight_core_search`] and has not been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_results_free(results: *mut FerrolightResults) {
    guard((), || {
        if !results.is_null() {
            // SAFETY: by this function's contract, `results` came from Box::into_raw
            // in ferrolight_core_search and is freed only here, once.
            drop(unsafe { Box::from_raw(results) });
        }
    })
}

/// Keeps the core's settings, exchange rates, calculation history and what it
/// learns from what is chosen in the folder at `data_dir`, loading what is
/// saved there; with no settings file there, one giving every setting its
/// default is written. Returns false, changing nothing, if `core` is null or `data_dir` is
/// empty or not UTF-8.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `data_dir` is null or
/// valid for reads of `data_dir_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_set_data_directory(
    core: *mut FerrolightCore,
    data_dir: *const u8,
    data_dir_len: usize,
) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: by this function's contract, `data_dir` is null or valid for
        // reads of `data_dir_len` bytes.
        let Some(data_dir) = (unsafe { path_text(data_dir, data_dir_len) }) else {
            return false;
        };
        if data_dir.is_empty() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its answers synchronise every other call.
        let core = unsafe { &*core };
        core.answers.set_data_directory(Path::new(&data_dir));
        core.core.set_data_directory(Path::new(&data_dir));
        core.settings.load(Path::new(&data_dir));
        apply_settings(core);
        true
    })
}

/// Applies the settings the core uses itself, other than those it reads each
/// time it needs them (the search engine, and whether exchange rates are due):
/// how long clipboard entries are kept, the Quicklinks, the Snippets and the
/// other Keywords, and which folders are indexed.
fn apply_settings(core: &FerrolightCore) {
    let values = core.settings.values();
    core.clipboard.set_retention(values.clipboard_keep_days);
    apply_keywords(core, &values);
    core.folders.follow(&core.core, &values);
}

/// Hands the Quicklinks, the Snippets and the Keywords of the settings to the
/// core, to be found.
fn apply_keywords(core: &FerrolightCore, values: &ferrolight_settings::Settings) {
    let items = values.items.iter().cloned();
    let items: Vec<_> = items
        .chain(snippets::with_keywords(&values.snippets))
        .collect();
    core.core.set_keywords(items::for_core(&items));
    core.core
        .replace_quicklinks(quicklinks::for_core(&values.quicklinks));
    core.core
        .replace(Kind::Snippet, snippets::for_core(&values.snippets));
}

/// The settings as they are now, read from the settings file in the data
/// directory, which the caller frees with [`ferrolight_settings_free`]. They
/// do not change when a setting does. Null if `core` is null or has no data
/// directory.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_settings(
    core: *const FerrolightCore,
) -> *mut FerrolightSettings {
    guard(ptr::null_mut(), || {
        if core.is_null() {
            return ptr::null_mut();
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its settings synchronise every other call.
        let core = unsafe { &*core };
        match core.settings.snapshot() {
            Some(mut snapshot) => {
                snapshot.gone = items::gone(&core.core, &snapshot.items);
                Box::into_raw(Box::new(FerrolightSettings { snapshot }))
            }
            None => ptr::null_mut(),
        }
    })
}

/// Frees settings. Null is ignored.
///
/// # Safety
///
/// `settings` is null or came from [`ferrolight_core_settings`] and has not
/// been freed; no other call is using it.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_free(settings: *mut FerrolightSettings) {
    guard((), || {
        if !settings.is_null() {
            // SAFETY: by this function's contract, `settings` came from Box::into_raw
            // in ferrolight_core_settings and is freed only here, once.
            drop(unsafe { Box::from_raw(settings) });
        }
    })
}

/// The value of the setting with the dotted key of `key_len` bytes at `key`,
/// if `settings` is not null and holds that setting.
///
/// # Safety
///
/// `settings` is null or live. `key` is null or valid for reads of `key_len` bytes.
unsafe fn setting<'a>(
    settings: *const FerrolightSettings,
    key: *const u8,
    key_len: usize,
) -> Option<&'a Value> {
    if settings.is_null() {
        return None;
    }
    // SAFETY: by this function's contract, `key` is null or valid for reads of
    // `key_len` bytes.
    let key = unsafe { text(key, key_len) };
    // SAFETY: `settings` is not null and, by this function's contract, live.
    let settings = unsafe { &*settings };
    settings.snapshot.get(&key)
}

/// Writes the true-or-false setting `key` to `out` and returns true; returns
/// false, writing nothing, if `settings` or `out` is null, the key is not a
/// setting, the setting takes another kind of value, or it is not set
/// (`clipboard.keep_history` before the person has been asked).
///
/// # Safety
///
/// `settings` is null or live. `key` is null or valid for reads of `key_len`
/// bytes. `out` is null or valid for writing one bool.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_bool(
    settings: *const FerrolightSettings,
    key: *const u8,
    key_len: usize,
    out: *mut bool,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, as `setting` requires.
        let Some(&Value::Bool(value)) = (unsafe { setting(settings, key, key_len) }) else {
            return false;
        };
        if out.is_null() {
            return false;
        }
        // SAFETY: `out` is not null and, by this function's contract, valid for
        // writing one bool.
        unsafe { out.write(value) };
        true
    })
}

/// Writes the number setting `key` to `out` and returns true; returns false,
/// writing nothing, as [`ferrolight_settings_bool`] does.
///
/// # Safety
///
/// As for [`ferrolight_settings_bool`], with `out` valid for writing one u32.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_number(
    settings: *const FerrolightSettings,
    key: *const u8,
    key_len: usize,
    out: *mut u32,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, as `setting` requires.
        let Some(&Value::Number(value)) = (unsafe { setting(settings, key, key_len) }) else {
            return false;
        };
        if out.is_null() {
            return false;
        }
        // SAFETY: `out` is not null and, by this function's contract, valid for
        // writing one u32.
        unsafe { out.write(value) };
        true
    })
}

/// Writes `bytes`' length to `len`, if it is not null, and returns where they
/// start; null for no bytes.
///
/// # Safety
///
/// `len` is null or valid for writing one length.
unsafe fn give(bytes: &[u8], len: *mut usize) -> *const u8 {
    if !len.is_null() {
        // SAFETY: `len` is not null and, by this function's contract, valid for
        // writing one length.
        unsafe { len.write(bytes.len()) };
    }
    start_or_null(bytes)
}

/// The text setting `key`, such as a hotkey or one of a setting's choices as
/// written in the file, valid until `settings` is freed, with its length
/// written to `len`. Null, with 0 written to `len`, if `settings` is null, the
/// key is not a setting or the setting is not text; also when the text is
/// empty, as `clipboard.hotkey` is until keys are chosen.
///
/// # Safety
///
/// `settings` is null or live. `key` is null or valid for reads of `key_len`
/// bytes. `len` is null or valid for writing one length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_text(
    settings: *const FerrolightSettings,
    key: *const u8,
    key_len: usize,
    len: *mut usize,
) -> *const u8 {
    guard(ptr::null(), || {
        // SAFETY: by this function's contract, as `setting` requires.
        let value = match unsafe { setting(settings, key, key_len) } {
            Some(Value::Text(value)) => value.as_bytes(),
            _ => &[],
        };
        // SAFETY: by this function's contract, `len` is null or valid for writing.
        unsafe { give(value, len) }
    })
}

/// How many items the list setting `key` holds, such as folders; 0 if
/// `settings` is null, the key is not a setting or the setting is not a list.
///
/// # Safety
///
/// `settings` is null or live. `key` is null or valid for reads of `key_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_list_count(
    settings: *const FerrolightSettings,
    key: *const u8,
    key_len: usize,
) -> usize {
    guard(0, || {
        // SAFETY: by this function's contract, as `setting` requires.
        match unsafe { setting(settings, key, key_len) } {
            Some(Value::List(items)) => items.len(),
            _ => 0,
        }
    })
}

/// Item `index` of the list setting `key`, valid until `settings` is freed,
/// with its length written to `len`. Null, with 0 written to `len`, if there
/// is no such item.
///
/// # Safety
///
/// As for [`ferrolight_settings_text`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_list_item(
    settings: *const FerrolightSettings,
    key: *const u8,
    key_len: usize,
    index: usize,
    len: *mut usize,
) -> *const u8 {
    guard(ptr::null(), || {
        // SAFETY: by this function's contract, as `setting` requires.
        let item = match unsafe { setting(settings, key, key_len) } {
            Some(Value::List(items)) => items.get(index).map_or(&[][..], |item| item.as_bytes()),
            _ => &[],
        };
        // SAFETY: by this function's contract, `len` is null or valid for writing.
        unsafe { give(item, len) }
    })
}

/// How many problems the settings file had when it was last read; 0 if
/// `settings` is null.
///
/// # Safety
///
/// `settings` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_problem_count(
    settings: *const FerrolightSettings,
) -> usize {
    guard(0, || {
        if settings.is_null() {
            return 0;
        }
        // SAFETY: `settings` is not null and, by this function's contract, live.
        unsafe { &*settings }.snapshot.problems.len()
    })
}

/// Writes problem `index` to `out` and returns true, its text valid until
/// `settings` is freed; returns false, writing nothing, if `settings` or `out`
/// is null or there is no such problem.
///
/// # Safety
///
/// `settings` is null or live. `out` is null or valid for writing one problem.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_problem(
    settings: *const FerrolightSettings,
    index: usize,
    out: *mut FerrolightSettingsProblem,
) -> bool {
    guard(false, || {
        if settings.is_null() || out.is_null() {
            return false;
        }
        // SAFETY: `settings` is not null and, by this function's contract, live.
        let Some(problem) = unsafe { &*settings }.snapshot.problems.get(index) else {
            return false;
        };
        let problem = FerrolightSettingsProblem {
            key: start_or_null(problem.key.as_bytes()),
            key_len: problem.key.len(),
            message: start_or_null(problem.message.as_bytes()),
            message_len: problem.message.len(),
            line: problem
                .line
                .map_or(0, |line| u32::try_from(line).unwrap_or(u32::MAX)),
        };
        // SAFETY: `out` is not null and, by this function's contract, valid for
        // writing one problem.
        unsafe { out.write(problem) };
        true
    })
}

/// Whether the settings file could not be read as TOML, in which case every
/// setting has its default and no setting can be changed until the file is
/// fixed or reset; false if `settings` is null.
///
/// # Safety
///
/// `settings` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_damaged(settings: *const FerrolightSettings) -> bool {
    guard(false, || {
        if settings.is_null() {
            return false;
        }
        // SAFETY: `settings` is not null and, by this function's contract, live.
        unsafe { &*settings }.snapshot.damaged
    })
}

/// Where the settings file is, for opening it in a text editor, valid until
/// `settings` is freed, with its length written to `len`. Null, with 0
/// written to `len`, if `settings` is null.
///
/// # Safety
///
/// `settings` is null or live. `len` is null or valid for writing one length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_path(
    settings: *const FerrolightSettings,
    len: *mut usize,
) -> *const u8 {
    guard(ptr::null(), || {
        let path = if settings.is_null() {
            &[][..]
        } else {
            // SAFETY: `settings` is not null and, by this function's contract, live.
            unsafe { &*settings }.snapshot.path.as_bytes()
        };
        // SAFETY: by this function's contract, `len` is null or valid for writing.
        unsafe { give(path, len) }
    })
}

/// Why the last change asked of the core through
/// `ferrolight_core_set_setting_*` was refused, in words a person can act on
/// (such as that a hotkey needs a modifier key), valid until `settings` is
/// freed, with its length written to `len`. Null, with 0 written to `len`, if
/// `settings` is null or that change was saved, and after a reload or a reset.
///
/// # Safety
///
/// `settings` is null or live. `len` is null or valid for writing one length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_refusal(
    settings: *const FerrolightSettings,
    len: *mut usize,
) -> *const u8 {
    guard(ptr::null(), || {
        let refusal = if settings.is_null() {
            &[][..]
        } else {
            // SAFETY: `settings` is not null and, by this function's contract, live.
            unsafe { &*settings }
                .snapshot
                .refusal
                .as_deref()
                .map_or(&[][..], str::as_bytes)
        };
        // SAFETY: by this function's contract, `len` is null or valid for writing.
        unsafe { give(refusal, len) }
    })
}

/// How many Quicklinks the settings have; 0 if `settings` is null.
///
/// # Safety
///
/// `settings` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_quicklink_count(
    settings: *const FerrolightSettings,
) -> usize {
    guard(0, || {
        // SAFETY: by this function's contract, `settings` is null or live.
        unsafe { settings.as_ref() }.map_or(0, |settings| settings.snapshot.quicklinks.len())
    })
}

/// Writes Quicklink `index` to `out` and returns true, its text valid until
/// `settings` is freed; returns false, writing nothing, if `settings` or `out`
/// is null or there is no such Quicklink.
///
/// # Safety
///
/// `settings` is null or live. `out` is null or valid for writing one Quicklink.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_quicklink(
    settings: *const FerrolightSettings,
    index: usize,
    out: *mut FerrolightQuicklink,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `settings` is null or live.
        let Some(settings) = (unsafe { settings.as_ref() }) else {
            return false;
        };
        let Some(link) = settings.snapshot.quicklinks.get(index) else {
            return false;
        };
        if out.is_null() {
            return false;
        }
        let keyword = link.keyword.as_deref().unwrap_or_default();
        let hotkey = link.hotkey.as_deref().unwrap_or_default();
        let link = FerrolightQuicklink {
            name: start_or_null(link.name.as_bytes()),
            name_len: link.name.len(),
            keyword: start_or_null(keyword.as_bytes()),
            keyword_len: keyword.len(),
            address: start_or_null(link.address.as_bytes()),
            address_len: link.address.len(),
            hotkey: start_or_null(hotkey.as_bytes()),
            hotkey_len: hotkey.len(),
        };
        // SAFETY: `out` is not null and, by this function's contract, valid for
        // writing one Quicklink.
        unsafe { out.write(link) };
        true
    })
}

/// The Quicklink `link` holds the text of; none if that is not UTF-8.
///
/// # Safety
///
/// Each non-null pointer of `link` is valid for reads of its length.
unsafe fn quicklink(link: &FerrolightQuicklink) -> Option<Quicklink> {
    // SAFETY: by this function's contract.
    unsafe {
        Some(Quicklink {
            name: path_text(link.name, link.name_len)?,
            keyword: Some(path_text(link.keyword, link.keyword_len)?),
            address: path_text(link.address, link.address_len)?,
            hotkey: Some(path_text(link.hotkey, link.hotkey_len)?),
        })
    }
}

/// How many Snippets the settings have; 0 if `settings` is null.
///
/// # Safety
///
/// `settings` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_snippet_count(
    settings: *const FerrolightSettings,
) -> usize {
    guard(0, || {
        // SAFETY: by this function's contract, `settings` is null or live.
        unsafe { settings.as_ref() }.map_or(0, |settings| settings.snapshot.snippets.len())
    })
}

/// Writes Snippet `index`, in the order of their names, to `out` and returns
/// true, its text valid until `settings` is freed; returns false, writing
/// nothing, if `settings` or `out` is null or there is no such Snippet.
///
/// # Safety
///
/// `settings` is null or live. `out` is null or valid for writing one Snippet.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_snippet(
    settings: *const FerrolightSettings,
    index: usize,
    out: *mut FerrolightSnippet,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `settings` is null or live.
        let Some(settings) = (unsafe { settings.as_ref() }) else {
            return false;
        };
        let Some(snippet) = settings.snapshot.snippets.get(index) else {
            return false;
        };
        if out.is_null() {
            return false;
        }
        let keyword = snippet.keyword.as_deref().unwrap_or_default();
        let hotkey = snippet.hotkey.as_deref().unwrap_or_default();
        let snippet = FerrolightSnippet {
            name: start_or_null(snippet.name.as_bytes()),
            name_len: snippet.name.len(),
            text: start_or_null(snippet.text.as_bytes()),
            text_len: snippet.text.len(),
            keyword: start_or_null(keyword.as_bytes()),
            keyword_len: keyword.len(),
            hotkey: start_or_null(hotkey.as_bytes()),
            hotkey_len: hotkey.len(),
        };
        // SAFETY: `out` is not null and, by this function's contract, valid for
        // writing one Snippet.
        unsafe { out.write(snippet) };
        true
    })
}

/// The Snippet `snippet` holds the text of; none if that is not UTF-8.
///
/// # Safety
///
/// Each non-null pointer of `snippet` is valid for reads of its length.
unsafe fn snippet(snippet: &FerrolightSnippet) -> Option<Snippet> {
    // SAFETY: by this function's contract.
    unsafe {
        Some(Snippet {
            name: path_text(snippet.name, snippet.name_len)?,
            text: path_text(snippet.text, snippet.text_len)?,
            keyword: Some(path_text(snippet.keyword, snippet.keyword_len)?),
            hotkey: Some(path_text(snippet.hotkey, snippet.hotkey_len)?),
        })
    }
}

/// Changes the Snippet called the `name_len` bytes at `name` to the one at
/// `snippet`, removes it if `snippet` is null, or adds `snippet` if there is no
/// name, saving it, and returns a `FERROLIGHT_SET_SETTING_` code.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `name` is null or
/// valid for reads of `name_len` bytes. `snippet` is null or valid for reads, and
/// each of its non-null pointers is valid for reads of its length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_change_snippet(
    core: *mut FerrolightCore,
    name: *const u8,
    name_len: usize,
    snippet: *const FerrolightSnippet,
) -> u32 {
    guard(SET_SETTING_FAILED, || {
        // SAFETY: by this function's contract, `core` is null or live and not
        // being freed; its settings synchronise every other call.
        let Some(core) = (unsafe { core.as_ref() }) else {
            return SET_SETTING_FAILED;
        };
        // SAFETY: by this function's contract, `name` is null or valid for reads
        // of its length, and `snippet` null or valid for reads.
        let (name, given) = unsafe { (path_text(name, name_len), snippet.as_ref()) };
        // SAFETY: by this function's contract, so is each of its pointers.
        let given = given.map(|given| unsafe { self::snippet(given) });
        let (Some(name), None | Some(Some(_))) = (name, &given) else {
            core.settings.refuse("the text is not UTF-8");
            return SET_SETTING_INVALID;
        };
        let name = Some(name.as_str()).filter(|name| !name.is_empty());
        let code = core.settings.change_snippet(name, given.flatten());
        apply_settings(core);
        code
    })
}

/// The Snippet called the `name_len` bytes at `name` with its placeholders
/// filled in from `filling`, which the caller frees with
/// [`ferrolight_snippet_text_free`]. Null if there is no such Snippet, or `core`
/// or `filling` is null.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `name` is null or
/// valid for reads of `name_len` bytes. `filling` is null or valid for reads, and
/// each of its non-null pointers is valid for reads of its length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_fill_snippet(
    core: *const FerrolightCore,
    name: *const u8,
    name_len: usize,
    filling: *const FerrolightFilling,
) -> *mut FerrolightSnippetText {
    guard(ptr::null_mut(), || {
        // SAFETY: by this function's contract, `core` is null or live and not
        // being freed, and `filling` null or valid for reads.
        let (Some(core), Some(given)) = (unsafe { (core.as_ref(), filling.as_ref()) }) else {
            return ptr::null_mut();
        };
        // SAFETY: by this function's contract, each pointer is null or valid for
        // reads of its length.
        let (name, date, time, iso_date, clipboard) = unsafe {
            (
                text(name, name_len),
                text(given.date, given.date_len),
                text(given.time, given.time_len),
                text(given.iso_date, given.iso_date_len),
                text(given.clipboard, given.clipboard_len),
            )
        };
        let filling = Filling {
            date: &date,
            time: &time,
            iso_date: &iso_date,
            clipboard: (!given.clipboard.is_null()).then_some(&clipboard),
        };
        let filled = core.settings.with_snippets(|snippets| {
            let snippet = snippets.iter().find(|snippet| snippet.name == name)?;
            Some(FerrolightSnippetText {
                text: snippet.filled(&filling),
                asks_for_clipboard: snippet.asks_for_clipboard(),
            })
        });
        filled.map_or(ptr::null_mut(), |filled| Box::into_raw(Box::new(filled)))
    })
}

/// The text of `filled`, valid until it is freed, with its length written to
/// `len`. Null, with 0 written to `len`, if `filled` is null.
///
/// # Safety
///
/// `filled` is null or live. `len` is null or valid for writing one length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_snippet_text(
    filled: *const FerrolightSnippetText,
    len: *mut usize,
) -> *const u8 {
    guard(ptr::null(), || {
        // SAFETY: by this function's contract, `filled` is null or live.
        let text = unsafe { filled.as_ref() }.map_or(&[][..], |filled| filled.text.as_bytes());
        // SAFETY: by this function's contract, `len` is null or valid for writing.
        unsafe { give(text, len) }
    })
}

/// Whether the Snippet of `filled` has `{clipboard}` in it, filled in or not;
/// false for null.
///
/// # Safety
///
/// `filled` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_snippet_text_asks_for_clipboard(
    filled: *const FerrolightSnippetText,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `filled` is null or live.
        unsafe { filled.as_ref() }.is_some_and(|filled| filled.asks_for_clipboard)
    })
}

/// Frees a filled-in Snippet; does nothing for null.
///
/// # Safety
///
/// `filled` is null or came from [`ferrolight_core_fill_snippet`] and was not
/// freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_snippet_text_free(filled: *mut FerrolightSnippetText) {
    guard((), || {
        if !filled.is_null() {
            // SAFETY: `filled` came from Box::into_raw in
            // ferrolight_core_fill_snippet and, by this function's contract, is
            // freed only once.
            drop(unsafe { Box::from_raw(filled) });
        }
    })
}

/// How many Items other than Quicklinks and Snippets the settings give a Keyword or a
/// hotkey; 0 if `settings` is null.
///
/// # Safety
///
/// `settings` is null or live.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_item_count(
    settings: *const FerrolightSettings,
) -> usize {
    guard(0, || {
        // SAFETY: by this function's contract, `settings` is null or live.
        unsafe { settings.as_ref() }.map_or(0, |settings| settings.snapshot.items.len())
    })
}

/// Writes Item `index` to `out` and returns true, its text valid until
/// `settings` is freed; returns false, writing nothing, if `settings` or `out`
/// is null or there is no such Item.
///
/// # Safety
///
/// `settings` is null or live. `out` is null or valid for writing one Item.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_settings_item(
    settings: *const FerrolightSettings,
    index: usize,
    out: *mut FerrolightItemKeys,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `settings` is null or live.
        let Some(settings) = (unsafe { settings.as_ref() }) else {
            return false;
        };
        let Some(item) = settings.snapshot.items.get(index) else {
            return false;
        };
        if out.is_null() {
            return false;
        }
        let keyword = item.keyword.as_deref().unwrap_or_default();
        let hotkey = item.hotkey.as_deref().unwrap_or_default();
        let item = FerrolightItemKeys {
            name: start_or_null(item.name.as_bytes()),
            name_len: item.name.len(),
            locator: start_or_null(item.item.as_bytes()),
            locator_len: item.item.len(),
            keyword: start_or_null(keyword.as_bytes()),
            keyword_len: keyword.len(),
            hotkey: start_or_null(hotkey.as_bytes()),
            hotkey_len: hotkey.len(),
            kind: kind_code(item.kind),
            gone: settings.snapshot.gone.get(index).copied().unwrap_or(false),
        };
        // SAFETY: `out` is not null and, by this function's contract, valid for
        // writing one Item.
        unsafe { out.write(item) };
        true
    })
}

/// Gives the Item at `item` its Keyword and its hotkey, in place of any it has;
/// with neither, it is taken off the list. Saves it, and returns a
/// `FERROLIGHT_SET_SETTING_` code.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `item` is null or
/// valid for reads, and each of its non-null pointers is valid for reads of its
/// length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_change_item(
    core: *mut FerrolightCore,
    item: *const FerrolightItemKeys,
) -> u32 {
    guard(SET_SETTING_FAILED, || {
        // SAFETY: by this function's contract, `core` is null or live and not
        // being freed, its settings synchronising every other call, and `item`
        // null or valid for reads.
        let (Some(core), Some(item)) = (unsafe { (core.as_ref(), item.as_ref()) }) else {
            return SET_SETTING_FAILED;
        };
        let Some(kind) = chosen_kind_from_code(item.kind) else {
            core.settings.refuse("a keyword or a hotkey is only for an app, a file, a folder, a settings page or a command");
            return SET_SETTING_INVALID;
        };
        // SAFETY: by this function's contract, each pointer is null or valid for
        // reads of its length.
        let texts = unsafe {
            [
                path_text(item.name, item.name_len),
                path_text(item.locator, item.locator_len),
                path_text(item.keyword, item.keyword_len),
                path_text(item.hotkey, item.hotkey_len),
            ]
        };
        let [Some(name), Some(item), keyword @ Some(_), hotkey @ Some(_)] = texts else {
            core.settings.refuse("the text is not UTF-8");
            return SET_SETTING_INVALID;
        };
        let code = core.settings.change_item(ItemKeys {
            name,
            kind,
            item,
            keyword,
            hotkey,
        });
        apply_settings(core);
        code
    })
}

/// What pressing the hotkey of `hotkey_len` bytes at `hotkey` does, one of
/// those the settings give an Item: one Result, to be chosen as
/// if Enter were pressed on it, or a notice naming an Item that is gone. No
/// Results when nothing has those keys. Null if `core` is null; otherwise the
/// caller frees the Results with [`ferrolight_results_free`].
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `hotkey` is null or
/// valid for reads of `hotkey_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_hotkey(
    core: *const FerrolightCore,
    hotkey: *const u8,
    hotkey_len: usize,
) -> *mut FerrolightResults {
    guard(ptr::null_mut(), || {
        // SAFETY: by this function's contract, `core` is null or live and not
        // being freed; the Core synchronises every other call itself.
        let Some(core) = (unsafe { core.as_ref() }) else {
            return ptr::null_mut();
        };
        // SAFETY: by this function's contract, `hotkey` is null or valid for
        // reads of `hotkey_len` bytes.
        let hotkey = unsafe { text(hotkey, hotkey_len) };
        let values = core.settings.values();
        let row = items::pressed(&values, &hotkey).map(|(kind, locator, name)| {
            match core.core.item_at(kind, locator) {
                Some(found) => item_row(found),
                None if core.core.are_gone(&[(kind, locator)])[0] => {
                    let (name, why) = items::not_found(kind, name);
                    Row {
                        name,
                        note: why.to_string(),
                        kind: kind_code(kind),
                        tier: TIER_NONE,
                        notice: true,
                        ..Row::default()
                    }
                }
                // Its Kind is not listed yet, as just after the computer starts,
                // so it is opened by where it was.
                None => Row {
                    name: name.to_string(),
                    locator: locator.to_string(),
                    kind: kind_code(kind),
                    tier: TIER_NONE,
                    ..Row::default()
                },
            }
        });
        let mut rows: Vec<Row> = row.into_iter().collect();
        say_texts(core, &mut rows);
        Box::into_raw(Box::new(FerrolightResults {
            rows,
            completion: String::new(),
            correction: String::new(),
            scope: None,
            selected: 0,
        }))
    })
}

/// Changes the Quicklink whose address is the `address_len` bytes at `address`
/// to the one at `link`, removes it if `link` is null, or adds `link` if there is
/// no address, saving it, and returns a `FERROLIGHT_SET_SETTING_` code.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `address` is null or
/// valid for reads of `address_len` bytes. `link` is null or valid for reads, and
/// each of its non-null pointers is valid for reads of its length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_change_quicklink(
    core: *mut FerrolightCore,
    address: *const u8,
    address_len: usize,
    link: *const FerrolightQuicklink,
) -> u32 {
    guard(SET_SETTING_FAILED, || {
        // SAFETY: by this function's contract, `core` is null or live and not
        // being freed; its settings synchronise every other call.
        let Some(core) = (unsafe { core.as_ref() }) else {
            return SET_SETTING_FAILED;
        };
        // SAFETY: by this function's contract, `address` is null or valid for
        // reads of its length, and `link` null or valid for reads.
        let (address, link) = unsafe { (path_text(address, address_len), link.as_ref()) };
        // SAFETY: by this function's contract, so is each of its pointers.
        let given = link.map(|link| unsafe { quicklink(link) });
        let (Some(address), None | Some(Some(_))) = (address, &given) else {
            core.settings.refuse("the text is not UTF-8");
            return SET_SETTING_INVALID;
        };
        let address = Some(address.as_str()).filter(|address| !address.is_empty());
        let code = core.settings.change_quicklink(address, given.flatten());
        apply_settings(core);
        code
    })
}

/// Changes the setting with the dotted key of `key_len` bytes at `key` to
/// `value`, saving it, and returns a `FERROLIGHT_SET_SETTING_` code.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `key` is null or
/// valid for reads of `key_len` bytes.
unsafe fn set_setting(
    core: *const FerrolightCore,
    key: *const u8,
    key_len: usize,
    value: Option<Value>,
) -> u32 {
    if core.is_null() {
        return SET_SETTING_FAILED;
    }
    // SAFETY: `core` is not null and, by this function's contract, a live Core
    // that is not being freed; its settings synchronise every other call.
    let core = unsafe { &*core };
    let Some(value) = value else {
        core.settings.refuse("the text is not UTF-8");
        return SET_SETTING_INVALID;
    };
    // SAFETY: by this function's contract, `key` is null or valid for reads of
    // `key_len` bytes.
    let key = unsafe { text(key, key_len) };
    let code = core.settings.set(&key, value);
    apply_settings(core);
    code
}

/// Changes the true-or-false setting `key` to `value`, and returns a
/// `FERROLIGHT_SET_SETTING_` code.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `key` is null or
/// valid for reads of `key_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_set_setting_bool(
    core: *mut FerrolightCore,
    key: *const u8,
    key_len: usize,
    value: bool,
) -> u32 {
    guard(SET_SETTING_FAILED, || {
        // SAFETY: by this function's contract, as `set_setting` requires.
        unsafe { set_setting(core, key, key_len, Some(Value::Bool(value))) }
    })
}

/// Changes the number setting `key` to `value`, and returns a
/// `FERROLIGHT_SET_SETTING_` code.
///
/// # Safety
///
/// As for [`ferrolight_core_set_setting_bool`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_set_setting_number(
    core: *mut FerrolightCore,
    key: *const u8,
    key_len: usize,
    value: u32,
) -> u32 {
    guard(SET_SETTING_FAILED, || {
        // SAFETY: by this function's contract, as `set_setting` requires.
        unsafe { set_setting(core, key, key_len, Some(Value::Number(value))) }
    })
}

/// Changes the text setting `key` to the `value_len` bytes at `value`, and
/// returns a `FERROLIGHT_SET_SETTING_` code; `FERROLIGHT_SET_SETTING_INVALID`
/// if they are not UTF-8.
///
/// # Safety
///
/// As for [`ferrolight_core_set_setting_bool`], and `value` is null or valid
/// for reads of `value_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_set_setting_text(
    core: *mut FerrolightCore,
    key: *const u8,
    key_len: usize,
    value: *const u8,
    value_len: usize,
) -> u32 {
    guard(SET_SETTING_FAILED, || {
        // SAFETY: by this function's contract, `value` is null or valid for reads
        // of `value_len` bytes.
        let value = unsafe { path_text(value, value_len) }.map(Value::Text);
        // SAFETY: by this function's contract, as `set_setting` requires.
        unsafe { set_setting(core, key, key_len, value) }
    })
}

/// Changes the list setting `key`, such as a list of folders, to the `count`
/// texts at `items`, and returns a `FERROLIGHT_SET_SETTING_` code;
/// `FERROLIGHT_SET_SETTING_INVALID` if any is not UTF-8, and
/// `FERROLIGHT_SET_SETTING_FAILED` if `items` is null while `count` is not 0.
///
/// # Safety
///
/// As for [`ferrolight_core_set_setting_bool`], and `items` is null or valid
/// for reads of `count` texts, each of whose non-null pointers is valid for
/// reads of its length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_set_setting_list(
    core: *mut FerrolightCore,
    key: *const u8,
    key_len: usize,
    items: *const FerrolightText,
    count: usize,
) -> u32 {
    guard(SET_SETTING_FAILED, || {
        // SAFETY: by this function's contract, `items` is null or valid for reads
        // of `count` texts.
        let Some(items) = (unsafe { list(items, count) }) else {
            return SET_SETTING_FAILED;
        };
        let value = items
            .iter()
            // SAFETY: by this function's contract, each non-null pointer is valid
            // for reads of its length.
            .map(|item| unsafe { path_text(item.text, item.len) })
            .collect::<Option<Vec<String>>>()
            .map(Value::List);
        // SAFETY: by this function's contract, as `set_setting` requires.
        unsafe { set_setting(core, key, key_len, value) }
    })
}

/// Reads the settings file again, such as after it was edited in a text
/// editor, and applies it. False if `core` is null or has no data directory.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_reload_settings(core: *mut FerrolightCore) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its settings synchronise every other call.
        let core = unsafe { &*core };
        let reloaded = core.settings.reload();
        apply_settings(core);
        reloaded
    })
}

/// Replaces the settings file with one giving every setting its default,
/// keeping the old file beside it as `settings.toml.old`, and applies it.
/// False if `core` is null, has no data directory, or the file could not be
/// written.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_reset_settings(core: *mut FerrolightCore) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its settings synchronise every other call.
        let core = unsafe { &*core };
        let reset = core.settings.reset();
        apply_settings(core);
        reset
    })
}

/// Whether first-run setup is still to be gone through on this computer: true
/// until [`ferrolight_core_finish_setup`] has recorded it in the data
/// directory. The record is kept beside the settings file, never in it, so a
/// settings file copied from another computer still leads to setup there.
/// False if `core` is null or has no data directory.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_setup_due(core: *const FerrolightCore) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its settings synchronise every other call.
        let core = unsafe { &*core };
        core.settings.setup_due()
    })
}

/// Records in the data directory that first-run setup was finished, so
/// [`ferrolight_core_setup_due`] is false from now on. False if `core` is
/// null, has no data directory, or the record could not be written.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_finish_setup(core: *mut FerrolightCore) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its settings synchronise every other call.
        let core = unsafe { &*core };
        core.settings.finish_setup()
    })
}

/// Whether the app, at `version`, may offer to move itself to the computer's
/// applications folder: true until [`ferrolight_core_decline_move_offer`] has
/// recorded that the offer was turned down for that same version. False if
/// `core` is null or has no data directory.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `version` is null or
/// valid for reads of `version_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_move_offer_due(
    core: *const FerrolightCore,
    version: *const u8,
    version_len: usize,
) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: by this function's contract, `version` is null or valid for
        // reads of `version_len` bytes.
        let version = unsafe { text(version, version_len) };
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its settings synchronise every other call.
        let core = unsafe { &*core };
        core.settings.move_offer_due(&version)
    })
}

/// Records in the data directory that the offer to move was turned down for
/// `version`, so [`ferrolight_core_move_offer_due`] is false for it from now
/// on. False if `core` is null, has no data directory, or the record could not
/// be written.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `version` is null or
/// valid for reads of `version_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_decline_move_offer(
    core: *mut FerrolightCore,
    version: *const u8,
    version_len: usize,
) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: by this function's contract, `version` is null or valid for
        // reads of `version_len` bytes.
        let version = unsafe { text(version, version_len) };
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its settings synchronise every other call.
        let core = unsafe { &*core };
        core.settings.decline_move_offer(&version)
    })
}

/// Sets the region the computer is set to, an ISO 3166 code of two ASCII
/// letters in any case, so that a currency name several currencies share means
/// the one used there; empty clears it. Returns false, changing nothing, if
/// `core` is null or `region` is anything else.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `region` is null or
/// valid for reads of `region_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_set_region(
    core: *mut FerrolightCore,
    region: *const u8,
    region_len: usize,
) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: by this function's contract, `region` is null or valid for
        // reads of `region_len` bytes.
        let region = unsafe { text(region, region_len) };
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its answers synchronise every other call.
        let core = unsafe { &*core };
        core.answers.set_region(&region)
    })
}

/// Returns the URL the app downloads the exchange rates from, as UTF-8 text that
/// lives as long as the program, and writes its length to `len` unless it is null.
///
/// # Safety
///
/// `len` is null or valid for writing one length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_exchange_rates_url(len: *mut usize) -> *const u8 {
    guard(ptr::null(), || {
        if !len.is_null() {
            // SAFETY: `len` is not null and, by this function's contract, valid
            // for writing one length.
            unsafe { len.write(EXCHANGE_RATES_URL.len()) };
        }
        EXCHANGE_RATES_URL.as_ptr()
    })
}

/// Whether the app should download the exchange rates now; false if `core` is
/// null, has no data directory, or the settings turn the download off.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_exchange_rates_due(core: *const FerrolightCore) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its answers synchronise every other call.
        let core = unsafe { &*core };
        core.settings.values().download_exchange_rates && core.answers.exchange_rates_due()
    })
}

/// Hands the core the body of a response from the exchange-rate URL. True once
/// its rates are saved and used; false, keeping the rates held before, otherwise.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `response` is null or
/// valid for reads of `response_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_accept_exchange_rates(
    core: *mut FerrolightCore,
    response: *const u8,
    response_len: usize,
) -> bool {
    guard(false, || {
        if core.is_null() || response.is_null() || response_len > isize::MAX as usize {
            return false;
        }
        // SAFETY: `response` is not null and, by this function's contract, valid
        // for reads of `response_len` bytes, which is at most isize::MAX.
        let response = unsafe { slice::from_raw_parts(response, response_len) };
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its answers synchronise every other call.
        let core = unsafe { &*core };
        core.answers.accept_exchange_rates(response)
    })
}

pub use crate::updates::FerrolightReleaseCheck;

/// What checking for updates found, read by [`ferrolight_release_check_outcome`].
/// The text stays valid until its check is freed.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FerrolightReleaseOutcome {
    /// A newer release's version, or, when up to date, the latest release's;
    /// empty otherwise.
    pub version: *const u8,
    pub version_len: usize,
    /// A newer release's page on GitHub, to open in the browser; empty otherwise.
    pub page: *const u8,
    pub page_len: usize,
    /// Why the check could not be made, in a sentence a person can act on;
    /// empty when it was made.
    pub reason: *const u8,
    pub reason_len: usize,
    /// What was found, as a `FERROLIGHT_RELEASE_` code.
    pub outcome: u32,
}

/// Returns the address the app asks for the latest release, as UTF-8 text that
/// lives as long as the program, and writes its length to `len` unless it is null.
///
/// # Safety
///
/// `len` is null or valid for writing one length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_latest_release_url(len: *mut usize) -> *const u8 {
    guard(ptr::null(), || {
        if !len.is_null() {
            // SAFETY: `len` is not null and, by this function's contract, valid
            // for writing one length.
            unsafe { len.write(LATEST_RELEASE_URL.len()) };
        }
        LATEST_RELEASE_URL.as_ptr()
    })
}

/// Returns the core's own version, the workspace's, as UTF-8 text that lives as
/// long as the program, and writes its length to `len` unless it is null.
///
/// # Safety
///
/// `len` is null or valid for writing one length.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_version(len: *mut usize) -> *const u8 {
    guard(ptr::null(), || {
        const VERSION: &str = env!("CARGO_PKG_VERSION");
        if !len.is_null() {
            // SAFETY: `len` is not null and, by this function's contract, valid
            // for writing one length.
            unsafe { len.write(VERSION.len()) };
        }
        VERSION.as_ptr()
    })
}

/// Decides what checking for updates found from GitHub's answer to the
/// latest-release address: its HTTP `status` (0 when nothing answered) and the
/// `response_len` bytes of its body at `response`, for the running build's
/// version, `current_len` bytes at `current`. Returns a check to read with
/// [`ferrolight_release_check_outcome`] and free with
/// [`ferrolight_release_check_free`]; null only if the core failed.
///
/// # Safety
///
/// `response` and `current` are each null or valid for reads of their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_read_latest_release(
    status: u32,
    response: *const u8,
    response_len: usize,
    current: *const u8,
    current_len: usize,
) -> *mut FerrolightReleaseCheck {
    guard(ptr::null_mut(), || {
        // SAFETY: by this function's contract, `response` is null or valid for
        // reads of `response_len` bytes.
        let response = unsafe { bytes(response, response_len) };
        // SAFETY: by this function's contract, `current` is null or valid for
        // reads of `current_len` bytes. Bytes that are not UTF-8 leave a
        // version that cannot be read.
        let current = unsafe { text(current, current_len) };
        Box::into_raw(Box::new(FerrolightReleaseCheck::new(
            status, &response, &current,
        )))
    })
}

/// Writes what `check` found to `out`. Returns false, writing nothing, if
/// either is null.
///
/// # Safety
///
/// `check` is null or a live check from [`ferrolight_read_latest_release`];
/// `out` is null or valid for writing one outcome.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_release_check_outcome(
    check: *const FerrolightReleaseCheck,
    out: *mut FerrolightReleaseOutcome,
) -> bool {
    guard(false, || {
        if check.is_null() || out.is_null() {
            return false;
        }
        // SAFETY: `check` is not null and, by this function's contract, live.
        let check = unsafe { &*check };
        let outcome = FerrolightReleaseOutcome {
            version: start_or_null(check.version.as_bytes()),
            version_len: check.version.len(),
            page: start_or_null(check.page.as_bytes()),
            page_len: check.page.len(),
            reason: start_or_null(check.reason.as_bytes()),
            reason_len: check.reason.len(),
            outcome: check.outcome,
        };
        // SAFETY: `out` is not null and, by this function's contract, valid for
        // writing one outcome.
        unsafe { out.write(outcome) };
        true
    })
}

/// Frees a check from [`ferrolight_read_latest_release`]; nothing for null.
///
/// # Safety
///
/// `check` is null or a live check, freed only once and not used after.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_release_check_free(check: *mut FerrolightReleaseCheck) {
    guard((), || {
        if !check.is_null() {
            // SAFETY: `check` came from Box::into_raw in
            // ferrolight_read_latest_release and, by this function's contract,
            // is freed only once.
            drop(unsafe { Box::from_raw(check) });
        }
    })
}

/// What a Preview shows, read by [`ferrolight_preview_contents`]. The text
/// stays valid until its Preview is freed.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FerrolightPreviewContents {
    /// The first lines of a file that shows its text; null otherwise.
    pub text: *const u8,
    pub text_len: usize,
    /// The file's size in bytes; 0 without one.
    pub size: u64,
    /// When it last changed, in seconds since 1970; 0 when not known.
    pub modified: i64,
    /// What is shown, as a `FERROLIGHT_PREVIEW_` code.
    pub shows: u32,
    /// Whether it has a size: a folder and a package have none.
    pub has_size: bool,
    /// Whether `modified` is known.
    pub has_modified: bool,
    /// Whether it is no longer there.
    pub is_gone: bool,
}

/// Reads what the Preview of the app, file or folder at `path` shows. Reads the
/// disk, so it is called off the main thread; needs no Core. Read it with
/// [`ferrolight_preview_contents`] and free it with [`ferrolight_preview_free`];
/// null only if the core failed.
///
/// # Safety
///
/// `path` is null or valid for reads of `path_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_read_preview(
    path: *const u8,
    path_len: usize,
) -> *mut FerrolightPreview {
    guard(ptr::null_mut(), || {
        // SAFETY: by this function's contract, `path` is null or valid for
        // reads of `path_len` bytes.
        let path = unsafe { path_text(path, path_len) };
        Box::into_raw(Box::new(FerrolightPreview::read(path.as_deref())))
    })
}

/// Writes what `preview` shows to `out`. False, writing nothing, if either is
/// null.
///
/// # Safety
///
/// `preview` is null or a live Preview, and `out` is null or valid for writing
/// one [`FerrolightPreviewContents`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_preview_contents(
    preview: *const FerrolightPreview,
    out: *mut FerrolightPreviewContents,
) -> bool {
    guard(false, || {
        if preview.is_null() || out.is_null() {
            return false;
        }
        // SAFETY: `preview` is not null and, by this function's contract, live.
        let preview = unsafe { &*preview };
        let (shows, text) = preview.shows();
        let contents = FerrolightPreviewContents {
            text: start_or_null(text.as_bytes()),
            text_len: text.len(),
            size: preview.size().unwrap_or(0),
            modified: preview.modified().unwrap_or(0),
            shows,
            has_size: preview.size().is_some(),
            has_modified: preview.modified().is_some(),
            is_gone: preview.is_gone(),
        };
        // SAFETY: `out` is not null and, by this function's contract, valid for
        // writing one FerrolightPreviewContents.
        unsafe { out.write(contents) };
        true
    })
}

/// Frees a Preview; does nothing for null.
///
/// # Safety
///
/// `preview` is null or came from [`ferrolight_read_preview`] and was not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_preview_free(preview: *mut FerrolightPreview) {
    guard((), || {
        if !preview.is_null() {
            // SAFETY: `preview` came from Box::into_raw in
            // ferrolight_read_preview and, by this function's contract, is freed
            // only once.
            drop(unsafe { Box::from_raw(preview) });
        }
    })
}

/// Finds the parts of the `text_len` bytes of text at `text` that are drawn in
/// the colours of code (ADR 0018). `file_name` is the name of the file it was
/// read from, or null for code that was copied. Can take milliseconds for a
/// long text, so it is called off the main thread; needs no Core. Read them
/// with [`ferrolight_code_parts`] and free them with [`ferrolight_code_free`];
/// null only if the core failed.
///
/// # Safety
///
/// `text` and `file_name` are each null or valid for reads of their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_read_code(
    text: *const u8,
    text_len: usize,
    file_name: *const u8,
    file_name_len: usize,
) -> *mut FerrolightCode {
    guard(ptr::null_mut(), || {
        // SAFETY: by this function's contract, `text` is null or valid for reads
        // of `text_len` bytes, and `file_name` of `file_name_len`.
        let (text, name) = unsafe {
            (
                self::text(text, text_len),
                self::text(file_name, file_name_len),
            )
        };
        let name = (!file_name.is_null()).then_some(name);
        Box::into_raw(Box::new(FerrolightCode::read(&text, name.as_deref())))
    })
}

/// The parts of `code`, in order and none over another, valid until it is
/// freed, with how many there are written to `count`. Null, with 0 written to
/// `count`, if `code` is null or has none.
///
/// # Safety
///
/// `code` is null or live. `count` is null or valid for writing one count.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_code_parts(
    code: *const FerrolightCode,
    count: *mut usize,
) -> *const FerrolightCodePart {
    guard(ptr::null(), || {
        // SAFETY: by this function's contract, `code` is null or live.
        let parts = unsafe { code.as_ref() }.map_or(&[][..], |code| code.parts());
        if !count.is_null() {
            // SAFETY: `count` is not null and, by this function's contract, valid
            // for writing one count.
            unsafe { count.write(parts.len()) };
        }
        if parts.is_empty() {
            ptr::null()
        } else {
            parts.as_ptr()
        }
    })
}

/// Frees the parts of a text; does nothing for null.
///
/// # Safety
///
/// `code` is null or came from [`ferrolight_read_code`] and was not freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_code_free(code: *mut FerrolightCode) {
    guard((), || {
        if !code.is_null() {
            // SAFETY: `code` came from Box::into_raw in ferrolight_read_code and,
            // by this function's contract, is freed only once.
            drop(unsafe { Box::from_raw(code) });
        }
    })
}

/// Whether the Preview is on; false for a null `core`.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_show_preview(core: *const FerrolightCore) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `core` is null or a live Core that
        // is not being freed; its settings synchronise every other call.
        unsafe { core.as_ref() }.is_some_and(|core| core.settings.show_preview())
    })
}

/// Turns the Preview on or off and saves it in the settings file. If it cannot
/// be saved it holds until `core` is freed. False only for a null `core`.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_set_show_preview(
    core: *mut FerrolightCore,
    on: bool,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `core` is null or a live Core that
        // is not being freed; its settings synchronise every other call.
        let Some(core) = (unsafe { core.as_ref() }) else {
            return false;
        };
        core.settings.set_show_preview(on);
        true
    })
}

/// A Tip, written by [`ferrolight_core_next_tip`]. Its text lasts as long as
/// the library is loaded.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct FerrolightTip {
    pub title: *const u8,
    pub title_len: usize,
    /// One or two sentences.
    pub text: *const u8,
    pub text_len: usize,
    /// The sign Flick holds up, as a `FERROLIGHT_TIP_SIGN_` code.
    pub sign: u32,
}

/// Writes the Tip after the last one shown to `out`, wrapping round, leaving out
/// any about something the settings switch off now. False, writing nothing and
/// moving nothing on, if either is null.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed, and `out` is null or
/// valid for writing one [`FerrolightTip`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_next_tip(
    core: *mut FerrolightCore,
    out: *mut FerrolightTip,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `core` is null or a live Core that
        // is not being freed; its Tips and settings synchronise every other call.
        let Some(core) = (unsafe { core.as_ref() }) else {
            return false;
        };
        if out.is_null() {
            return false;
        }
        let tip = core.tips.next(&core.settings.values());
        let written = FerrolightTip {
            title: tip.title.as_ptr(),
            title_len: tip.title.len(),
            text: tip.text.as_ptr(),
            text_len: tip.text.len(),
            sign: tip.sign,
        };
        // SAFETY: `out` is not null and, by this function's contract, valid for
        // writing one FerrolightTip.
        unsafe { out.write(written) };
        true
    })
}

/// Records that the answer of `answer_len` bytes at `answer` was copied for the
/// calculation of `query_len` bytes at `query`. True once recorded and saved.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `query` and `answer`
/// are each null or valid for reads of their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_record_calculation(
    core: *mut FerrolightCore,
    query: *const u8,
    query_len: usize,
    answer: *const u8,
    answer_len: usize,
) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: by this function's contract, `query` is null or valid for
        // reads of `query_len` bytes.
        let query = unsafe { text(query, query_len) };
        // SAFETY: as for `query`.
        let answer = unsafe { text(answer, answer_len) };
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its answers synchronise every other call.
        let core = unsafe { &*core };
        let recorded = core.answers.record(&query, &answer);
        if recorded {
            // Kept like any Query a Result was chosen for, to suggest it again.
            let _ = core.core.record_query(&query, SystemTime::now());
        }
        recorded
    })
}

/// Forgets every recorded calculation. True once forgotten; false if `core` is
/// null or the history could not be written.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_clear_calculations(core: *mut FerrolightCore) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its answers synchronise every other call.
        let core = unsafe { &*core };
        core.answers.clear()
    })
}

/// Records that the app, file, folder, settings page, Command, Quicklink or
/// Snippet of Kind code `kind` at the locator of `locator_len` bytes at `locator` was chosen for the Query of `query_len`
/// bytes at `query`, now: a Pick, and a use toward its Frecency. True once
/// recorded and saved. For a Quicklink opened with words, only the use is
/// recorded: the words are kept nowhere.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `query` and
/// `locator` are each null or valid for reads of their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_record_pick(
    core: *mut FerrolightCore,
    query: *const u8,
    query_len: usize,
    kind: u32,
    locator: *const u8,
    locator_len: usize,
) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        let Some(kind) = chosen_kind_from_code(kind) else {
            return false;
        };
        // SAFETY: by this function's contract, `query` is null or valid for
        // reads of `query_len` bytes.
        let query = unsafe { text(query, query_len) };
        // SAFETY: as for `query`.
        let locator = unsafe { text(locator, locator_len) };
        if locator.is_empty() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let core = unsafe { &*core };
        let now = SystemTime::now();
        if kind != Kind::Quicklink {
            return core.core.record_pick(&query, kind, &locator, now).is_ok();
        }
        let links = core.settings.values().quicklinks;
        let typed = match scope::choose(&query) {
            Chosen::One { words, .. } => words,
            _ => &query,
        };
        let (query, address) = match quicklinks::opened(&links, typed, &locator) {
            Some(quicklinks::Opened::WithoutWords(address)) => (query.as_str(), address),
            // The words are kept nowhere, so only the use is recorded.
            Some(quicklinks::Opened::WithWords(address)) => ("", address),
            None => return false,
        };
        core.core.record_pick(query, kind, address, now).is_ok()
    })
}

/// Forgets what put the app, file, folder, settings page or Command of Kind
/// code `kind` at `locator` where it is among the Results for `query`: its Pick
/// for that Query, or with nothing typed, everything learned about it. True once forgotten and saved;
/// false if there was nothing to forget.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `query` and
/// `locator` are each null or valid for reads of their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_forget(
    core: *mut FerrolightCore,
    query: *const u8,
    query_len: usize,
    kind: u32,
    locator: *const u8,
    locator_len: usize,
) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: by this function's contract, `query` is null or valid for
        // reads of `query_len` bytes.
        let query = unsafe { text(query, query_len) };
        // SAFETY: as for `query`.
        let locator = unsafe { text(locator, locator_len) };
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let core = unsafe { &*core };
        if kind == KIND_SUGGESTION {
            return matches!(core.core.forget_query(&locator), Ok(true));
        }
        let Some(kind) = chosen_kind_from_code(kind) else {
            return false;
        };
        // Nothing typed, or a Scope with nothing after it: the Item is listed
        // because it was opened before.
        let nothing_typed = match scope::choose(&query) {
            Chosen::One { words, .. } => words.trim().is_empty(),
            _ => query.trim().is_empty(),
        };
        let forgotten = if nothing_typed {
            core.core.forget_item(kind, &locator)
        } else {
            core.core.forget_pick(&query, kind, &locator)
        };
        matches!(forgotten, Ok(true))
    })
}

/// Forgets every Query in the Query History. True once forgotten and saved.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_clear_query_history(core: *mut FerrolightCore) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let core = unsafe { &*core };
        core.core.clear_query_history().is_ok()
    })
}

/// Pauses recording Queries, or takes it up again. True once saved.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_set_query_history_paused(
    core: *mut FerrolightCore,
    paused: bool,
) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let core = unsafe { &*core };
        core.core.set_query_history_paused(paused).is_ok()
    })
}

/// Whether recording Queries is paused; false for null.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_query_history_paused(core: *const FerrolightCore) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `core` is null or live.
        unsafe { core.as_ref() }.is_some_and(|core| core.core.query_history_paused())
    })
}

/// Forgets everything learned from what was chosen. True once forgotten and
/// saved, also when nothing was learned.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_forget_learned(core: *mut FerrolightCore) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; the Core synchronises every other call itself.
        let core = unsafe { &*core };
        core.core.forget_learned().is_ok()
    })
}

/// Opens the clipboard history kept in the folder at `data_dir` with the
/// 32-byte `key`, creating it there if there is none, and returns a
/// `FERROLIGHT_OPEN_CLIPBOARD_` code.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `data_dir` and `key`
/// are each null or valid for reads of their lengths.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_open_clipboard(
    core: *mut FerrolightCore,
    data_dir: *const u8,
    data_dir_len: usize,
    key: *const u8,
    key_len: usize,
) -> u32 {
    guard(OPEN_CLIPBOARD_FAILED, || {
        if core.is_null() || key.is_null() || key_len != CLIPBOARD_KEY_BYTES {
            return OPEN_CLIPBOARD_FAILED;
        }
        // SAFETY: by this function's contract, `data_dir` is null or valid for
        // reads of `data_dir_len` bytes.
        let Some(data_dir) = (unsafe { path_text(data_dir, data_dir_len) }) else {
            return OPEN_CLIPBOARD_FAILED;
        };
        if data_dir.is_empty() {
            return OPEN_CLIPBOARD_FAILED;
        }
        let mut copy = [0; CLIPBOARD_KEY_BYTES];
        // SAFETY: `key` is not null and, by this function's contract, valid for
        // reads of `key_len` bytes, which is the length of `copy`.
        copy.copy_from_slice(unsafe { slice::from_raw_parts(key, key_len) });
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its clipboard synchronises every other call.
        let core = unsafe { &*core };
        let opened = core.clipboard.open(Path::new(&data_dir), copy);
        copy.zeroize();
        match opened {
            Opening::Opened => OPEN_CLIPBOARD_OPENED,
            Opening::WrongKey => OPEN_CLIPBOARD_WRONG_KEY,
            Opening::Damaged => OPEN_CLIPBOARD_DAMAGED,
            Opening::Failed => OPEN_CLIPBOARD_FAILED,
        }
    })
}

/// Entry `id` of the open clipboard history, whole; null if `core` is null, no
/// history is open, it holds no such entry, or the entry could not be read.
/// Otherwise the caller frees it with [`ferrolight_clipboard_entry_free`].
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_clipboard_entry(
    core: *const FerrolightCore,
    id: i64,
) -> *mut FerrolightClipboardEntry {
    guard(ptr::null_mut(), || {
        if core.is_null() {
            return ptr::null_mut();
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its clipboard synchronises every other call.
        let core = unsafe { &*core };
        match core.clipboard.entry(id) {
            Some(entry) => Box::into_raw(Box::new(FerrolightClipboardEntry::new(entry))),
            None => ptr::null_mut(),
        }
    })
}

/// Writes what `entry` holds to `out` and returns true; returns false, writing
/// nothing, if `entry` or `out` is null. The pointers written stay valid until
/// the entry is freed.
///
/// # Safety
///
/// `entry` is null or came from [`ferrolight_core_clipboard_entry`] and has not
/// been freed. `out` is null or valid for writing one copy.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_clipboard_entry_read(
    entry: *const FerrolightClipboardEntry,
    out: *mut FerrolightCopied,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `entry` is null or live.
        let Some(entry) = (unsafe { entry.as_ref() }) else {
            return false;
        };
        if out.is_null() {
            return false;
        }
        let read = FerrolightCopied {
            content_kind: entry.content_kind,
            text: start_or_null(entry.text.as_bytes()),
            text_len: entry.text.len(),
            html: start_or_null(&entry.html),
            html_len: entry.html.len(),
            rtf: start_or_null(&entry.rtf),
            rtf_len: entry.rtf.len(),
            image: start_or_null(&entry.image),
            image_len: entry.image.len(),
            image_format: entry.image_format,
            image_width: entry.image_width,
            image_height: entry.image_height,
            paths: if entry.path_texts.is_empty() {
                ptr::null()
            } else {
                entry.path_texts.as_ptr()
            },
            path_count: entry.path_texts.len(),
            source_app_id: start_or_null(entry.source_app_id.as_bytes()),
            source_app_id_len: entry.source_app_id.len(),
            source_app_name: start_or_null(entry.source_app_name.as_bytes()),
            source_app_name_len: entry.source_app_name.len(),
            copied_at_ms: entry.copied_at_ms,
            concealed: false,
            transient: false,
        };
        // SAFETY: `out` is not null and, by this function's contract, valid for
        // writing one copy.
        unsafe { out.write(read) };
        true
    })
}

/// Frees an entry. Null is ignored.
///
/// # Safety
///
/// `entry` is null or came from [`ferrolight_core_clipboard_entry`] and has not
/// been freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_clipboard_entry_free(entry: *mut FerrolightClipboardEntry) {
    guard((), || {
        if !entry.is_null() {
            // SAFETY: by this function's contract, `entry` came from Box::into_raw
            // in ferrolight_core_clipboard_entry and is freed only here, once.
            drop(unsafe { Box::from_raw(entry) });
        }
    })
}

/// Writes `colour`, as a Result's `colour` gives it, in the notation a
/// `FERROLIGHT_NOTATION_` code names, to the `capacity` bytes at `out`, as UTF-8
/// with no zero after it, and returns its length: at most 40 bytes. Writes
/// nothing and returns 0 if `out` is null or too small, or the code is unknown.
///
/// # Safety
///
/// `out` is null or valid for writes of `capacity` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_write_colour(
    colour: u32,
    notation: u32,
    out: *mut u8,
    capacity: usize,
) -> usize {
    guard(0, || {
        let notation = match notation {
            NOTATION_HEX => Notation::Hex,
            NOTATION_RGB => Notation::Rgb,
            NOTATION_HSL => Notation::Hsl,
            NOTATION_OKLCH => Notation::Oklch,
            _ => return 0,
        };
        let written = notation.write(colour);
        if out.is_null() || written.len() > capacity {
            return 0;
        }
        // SAFETY: `out` is not null and, by this function's contract, valid for
        // writes of `capacity` bytes, which hold what is written.
        unsafe { ptr::copy_nonoverlapping(written.as_ptr(), out, written.len()) };
        written.len()
    })
}

/// Runs `body` on a live Core's clipboard history; false if `core` is null.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
unsafe fn with_clipboard(
    core: *const FerrolightCore,
    body: impl FnOnce(&Clipboard) -> bool,
) -> bool {
    // SAFETY: by this function's contract, `core` is null or a live Core that is
    // not being freed; its clipboard synchronises every other call.
    match unsafe { core.as_ref() } {
        Some(core) => body(&core.clipboard),
        None => false,
    }
}

/// Pins or unpins clipboard entry `id`. True if the open history holds it and
/// it is changed.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_pin_clipboard_entry(
    core: *mut FerrolightCore,
    id: i64,
    pinned: bool,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `core` is null or live.
        unsafe { with_clipboard(core, |clipboard| clipboard.pin(id, pinned)) }
    })
}

/// Deletes clipboard entry `id`. True if the open history held it.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_delete_clipboard_entry(
    core: *mut FerrolightCore,
    id: i64,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `core` is null or live.
        unsafe { with_clipboard(core, |clipboard| clipboard.delete(id)) }
    })
}

/// Puts back the clipboard entry deleted last, as it was and where it was, and
/// returns its id. 0 when there is none to put back or it could not be written.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_undo_delete_clipboard_entry(
    core: *mut FerrolightCore,
) -> i64 {
    guard(0, || {
        // SAFETY: by this function's contract, `core` is null or live.
        unsafe { core.as_ref() }.map_or(0, |core| core.clipboard.undo_delete())
    })
}

/// Forgets the clipboard entries deleted, so they can no longer be put back.
/// True once done.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_forget_deleted_clipboard_entries(
    core: *mut FerrolightCore,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `core` is null or live.
        unsafe { with_clipboard(core, Clipboard::forget_deleted) }
    })
}

/// Deletes every unpinned entry of the open clipboard history. True once done.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_clear_clipboard(core: *mut FerrolightCore) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `core` is null or live.
        unsafe { with_clipboard(core, |clipboard| clipboard.clear(false)) }
    })
}

/// Deletes every entry of the open clipboard history, pinned or not. True once done.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_clear_clipboard_everything(
    core: *mut FerrolightCore,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `core` is null or live.
        unsafe { with_clipboard(core, |clipboard| clipboard.clear(true)) }
    })
}

/// Pauses or resumes recording into the open clipboard history. True once done.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_set_clipboard_paused(
    core: *mut FerrolightCore,
    paused: bool,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `core` is null or live.
        unsafe { with_clipboard(core, |clipboard| clipboard.set_paused(paused)) }
    })
}

/// Whether recording into the open clipboard history is paused; false if
/// `core` is null or no history is open.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_clipboard_paused(core: *const FerrolightCore) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `core` is null or live.
        unsafe { with_clipboard(core, Clipboard::is_paused) }
    })
}

/// Keeps unpinned clipboard entries for `days` after they were last copied.
/// False, changing nothing, if `core` is null or `days` is zero.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_set_clipboard_retention(
    core: *mut FerrolightCore,
    days: u32,
) -> bool {
    guard(false, || {
        // SAFETY: by this function's contract, `core` is null or live.
        unsafe { with_clipboard(core, |clipboard| clipboard.set_retention(days)) }
    })
}

/// Closes the clipboard history, if one is open, keeping what it holds on disk.
/// False only if `core` is null.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_close_clipboard(core: *mut FerrolightCore) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its clipboard synchronises every other call.
        let core = unsafe { &*core };
        core.clipboard.close();
        true
    })
}

/// Closes the clipboard history, if one is open, and erases the one in the
/// folder at `data_dir`. True once erased, also when there was none there.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `data_dir` is null or
/// valid for reads of `data_dir_len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_erase_clipboard(
    core: *mut FerrolightCore,
    data_dir: *const u8,
    data_dir_len: usize,
) -> bool {
    guard(false, || {
        if core.is_null() {
            return false;
        }
        // SAFETY: by this function's contract, `data_dir` is null or valid for
        // reads of `data_dir_len` bytes.
        let Some(data_dir) = (unsafe { path_text(data_dir, data_dir_len) }) else {
            return false;
        };
        if data_dir.is_empty() {
            return false;
        }
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its clipboard synchronises every other call.
        let core = unsafe { &*core };
        core.clipboard.erase(Path::new(&data_dir))
    })
}

/// Records something copied in the open clipboard history and returns a
/// `FERROLIGHT_RECORD_CLIPBOARD_` code; on added or moved to the top, writes
/// the entry's id to `id` unless it is null.
///
/// # Safety
///
/// `core` is null or a live Core that is not being freed. `copied` is null or
/// valid for reads of one copy, whose non-null pointers are valid for reads of
/// their lengths and whose `paths` is null or valid for reads of `path_count`
/// texts, each likewise. `id` is null or valid for writing one id.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ferrolight_core_record_clipboard(
    core: *mut FerrolightCore,
    copied: *const FerrolightCopied,
    id: *mut i64,
) -> u32 {
    guard(RECORD_CLIPBOARD_FAILED, || {
        if core.is_null() || copied.is_null() {
            return RECORD_CLIPBOARD_FAILED;
        }
        // SAFETY: `copied` is not null and, by this function's contract, valid
        // for reads of one copy whose pointers are valid for their lengths.
        let Some((copied, copied_at)) = (unsafe { copied_from(&*copied) }) else {
            return RECORD_CLIPBOARD_FAILED;
        };
        // SAFETY: `core` is not null and, by this function's contract, a live Core
        // that is not being freed; its clipboard synchronises every other call.
        let core = unsafe { &*core };
        let recorded = match core.clipboard.record(copied, copied_at) {
            Ok(recorded) => recorded,
            Err(NotRecorded::Off) => return RECORD_CLIPBOARD_OFF,
            Err(NotRecorded::Failed) => return RECORD_CLIPBOARD_FAILED,
        };
        let (code, entry) = match recorded {
            Recorded::Added(entry) => (RECORD_CLIPBOARD_ADDED, Some(entry)),
            Recorded::MovedToTop(entry) => (RECORD_CLIPBOARD_MOVED_TO_TOP, Some(entry)),
            Recorded::Refused(Refusal::Concealed) => (RECORD_CLIPBOARD_CONCEALED, None),
            Recorded::Refused(Refusal::Transient) => (RECORD_CLIPBOARD_TRANSIENT, None),
            Recorded::Refused(Refusal::Paused) => (RECORD_CLIPBOARD_PAUSED, None),
            Recorded::Refused(Refusal::Empty) => (RECORD_CLIPBOARD_EMPTY, None),
            Recorded::Refused(Refusal::TooLarge) => (RECORD_CLIPBOARD_TOO_LARGE, None),
            Recorded::Refused(Refusal::Full) => (RECORD_CLIPBOARD_FULL, None),
        };
        if let (Some(entry), false) = (entry, id.is_null()) {
            // SAFETY: `id` is not null and, by this function's contract, valid
            // for writing one id.
            unsafe { id.write(entry.number()) };
        }
        code
    })
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn the_clipboard_keeps_entries_for_as_long_as_the_settings_say() {
        let folder =
            std::env::temp_dir().join(format!("ferrolight-ffi-retention-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("settings.toml"), "[clipboard]\nkeep_days = 7\n").unwrap();
        let data_dir = folder.to_str().unwrap();
        let core = ferrolight_core_new();

        // SAFETY: `core` is live and `data_dir` outlives the call.
        assert!(unsafe {
            ferrolight_core_set_data_directory(core, data_dir.as_ptr(), data_dir.len())
        });
        // SAFETY: `core` is live and not being freed.
        assert_eq!(unsafe { &*core }.clipboard.retention_days(), 7);

        let key = "clipboard.keep_days";
        // SAFETY: `core` is live and `key` outlives the call.
        let saved =
            unsafe { ferrolight_core_set_setting_number(core, key.as_ptr(), key.len(), 90) };
        assert_eq!(saved, settings::SET_SETTING_SAVED);
        // SAFETY: as above.
        assert_eq!(unsafe { &*core }.clipboard.retention_days(), 90);

        // SAFETY: `core` is live.
        assert!(unsafe { ferrolight_core_reset_settings(core) });
        // SAFETY: as above.
        assert_eq!(unsafe { &*core }.clipboard.retention_days(), 30);

        // SAFETY: freed once, and not used again.
        unsafe { ferrolight_core_free(core) };
        let _ = fs::remove_dir_all(&folder);
    }
}
