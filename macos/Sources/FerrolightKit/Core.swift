import FerrolightCore
import Foundation

/// The category an Item belongs to, or `answer` for a Result that carries an
/// answer instead of pointing at an Item.
public enum Kind: Sendable, Hashable {
    case app
    /// A file, or a package that macOS shows as one, such as an app found in the
    /// indexed folder. Its locator is its full path.
    case file
    /// A folder. Its locator is its full path.
    case folder
    /// An Instant Answer, or a recalled calculation. Its name is the text shown,
    /// its `copied` text is what Return copies, and its locator is the Query it
    /// answers.
    case answer
    /// A clipboard entry, listed by the clipboard Scope, or a notice about the
    /// clipboard history. Its name is the entry's preview; an entry carries its
    /// `clipboard` details, a notice none.
    case clipboard
    /// A page of System Settings, such as Displays. Its locator is the URL
    /// that opens it.
    case settingsPage
    /// A Suggestion: a past Query, whose locator is the text to put in the
    /// search field when it is chosen.
    case suggestion
    /// A Command, such as Lock Screen, which the app performs when it is
    /// chosen. Its locator is the raw value of its `SystemCommand`.
    case command
    /// The offer to search the web for a Query that finds nothing on this
    /// device, last among the Results. Its name is the Query, its locator the
    /// address that searches for it, its lead the words shown before the Query
    /// and its note the search engine. Nothing is sent until it is chosen.
    case webSearch
    /// A Scope offered for what is typed, first among the Results. Its name is
    /// the Scope's, and its locator the Query that narrows to it. Not an Item,
    /// so nothing is learned from it.
    case scope
    /// A Quicklink of the settings: a named address, opened in the default
    /// browser or in the app it belongs to. Its locator is the address with the
    /// `words` typed for it filled in; while it waits for them, choosing it puts
    /// its `fill` in the search field instead. Nothing is sent until it is
    /// chosen.
    case quicklink
    /// A Snippet of the settings: a text pasted into the app the person was in
    /// (ADR 0021). Its locator is its name, and its note the start of its text.
    case snippet
    /// An open window of another app (ADR 0022). Its name is its title, its locator
    /// its app's path, its note its app's name and where it is, and its `windowID`
    /// what the app knows it by; one without is a notice, or asks to let Ferrolight
    /// read the titles. Never recorded.
    case window

    /// How the Kind is worded on a Result's row.
    public var label: String {
        switch self {
        case .app: return "App"
        case .file: return "File"
        case .folder: return "Folder"
        case .answer: return "Answer"
        case .clipboard: return "Clipboard"
        case .settingsPage: return "Settings"
        case .suggestion: return "Suggestion"
        case .command: return "Command"
        case .webSearch: return "Web"
        // "Scope" is never said in the interface (rule W9).
        case .scope: return "Command"
        case .quicklink: return "Quicklink"
        case .snippet: return "Snippet"
        case .window: return "Window"
        }
    }

    var code: UInt32 {
        switch self {
        case .app: return UInt32(FERROLIGHT_KIND_APP)
        case .file: return UInt32(FERROLIGHT_KIND_FILE)
        case .folder: return UInt32(FERROLIGHT_KIND_FOLDER)
        case .answer: return UInt32(FERROLIGHT_KIND_ANSWER)
        case .clipboard: return UInt32(FERROLIGHT_KIND_CLIPBOARD)
        case .settingsPage: return UInt32(FERROLIGHT_KIND_SETTINGS)
        case .suggestion: return UInt32(FERROLIGHT_KIND_SUGGESTION)
        case .command: return UInt32(FERROLIGHT_KIND_COMMAND)
        case .webSearch: return UInt32(FERROLIGHT_KIND_WEB_SEARCH)
        case .scope: return UInt32(FERROLIGHT_KIND_SCOPE)
        case .quicklink: return UInt32(FERROLIGHT_KIND_QUICKLINK)
        case .snippet: return UInt32(FERROLIGHT_KIND_SNIPPET)
        case .window: return UInt32(FERROLIGHT_KIND_WINDOW)
        }
    }

    init?(code: UInt32) {
        switch code {
        case UInt32(FERROLIGHT_KIND_APP): self = .app
        case UInt32(FERROLIGHT_KIND_FILE): self = .file
        case UInt32(FERROLIGHT_KIND_FOLDER): self = .folder
        case UInt32(FERROLIGHT_KIND_ANSWER): self = .answer
        case UInt32(FERROLIGHT_KIND_CLIPBOARD): self = .clipboard
        case UInt32(FERROLIGHT_KIND_SETTINGS): self = .settingsPage
        case UInt32(FERROLIGHT_KIND_SUGGESTION): self = .suggestion
        case UInt32(FERROLIGHT_KIND_COMMAND): self = .command
        case UInt32(FERROLIGHT_KIND_WEB_SEARCH): self = .webSearch
        case UInt32(FERROLIGHT_KIND_SCOPE): self = .scope
        case UInt32(FERROLIGHT_KIND_QUICKLINK): self = .quicklink
        case UInt32(FERROLIGHT_KIND_SNIPPET): self = .snippet
        case UInt32(FERROLIGHT_KIND_WINDOW): self = .window
        default: return nil
        }
    }

    /// Whether this is an Item that can be chosen and learned about: an app,
    /// file, folder, settings page, Command, Quicklink or Snippet.
    var isItem: Bool {
        switch self {
        case .app, .file, .folder, .settingsPage, .command, .quicklink, .snippet: return true
        case .answer, .clipboard, .suggestion, .webSearch, .scope, .window: return false
        }
    }
}

/// What a clipboard entry holds.
public enum ClipboardContentKind: Sendable, Hashable {
    case text
    /// Formatted text, kept with its plain form and its RTF or HTML.
    case richText
    case image
    /// Files and folders, by their paths.
    case files

    var code: UInt32 {
        switch self {
        case .text: return UInt32(FERROLIGHT_CONTENT_TEXT)
        case .richText: return UInt32(FERROLIGHT_CONTENT_RICH_TEXT)
        case .image: return UInt32(FERROLIGHT_CONTENT_IMAGE)
        case .files: return UInt32(FERROLIGHT_CONTENT_FILES)
        }
    }

    init?(code: UInt32) {
        switch code {
        case UInt32(FERROLIGHT_CONTENT_TEXT): self = .text
        case UInt32(FERROLIGHT_CONTENT_RICH_TEXT): self = .richText
        case UInt32(FERROLIGHT_CONTENT_IMAGE): self = .image
        case UInt32(FERROLIGHT_CONTENT_FILES): self = .files
        default: return nil
        }
    }
}

/// What a clipboard entry is to a person, for the icon beside it, as the core
/// tells it.
public enum ClipboardEntryType: Sendable, Hashable {
    case text
    case link
    case email
    /// One colour, as `0xRRGGBBAA`.
    case colour(UInt32)
    case code
    case image
    case video
    case audio
    case document
    case folder
    case archive
    case app
    /// A file of any other type, or files of several.
    case file

    init?(code: UInt32, colour: UInt32) {
        switch code {
        case UInt32(FERROLIGHT_ENTRY_TEXT): self = .text
        case UInt32(FERROLIGHT_ENTRY_LINK): self = .link
        case UInt32(FERROLIGHT_ENTRY_EMAIL): self = .email
        case UInt32(FERROLIGHT_ENTRY_COLOUR): self = .colour(colour)
        case UInt32(FERROLIGHT_ENTRY_CODE): self = .code
        case UInt32(FERROLIGHT_ENTRY_IMAGE): self = .image
        case UInt32(FERROLIGHT_ENTRY_VIDEO): self = .video
        case UInt32(FERROLIGHT_ENTRY_AUDIO): self = .audio
        case UInt32(FERROLIGHT_ENTRY_DOCUMENT): self = .document
        case UInt32(FERROLIGHT_ENTRY_FOLDER): self = .folder
        case UInt32(FERROLIGHT_ENTRY_ARCHIVE): self = .archive
        case UInt32(FERROLIGHT_ENTRY_APP): self = .app
        case UInt32(FERROLIGHT_ENTRY_FILE): self = .file
        default: return nil
        }
    }
}

/// How an image's bytes are encoded, with the pasteboard type they are read
/// and written as.
public enum ClipboardImageFormat: Sendable, Hashable, CaseIterable {
    case png
    case tiff
    case jpeg
    case gif
    case heic
    case bmp

    /// The uniform type identifier of the format.
    public var typeIdentifier: String {
        switch self {
        case .png: return "public.png"
        case .tiff: return "public.tiff"
        case .jpeg: return "public.jpeg"
        case .gif: return "com.compuserve.gif"
        case .heic: return "public.heic"
        case .bmp: return "com.microsoft.bmp"
        }
    }

    var code: UInt32 {
        switch self {
        case .png: return UInt32(FERROLIGHT_IMAGE_PNG)
        case .tiff: return UInt32(FERROLIGHT_IMAGE_TIFF)
        case .jpeg: return UInt32(FERROLIGHT_IMAGE_JPEG)
        case .gif: return UInt32(FERROLIGHT_IMAGE_GIF)
        case .heic: return UInt32(FERROLIGHT_IMAGE_HEIC)
        case .bmp: return UInt32(FERROLIGHT_IMAGE_BMP)
        }
    }

    init?(code: UInt32) {
        guard let format = Self.allCases.first(where: { $0.code == code }) else { return nil }
        self = format
    }
}

/// What was copied.
public enum ClipboardContent: Sendable, Hashable {
    case text(String)
    /// Formatted text: its plain form, which is listed and searched, and the
    /// formatted forms it was copied with, nil when it had none.
    case richText(plain: String, html: Data?, rtf: Data?)
    /// An image: its encoded bytes, how they are encoded, and its size in
    /// pixels, 0 by 0 when not known.
    case image(Data, format: ClipboardImageFormat, width: Int, height: Int)
    /// Files and folders, by their full paths.
    case files([String])

    public var kind: ClipboardContentKind {
        switch self {
        case .text: return .text
        case .richText: return .richText
        case .image: return .image
        case .files: return .files
        }
    }
}

/// The app something was copied from, as far as it is known.
public struct ClipboardSourceApp: Sendable, Hashable {
    /// Its bundle identifier.
    public var identifier: String?
    /// Its name as the person sees it.
    public var name: String?

    public init(identifier: String? = nil, name: String? = nil) {
        self.identifier = identifier
        self.name = name
    }
}

/// Something the app saw copied, to be recorded in the clipboard history.
public struct Copied: Sendable, Hashable {
    /// What was copied; nil when it is concealed or transient, whose content
    /// is never read.
    public var content: ClipboardContent?
    public var sourceApp: ClipboardSourceApp
    public var copiedAt: Date
    /// Marked as concealed, as password managers mark passwords.
    public var isConcealed: Bool
    /// Marked as transient: to be pasted once and not remembered.
    public var isTransient: Bool

    public init(
        content: ClipboardContent?, sourceApp: ClipboardSourceApp = ClipboardSourceApp(),
        copiedAt: Date, isConcealed: Bool = false, isTransient: Bool = false
    ) {
        self.content = content
        self.sourceApp = sourceApp
        self.copiedAt = copiedAt
        self.isConcealed = isConcealed
        self.isTransient = isTransient
    }
}

/// What recording something copied did.
public enum ClipboardRecording: Sendable, Hashable {
    /// It is the newest entry now, with this id.
    case added(Int64)
    /// The same content was kept already: that entry is the newest now.
    case movedToTop(Int64)
    case refusedConcealed
    case refusedTransient
    case refusedPaused
    case refusedEmpty
    case refusedTooLarge
    /// The pinned entries alone leave no room within 5,000 entries and 1 GiB.
    case refusedFull
    /// No clipboard history is open.
    case off
    case failed

    init(code: UInt32, id: Int64) {
        switch code {
        case UInt32(FERROLIGHT_RECORD_CLIPBOARD_ADDED): self = .added(id)
        case UInt32(FERROLIGHT_RECORD_CLIPBOARD_MOVED_TO_TOP): self = .movedToTop(id)
        case UInt32(FERROLIGHT_RECORD_CLIPBOARD_CONCEALED): self = .refusedConcealed
        case UInt32(FERROLIGHT_RECORD_CLIPBOARD_TRANSIENT): self = .refusedTransient
        case UInt32(FERROLIGHT_RECORD_CLIPBOARD_PAUSED): self = .refusedPaused
        case UInt32(FERROLIGHT_RECORD_CLIPBOARD_EMPTY): self = .refusedEmpty
        case UInt32(FERROLIGHT_RECORD_CLIPBOARD_TOO_LARGE): self = .refusedTooLarge
        case UInt32(FERROLIGHT_RECORD_CLIPBOARD_FULL): self = .refusedFull
        case UInt32(FERROLIGHT_RECORD_CLIPBOARD_OFF): self = .off
        default: self = .failed
        }
    }
}

/// What opening the clipboard history did.
public enum ClipboardOpening: Sendable, Hashable {
    case opened
    /// The history in the folder was made with another key; nothing changed.
    case wrongKey
    /// The folder holds files that are not a history this version can read.
    case damaged
    /// The key or the folder could not be used.
    case failed
}

/// One clipboard entry, whole, as it is pasted.
public struct ClipboardEntry: Sendable, Hashable {
    public let id: Int64
    public let content: ClipboardContent
    public let sourceApp: ClipboardSourceApp
    /// When it was last copied.
    public let copiedAt: Date
}

/// What a Result of Kind `clipboard` says about its entry, besides its preview.
public struct ClipboardDetails: Sendable, Hashable {
    /// The entry's id, which the clipboard calls take.
    public let entryID: Int64
    /// When it was last copied.
    public let copiedAt: Date
    /// The name of the app it was copied from, if known.
    public let sourceApp: String?
    public let content: ClipboardContentKind
    public let type: ClipboardEntryType
    /// Whether it has a picture of its own to show in place of its type's
    /// icon: a copied image, or one image file or app alone.
    public let hasPicture: Bool
    public let isPinned: Bool

    public init(
        entryID: Int64, copiedAt: Date, sourceApp: String?, content: ClipboardContentKind,
        type: ClipboardEntryType, hasPicture: Bool = false, isPinned: Bool
    ) {
        self.entryID = entryID
        self.copiedAt = copiedAt
        self.sourceApp = sourceApp
        self.content = content
        self.type = type
        self.hasPicture = hasPicture
        self.isPinned = isPinned
    }
}

/// What the file index is doing.
public enum IndexState: Sendable, Hashable {
    /// No folder is being indexed.
    case idle
    /// The folder is being read, to build the index or to catch up with the disk.
    /// A first reading adds each folder's files and folders as soon as that
    /// folder is listed, so they are found and counted while it goes on.
    case scanning
    /// The index is in line with the disk and follows changes as they happen.
    case watching
    /// Changes cannot be followed as they happen, so the folder is read again
    /// every few minutes.
    case notWatching

    init?(code: UInt32) {
        switch code {
        case UInt32(FERROLIGHT_INDEX_STATE_IDLE): self = .idle
        case UInt32(FERROLIGHT_INDEX_STATE_SCANNING): self = .scanning
        case UInt32(FERROLIGHT_INDEX_STATE_WATCHING): self = .watching
        case UInt32(FERROLIGHT_INDEX_STATE_NOT_WATCHING): self = .notWatching
        default: return nil
        }
    }
}

/// What the file index holds and what it is doing.
public struct IndexStatus: Sendable, Hashable {
    /// File Items in the index, packages and links included.
    public let files: Int
    /// Folder Items in the index.
    public let folders: Int
    /// Folders whose contents could not be read, as last counted.
    public let unreadableFolders: Int
    /// Names left out because they are not valid Unicode, as last counted.
    public let nonUnicodeNames: Int
    public let state: IndexState
    /// Whether the index started from a saved index rather than from nothing.
    public let loadedSavedIndex: Bool

    /// The status of a core that indexes nothing.
    static let empty = IndexStatus(
        files: 0, folders: 0, unreadableFolders: 0, nonUnicodeNames: 0, state: .idle,
        loadedSavedIndex: false)
}

/// Whether indexing a folder started.
public enum IndexingStart: Sendable, Hashable {
    case started
    /// The path does not lead to a folder that can be reached.
    case notAFolder
    /// Indexing could not start for another reason.
    case couldNotStart
}

/// How well an Item's name matches a Query, best first.
public enum Tier: Sendable, Hashable {
    case exactName
    case namePrefix
    case wordPrefix
    case initials
    case substring
    case loose

    init?(code: UInt32) {
        switch code {
        case UInt32(FERROLIGHT_TIER_EXACT_NAME): self = .exactName
        case UInt32(FERROLIGHT_TIER_NAME_PREFIX): self = .namePrefix
        case UInt32(FERROLIGHT_TIER_WORD_PREFIX): self = .wordPrefix
        case UInt32(FERROLIGHT_TIER_INITIALS): self = .initials
        case UInt32(FERROLIGHT_TIER_SUBSTRING): self = .substring
        case UInt32(FERROLIGHT_TIER_LOOSE): self = .loose
        default: return nil
        }
    }
}

/// An Item handed to the core: the name a Query is matched against, and the
/// locator the interface opens it by (for an app, its bundle path).
public struct Item: Sendable, Hashable {
    public let name: String
    public let locator: String

    public init(name: String, locator: String) {
        self.name = name
        self.locator = locator
    }
}

/// One Result the core returned for a Query.
public struct SearchResult: Sendable, Hashable {
    /// An Item's name, or the text an answer shows.
    public let name: String
    /// Where an Item is found; for an answer, the Query it answers.
    public let locator: String
    public let kind: Kind
    /// How well an Item's name matched; nil for an answer, which matches no
    /// name, and for an Item listed with nothing typed.
    public let tier: Tier?
    /// An answer's text to copy when it is chosen; empty for an Item.
    public let copied: String
    /// A short note shown under an answer, such as the date of the exchange
    /// rates or a time zone, under a web search, its search engine, under a
    /// Snippet, the start of its text, or under a window, its app; nil for every other Item and for an answer
    /// without one.
    public let note: String?
    /// Text shown before the name in a quieter style: for a recalled calculation,
    /// its Query and an equals sign ("120 + 15% ="), the name being its answer;
    /// for a web search, "Search the web for", the name being the Query; nil for
    /// everything else.
    public let lead: String?
    /// The words typed for a Quicklink, shown after its name; nil for one without
    /// words and for everything else. Never logged or kept.
    public let words: String?
    /// What choosing a Quicklink that waits for its words puts in the search
    /// field, its Keyword and a space ("g "), in place of opening it; nil for
    /// everything else.
    public let fill: String?
    /// A Quicklink's address as the settings have it, without any words, which
    /// names it there; nil for everything else.
    public let savedAddress: String?
    /// The Keyword of an app, file, folder, settings page, Command or Snippet, for the
    /// line under its name to start with (ADR 0020); nil for one without and for
    /// everything else, as a Quicklink's note has its own.
    public let keyword: String?
    /// A clipboard entry's id, time, source app, content and whether it is
    /// pinned; nil for every other Result, and for a clipboard notice.
    public let clipboard: ClipboardDetails?
    /// Whether what was learned put this app, file or folder where it is, so
    /// it can be forgotten (see `Core.forget(query:result:)`): it was chosen for
    /// this very Query, so it is first, or it is listed with nothing typed.
    public let isForgettable: Bool
    /// Whether Return or a click does anything with this Result, as the core
    /// says. A notice cannot be chosen: an answer with nothing to copy, such as
    /// "No calculations yet", which `=` shows while the Calculation History is
    /// empty, or a clipboard Result without an entry, such as "Clipboard
    /// history is off".
    public let isChoosable: Bool
    /// Whether the core marks this as an Instant Answer that may be drawn in
    /// the search field after the Query, when it fits there, instead of as a
    /// row. Not a recalled calculation, whose Query is read before it in its
    /// row, a notice, or an answer converting money at an exchange rate a week
    /// older than the others, whose note says so and is read in full in its row.
    public let mayShowInField: Bool
    /// What the app knows an open window by; 0 for everything else, and for what
    /// their Scope says while it lists none.
    public let windowID: UInt64

    /// Whether this is the same Item or entry as `other`, wherever and however
    /// it is listed now.
    func isSame(as other: SearchResult) -> Bool {
        kind == other.kind && locator == other.locator
            && clipboard?.entryID == other.clipboard?.entryID && windowID == other.windowID
    }

    public init(
        name: String, locator: String, kind: Kind, tier: Tier?, copied: String = "",
        note: String? = nil, lead: String? = nil, words: String? = nil, fill: String? = nil,
        savedAddress: String? = nil, keyword: String? = nil, clipboard: ClipboardDetails? = nil,
        isForgettable: Bool = false, isChoosable: Bool = true, mayShowInField: Bool = false,
        windowID: UInt64 = 0
    ) {
        self.name = name
        self.locator = locator
        self.kind = kind
        self.tier = tier
        self.copied = copied
        self.note = note
        self.lead = lead
        self.words = words
        self.fill = fill
        self.savedAddress = savedAddress
        self.keyword = keyword
        self.clipboard = clipboard
        self.isForgettable = isForgettable
        self.isChoosable = isChoosable
        self.mayShowInField = mayShowInField
        self.windowID = windowID
    }
}

/// The Scope a Query is narrowed to, as the core chose it once a space ended
/// the letters that name it: what the search field shows as an icon before it.
public struct ChosenScope: Sendable, Hashable {
    /// What the Scope lists: "Files", "Clipboard history".
    public let label: String
    /// The start of the Query that names the Scope, with any spaces around it
    /// ("/file "), so that the rest of the Query is the words that filter in it.
    public let prefix: String

    public init(label: String, prefix: String) {
        self.label = label
        self.prefix = prefix
    }
}

/// What the core found for a Query.
public struct Found: Sendable, Hashable {
    /// The best Results, in the order the core ranked them.
    public let results: [SearchResult]
    /// The Completion of the Query: the text that would finish it as the first
    /// Result's name, or empty.
    public let completion: String
    /// The Scope the Query is narrowed to, once a space ends the letters that
    /// name it; nil for an ordinary Query.
    public let scope: ChosenScope?
    /// The Correction the Query was searched for as, in its place, because as
    /// typed it found nothing solid; empty when there is none (ADR 0009).
    public let correction: String
    /// The position of the Result to select at first: past the Scopes offered
    /// above what was found, unless nothing better was.
    public let selected: Int

    public init(
        results: [SearchResult], completion: String = "", scope: ChosenScope? = nil,
        correction: String = "", selected: Int = 0
    ) {
        self.results = results
        self.completion = completion
        self.scope = scope
        self.correction = correction
        self.selected = selected
    }
}

/// One short line about something Ferrolight can do, shown in the Preview while
/// no Result is selected, with Flick holding up its sign (ADR 0013). The core
/// words it with this Mac's keys.
public struct Tip: Sendable, Hashable {
    /// What Flick holds up.
    public enum Sign: Sendable, Hashable, CaseIterable {
        /// No sign: Flick sleeps.
        case none
        case slash
        case equals
        case percent
        case coin
        case clock
        /// The initials `vsc`.
        case initials
        case menu
        /// The number `1`.
        case number
        case clipboard
        /// A star, and Flick beams.
        case star
        /// A `Tab` key.
        case tab
        case eye
        /// The Keyword `g`, and a space.
        case keyword
        /// Two keys pressed together.
        case hotkey
        /// Lines of text, and a text cursor.
        case snippet
        /// A window.
        case window

        init?(code: UInt32) {
            switch code {
            case UInt32(FERROLIGHT_TIP_SIGN_NONE): self = .none
            case UInt32(FERROLIGHT_TIP_SIGN_SLASH): self = .slash
            case UInt32(FERROLIGHT_TIP_SIGN_EQUALS): self = .equals
            case UInt32(FERROLIGHT_TIP_SIGN_PERCENT): self = .percent
            case UInt32(FERROLIGHT_TIP_SIGN_COIN): self = .coin
            case UInt32(FERROLIGHT_TIP_SIGN_CLOCK): self = .clock
            case UInt32(FERROLIGHT_TIP_SIGN_INITIALS): self = .initials
            case UInt32(FERROLIGHT_TIP_SIGN_MENU): self = .menu
            case UInt32(FERROLIGHT_TIP_SIGN_NUMBER): self = .number
            case UInt32(FERROLIGHT_TIP_SIGN_CLIPBOARD): self = .clipboard
            case UInt32(FERROLIGHT_TIP_SIGN_STAR): self = .star
            case UInt32(FERROLIGHT_TIP_SIGN_TAB): self = .tab
            case UInt32(FERROLIGHT_TIP_SIGN_EYE): self = .eye
            case UInt32(FERROLIGHT_TIP_SIGN_KEYWORD): self = .keyword
            case UInt32(FERROLIGHT_TIP_SIGN_HOTKEY): self = .hotkey
            case UInt32(FERROLIGHT_TIP_SIGN_SNIPPET): self = .snippet
            case UInt32(FERROLIGHT_TIP_SIGN_WINDOW): self = .window
            default: return nil
            }
        }
    }

    public let title: String
    /// One or two sentences.
    public let text: String
    public let sign: Sign

    public init(title: String, text: String, sign: Sign) {
        self.title = title
        self.text = text
        self.sign = sign
    }
}

/// The Rust core, reached through its C-compatible boundary (ADR 0004).
///
/// The core keeps itself consistent, so any of these calls may run at the same
/// time on any threads. Only freeing it needs it alone, and that happens once no
/// one holds the Core any more. Indexing a folder and saving the index can wait
/// for a long time (see each), so they belong off the main thread.
public final class Core: @unchecked Sendable {
    /// The boundary version this interface was written against.
    public static let expectedABIVersion: UInt32 = 30

    /// The boundary version the linked core reports.
    public static var abiVersion: UInt32 {
        ferrolight_abi_version()
    }

    /// The core, for the wrappers in this module's other files.
    let handle: OpaquePointer

    /// A core holding no Items; nil only if the core could not be created.
    public init?() {
        guard let handle = ferrolight_core_new() else { return nil }
        self.handle = handle
    }

    /// Stops any indexing, saving the index if it changed, and frees the core.
    deinit {
        ferrolight_core_free(handle)
    }

    /// Replaces every Item of `kind` with `items`. False if the core refused.
    @discardableResult
    public func replaceItems(kind: Kind, items: [Item]) -> Bool {
        // Every name and locator, one after another, so all of them stay alive
        // through the single call.
        var bytes: [UInt8] = []
        var spans: [(name: Range<Int>, locator: Range<Int>)] = []
        spans.reserveCapacity(items.count)
        for item in items {
            let nameStart = bytes.count
            bytes.append(contentsOf: item.name.utf8)
            let locatorStart = bytes.count
            bytes.append(contentsOf: item.locator.utf8)
            spans.append((nameStart..<locatorStart, locatorStart..<bytes.count))
        }
        return bytes.withUnsafeBufferPointer { buffer in
            let base = buffer.baseAddress
            let cItems = spans.map { span in
                FerrolightItem(
                    name: base.map { $0 + span.name.lowerBound },
                    name_len: span.name.count,
                    locator: base.map { $0 + span.locator.lowerBound },
                    locator_len: span.locator.count)
            }
            return cItems.withUnsafeBufferPointer { list in
                ferrolight_core_replace_items(handle, kind.code, list.baseAddress, list.count)
            }
        }
    }

    /// The best `limit` Results for `query`, in the order the core ranked them.
    public func search(_ query: String, limit: Int) -> [SearchResult] {
        lookUp(query, limit: limit).results
    }

    /// The best `limit` Results for `query`, in the order the core ranked them,
    /// with the Completion of the Query and the Scope it is narrowed to.
    public func lookUp(_ query: String, limit: Int) -> Found {
        var query = query
        let found = query.withUTF8 { text in
            ferrolight_core_search(handle, text.baseAddress, text.count, max(limit, 0))
        }
        guard let found else { return Found(results: []) }
        defer { ferrolight_results_free(found) }
        var completionLength = 0
        let completion = Self.string(
            ferrolight_results_completion(found, &completionLength), completionLength)
        var correctionLength = 0
        let correction = Self.string(
            ferrolight_results_correction(found, &correctionLength), correctionLength)
        var labelLength = 0
        var wordsStart = 0
        let label = Self.string(
            ferrolight_results_scope(found, &labelLength, &wordsStart), labelLength)
        // The words start after the spaces that end the Scope, so the offset is
        // between characters.
        let scope =
            label.isEmpty
            ? nil
            : String(query.utf8.prefix(wordsStart)).map { ChosenScope(label: label, prefix: $0) }

        let count = ferrolight_results_count(found)
        var results: [SearchResult] = []
        results.reserveCapacity(count)
        var result = FerrolightResult()
        for index in 0..<count where ferrolight_results_get(found, index, &result) {
            if let read = Self.searchResult(result) { results.append(read) }
        }
        return Found(
            results: results, completion: completion, scope: scope, correction: correction,
            selected: ferrolight_results_selected(found))
    }

    /// What to do when `hotkey`, one the settings give an Item, is
    /// pressed in any app: the one Result to choose as if Return were pressed on
    /// it, or a notice that names an Item that is gone, which cannot be chosen;
    /// nil when nothing has those keys (ADR 0020). Once it is opened, tell
    /// `recordPick` with an empty Query, which counts it as a use.
    public func pressed(_ hotkey: String) -> SearchResult? {
        var hotkey = hotkey
        let found = hotkey.withUTF8 {
            ferrolight_core_hotkey(handle, $0.baseAddress, $0.count)
        }
        defer { ferrolight_results_free(found) }
        var result = FerrolightResult()
        guard ferrolight_results_get(found, 0, &result) else { return nil }
        return Self.searchResult(result)
    }

    /// The Result the core described, its text copied; nil for a Kind this app
    /// does not know.
    private static func searchResult(_ result: FerrolightResult) -> SearchResult? {
        guard let kind = Kind(code: result.kind) else { return nil }
        func text(_ start: UnsafePointer<UInt8>?, _ length: Int) -> String? {
            let text = string(start, length)
            return text.isEmpty ? nil : text
        }
        return SearchResult(
            name: string(result.name, result.name_len),
            locator: string(result.locator, result.locator_len),
            kind: kind,
            // An answer and a clipboard entry have no Tier, nor has an Item
            // listed with nothing typed.
            tier: Tier(code: result.tier),
            copied: string(result.copied, result.copied_len),
            note: text(result.note, result.note_len),
            lead: text(result.lead, result.lead_len),
            words: text(result.words, result.words_len),
            fill: text(result.fill, result.fill_len),
            savedAddress: text(result.saved_address, result.saved_address_len),
            keyword: text(result.keyword, result.keyword_len),
            clipboard: kind == .clipboard ? clipboardDetails(result) : nil,
            isForgettable: result.forgettable,
            isChoosable: result.choosable,
            mayShowInField: result.may_show_in_field, windowID: result.window_id)
    }

    /// What a clipboard Result says about its entry; nil for a notice.
    private static func clipboardDetails(_ result: FerrolightResult) -> ClipboardDetails? {
        guard result.entry_id != 0,
            let content = ClipboardContentKind(code: result.content_kind),
            let type = ClipboardEntryType(code: result.entry_type, colour: result.colour)
        else { return nil }
        let sourceApp = string(result.source_app, result.source_app_len)
        return ClipboardDetails(
            entryID: result.entry_id, copiedAt: date(milliseconds: result.copied_at_ms),
            sourceApp: sourceApp.isEmpty ? nil : sourceApp, content: content,
            type: type, hasPicture: result.has_picture, isPinned: result.pinned)
    }

    private static func date(milliseconds: Int64) -> Date {
        Date(timeIntervalSince1970: Double(milliseconds) / 1000)
    }

    private static func milliseconds(_ date: Date) -> Int64 {
        Int64((date.timeIntervalSince1970 * 1000).rounded())
    }

    /// Starts indexing the folder at `root`: from then on its files and folders
    /// are found by name, and the index follows changes on disk until the core is
    /// released or another folder is indexed. The index is saved in
    /// `dataDirectory`, if given, and a saved index found there is loaded before
    /// this returns, so it can wait; call it off the main thread.
    public func indexFolder(_ root: String, dataDirectory: String?) -> IndexingStart {
        var root = root
        var dataDirectory = dataDirectory ?? ""
        let code = root.withUTF8 { rootBytes in
            dataDirectory.withUTF8 { dataBytes in
                ferrolight_core_index_folder(
                    handle, rootBytes.baseAddress, rootBytes.count, dataBytes.baseAddress,
                    dataBytes.count)
            }
        }
        switch code {
        case UInt32(FERROLIGHT_INDEX_FOLDER_STARTED): return .started
        case UInt32(FERROLIGHT_INDEX_FOLDER_NOT_A_FOLDER): return .notAFolder
        default: return .couldNotStart
        }
    }

    /// Starts indexing the folders the settings name, with `~` standing for
    /// `home`: each indexed folder, leaving out each excluded one with everything
    /// in it. From then on the core indexes them again whenever those settings
    /// change. The index is saved in `dataDirectory`, if given; as with
    /// `indexFolder`, call it off the main thread.
    public func indexFolders(home: String, dataDirectory: String?) -> IndexingStart {
        var home = home
        var dataDirectory = dataDirectory ?? ""
        let code = home.withUTF8 { homeBytes in
            dataDirectory.withUTF8 { dataBytes in
                ferrolight_core_index_folders(
                    handle, homeBytes.baseAddress, homeBytes.count, dataBytes.baseAddress,
                    dataBytes.count)
            }
        }
        switch code {
        case UInt32(FERROLIGHT_INDEX_FOLDER_STARTED): return .started
        case UInt32(FERROLIGHT_INDEX_FOLDER_NOT_A_FOLDER): return .notAFolder
        default: return .couldNotStart
        }
    }

    /// What the file index holds and what it is doing. Quick enough to call often.
    public func indexStatus() -> IndexStatus {
        var status = FerrolightIndexStatus()
        guard ferrolight_core_index_status(handle, &status),
            let state = IndexState(code: status.state)
        else { return .empty }
        return IndexStatus(
            files: Int(clamping: status.files),
            folders: Int(clamping: status.folders),
            unreadableFolders: Int(clamping: status.unreadable_folders),
            nonUnicodeNames: Int(clamping: status.non_unicode_names),
            state: state,
            loadedSavedIndex: status.loaded_saved_index)
    }

    /// Saves the file index to the data directory now. False if no folder is
    /// indexed, it has no data directory, or the file could not be written.
    /// Waits while the whole folder is being read, which the first time can take
    /// minutes; call it off the main thread.
    @discardableResult
    public func saveIndex() -> Bool {
        ferrolight_core_save_index(handle)
    }

    /// Keeps the exchange rates, the calculation history and what is learned
    /// from what is chosen in the folder at `path`, created when first written,
    /// and loads what is saved there. False if the core refused the path. Reads
    /// three small files.
    @discardableResult
    public func setDataDirectory(_ path: String) -> Bool {
        var path = path
        return path.withUTF8 { bytes in
            ferrolight_core_set_data_directory(handle, bytes.baseAddress, bytes.count)
        }
    }

    /// Tells the core the region this Mac is set to, an ISO 3166 code such as
    /// "NP" (`Locale.current.region?.identifier`), so that a currency name
    /// several currencies share, such as "rupees" or "$", means the one used
    /// there. Empty clears it. False if the core refused the code because it
    /// is not two letters, such as "419", a region made of several countries.
    @discardableResult
    public func setRegion(_ code: String) -> Bool {
        var code = code
        return code.withUTF8 { bytes in
            ferrolight_core_set_region(handle, bytes.baseAddress, bytes.count)
        }
    }

    /// The one URL Ferrolight downloads from: the exchange rates. Nil only if
    /// the core's text is not a URL.
    public static var exchangeRatesURL: URL? {
        var length = 0
        let text = string(ferrolight_exchange_rates_url(&length), length)
        return URL(string: text)
    }

    /// Whether the exchange rates should be downloaded now: none are saved, or
    /// they were downloaded more than a day ago. Never without a data directory.
    public func exchangeRatesAreDue() -> Bool {
        ferrolight_core_exchange_rates_due(handle)
    }

    /// Hands the core the body of a response from `exchangeRatesURL`. True once
    /// the rates are saved and used; false, keeping the rates before, if they are
    /// not exchange rates or could not be saved. Writes a file; call it off the
    /// main thread.
    @discardableResult
    public func acceptExchangeRates(_ response: Data) -> Bool {
        response.withUnsafeBytes { buffer in
            ferrolight_core_accept_exchange_rates(
                handle, buffer.bindMemory(to: UInt8.self).baseAddress, buffer.count)
        }
    }

    /// Records that `answer` was copied for the calculation `query`, so the
    /// Query `=` recalls it. False if it was not recorded.
    @discardableResult
    public func recordCalculation(query: String, answer: String) -> Bool {
        var query = query
        var answer = answer
        return query.withUTF8 { queryBytes in
            answer.withUTF8 { answerBytes in
                ferrolight_core_record_calculation(
                    handle, queryBytes.baseAddress, queryBytes.count, answerBytes.baseAddress,
                    answerBytes.count)
            }
        }
    }

    /// Forgets every recorded calculation. False if the history could not be written.
    @discardableResult
    public func clearCalculations() -> Bool {
        ferrolight_core_clear_calculations(handle)
    }

    /// The Tip after the last one shown, in the core's fixed order, wrapping
    /// round and leaving out any about something switched off in Settings.
    /// Which was last lasts only until the core is freed. Quick; reads no file.
    /// Nil only if the core failed.
    public func nextTip() -> Tip? {
        var read = FerrolightTip()
        guard ferrolight_core_next_tip(handle, &read), let sign = Tip.Sign(code: read.sign)
        else { return nil }
        return Tip(
            title: Core.string(read.title, read.title_len),
            text: Core.string(read.text, read.text_len), sign: sign)
    }

    static func string(_ pointer: UnsafePointer<UInt8>?, _ length: Int) -> String {
        String(decoding: UnsafeBufferPointer(start: pointer, count: length), as: UTF8.self)
    }

    private static func data(_ pointer: UnsafePointer<UInt8>?, _ length: Int) -> Data {
        guard let pointer, length > 0 else { return Data() }
        return Data(bytes: pointer, count: length)
    }
}

// What is learned from what is chosen: kept by the core, only on this Mac.
extension Core {
    /// Records that `result`, an app, file or folder, was chosen for `query`:
    /// a Pick for the Query, unless it is blank, and a use toward the Item's
    /// Frecency, so the core ranks it higher next time. False for any other
    /// Result, and if what is learned could not be saved, though it is still
    /// used. Writes a small file without waiting for the disk.
    @discardableResult
    public func recordPick(query: String, result: SearchResult) -> Bool {
        guard result.kind.isItem else { return false }
        var query = query
        var locator = result.locator
        return query.withUTF8 { queryBytes in
            locator.withUTF8 { locatorBytes in
                ferrolight_core_record_pick(
                    handle, queryBytes.baseAddress, queryBytes.count, result.kind.code,
                    locatorBytes.baseAddress, locatorBytes.count)
            }
        }
    }

    /// Forgets what put `result`, a forgettable app, file or folder, where it
    /// is among the Results for `query`: for a Query, its Pick for that Query,
    /// so it goes back to where it matches; with nothing typed, everything
    /// learned about it, so it is no longer listed then. False if there was
    /// nothing to forget or it could not be saved.
    @discardableResult
    public func forget(query: String, result: SearchResult) -> Bool {
        guard result.kind.isItem || result.kind == .suggestion else { return false }
        var query = query
        var locator = result.locator
        return query.withUTF8 { queryBytes in
            locator.withUTF8 { locatorBytes in
                ferrolight_core_forget(
                    handle, queryBytes.baseAddress, queryBytes.count, result.kind.code,
                    locatorBytes.baseAddress, locatorBytes.count)
            }
        }
    }

    /// Forgets everything learned from what was chosen, so Results are ranked
    /// as on the first day. False if it could not be saved, though it is
    /// forgotten all the same until the app quits.
    @discardableResult
    public func forgetLearned() -> Bool {
        ferrolight_core_forget_learned(handle)
    }

    /// Forgets every Query in the Query History. False if it could not be saved.
    @discardableResult
    public func clearQueryHistory() -> Bool {
        ferrolight_core_clear_query_history(handle)
    }

    /// Whether recording Queries is paused. Setting it pauses recording, or
    /// takes it up again; Queries recorded before are still suggested.
    public var queryHistoryIsPaused: Bool {
        get { ferrolight_core_query_history_paused(handle) }
        set { ferrolight_core_set_query_history_paused(handle, newValue) }
    }
}

// The clipboard history: kept by the core, encrypted, in a data directory.
extension Core {
    /// Opens the clipboard history kept in the folder at `directory` with the
    /// 32-byte `key`, creating it there if there is none. Reads the history's
    /// list, which for a full one takes well under a second.
    public func openClipboard(directory: String, key: Data) -> ClipboardOpening {
        var directory = directory
        let code = directory.withUTF8 { folder in
            key.withUnsafeBytes { keyBytes in
                ferrolight_core_open_clipboard(
                    handle, folder.baseAddress, folder.count,
                    keyBytes.bindMemory(to: UInt8.self).baseAddress, keyBytes.count)
            }
        }
        switch code {
        case UInt32(FERROLIGHT_OPEN_CLIPBOARD_OPENED): return .opened
        case UInt32(FERROLIGHT_OPEN_CLIPBOARD_WRONG_KEY): return .wrongKey
        case UInt32(FERROLIGHT_OPEN_CLIPBOARD_DAMAGED): return .damaged
        default: return .failed
        }
    }

    /// Closes the clipboard history, as turning it off does; what it holds
    /// stays on disk for when it is opened again.
    public func closeClipboard() {
        ferrolight_core_close_clipboard(handle)
    }

    /// Closes the clipboard history and deletes the one kept in `directory`,
    /// so the next opening there starts an empty one. False if a file could
    /// not be deleted.
    @discardableResult
    public func eraseClipboard(directory: String) -> Bool {
        var directory = directory
        return directory.withUTF8 { folder in
            ferrolight_core_erase_clipboard(handle, folder.baseAddress, folder.count)
        }
    }

    /// Records something copied in the open clipboard history. Writes the
    /// database; call it off the main thread.
    @discardableResult
    public func recordClipboard(_ copied: Copied) -> ClipboardRecording {
        // Every byte the copy holds, one part after another, so all of them
        // stay alive through the single call.
        var bytes: [UInt8] = []
        func append<Bytes: Collection>(_ part: Bytes) -> Range<Int> where Bytes.Element == UInt8 {
            let start = bytes.count
            bytes.append(contentsOf: part)
            return start..<bytes.count
        }
        var contentKind = UInt32(FERROLIGHT_CONTENT_NONE)
        var text = 0..<0
        var html = 0..<0
        var rtf = 0..<0
        var image = 0..<0
        var imageFormat: UInt32 = 0
        var imageWidth: UInt32 = 0
        var imageHeight: UInt32 = 0
        var paths: [Range<Int>] = []
        if let content = copied.content {
            contentKind = content.kind.code
            switch content {
            case .text(let plain):
                text = append(plain.utf8)
            case .richText(let plain, let htmlData, let rtfData):
                text = append(plain.utf8)
                html = append(htmlData ?? Data())
                rtf = append(rtfData ?? Data())
            case .image(let data, let format, let width, let height):
                image = append(data)
                imageFormat = format.code
                imageWidth = UInt32(clamping: width)
                imageHeight = UInt32(clamping: height)
            case .files(let list):
                paths = list.map { append($0.utf8) }
            }
        }
        let appIdentifier = append((copied.sourceApp.identifier ?? "").utf8)
        let appName = append((copied.sourceApp.name ?? "").utf8)
        let copiedAt = Self.milliseconds(copied.copiedAt)

        return bytes.withUnsafeBufferPointer { buffer in
            let base = buffer.baseAddress
            func start(_ range: Range<Int>) -> UnsafePointer<UInt8>? {
                range.isEmpty ? nil : base.map { $0 + range.lowerBound }
            }
            let texts = paths.map { FerrolightText(text: start($0), len: $0.count) }
            return texts.withUnsafeBufferPointer { list in
                var record = FerrolightCopied()
                record.content_kind = contentKind
                record.text = start(text)
                record.text_len = text.count
                record.html = start(html)
                record.html_len = html.count
                record.rtf = start(rtf)
                record.rtf_len = rtf.count
                record.image = start(image)
                record.image_len = image.count
                record.image_format = imageFormat
                record.image_width = imageWidth
                record.image_height = imageHeight
                record.paths = list.isEmpty ? nil : list.baseAddress
                record.path_count = list.count
                record.source_app_id = start(appIdentifier)
                record.source_app_id_len = appIdentifier.count
                record.source_app_name = start(appName)
                record.source_app_name_len = appName.count
                record.copied_at_ms = copiedAt
                record.concealed = copied.isConcealed
                record.transient = copied.isTransient
                var id: Int64 = 0
                let code = ferrolight_core_record_clipboard(handle, &record, &id)
                return ClipboardRecording(code: code, id: id)
            }
        }
    }

    /// Clipboard entry `id`, whole, as it is pasted; nil if the open history no
    /// longer holds it. Decrypts the entry, which for a large image takes a few
    /// milliseconds.
    public func clipboardEntry(_ id: Int64) -> ClipboardEntry? {
        guard let entry = ferrolight_core_clipboard_entry(handle, id) else { return nil }
        defer { ferrolight_clipboard_entry_free(entry) }
        var read = FerrolightCopied()
        guard ferrolight_clipboard_entry_read(entry, &read) else { return nil }
        let content: ClipboardContent
        switch ClipboardContentKind(code: read.content_kind) {
        case .text?:
            content = .text(Self.string(read.text, read.text_len))
        case .richText?:
            let html = Self.data(read.html, read.html_len)
            let rtf = Self.data(read.rtf, read.rtf_len)
            content = .richText(
                plain: Self.string(read.text, read.text_len), html: html.isEmpty ? nil : html,
                rtf: rtf.isEmpty ? nil : rtf)
        case .image?:
            guard let format = ClipboardImageFormat(code: read.image_format) else { return nil }
            content = .image(
                Self.data(read.image, read.image_len), format: format,
                width: Int(read.image_width), height: Int(read.image_height))
        case .files?:
            let texts = UnsafeBufferPointer(start: read.paths, count: read.path_count)
            content = .files(texts.map { Self.string($0.text, $0.len) })
        case nil:
            return nil
        }
        let identifier = Self.string(read.source_app_id, read.source_app_id_len)
        let name = Self.string(read.source_app_name, read.source_app_name_len)
        return ClipboardEntry(
            id: id, content: content,
            sourceApp: ClipboardSourceApp(
                identifier: identifier.isEmpty ? nil : identifier, name: name.isEmpty ? nil : name),
            copiedAt: Self.date(milliseconds: read.copied_at_ms))
    }

    /// Pins or unpins clipboard entry `id`. False if the open history does not
    /// hold it.
    @discardableResult
    public func pinClipboardEntry(_ id: Int64, pinned: Bool) -> Bool {
        ferrolight_core_pin_clipboard_entry(handle, id, pinned)
    }

    /// Deletes clipboard entry `id`. False if the open history did not hold it.
    @discardableResult
    public func deleteClipboardEntry(_ id: Int64) -> Bool {
        ferrolight_core_delete_clipboard_entry(handle, id)
    }

    /// Puts back the clipboard entry deleted last, as it was and where it was, and
    /// returns its id; called again, the one deleted before it. Nil when there is
    /// none to put back or it could not be written.
    @discardableResult
    public func undoDeleteClipboardEntry() -> Int64? {
        let id = ferrolight_core_undo_delete_clipboard_entry(handle)
        return id == 0 ? nil : id
    }

    /// Forgets the clipboard entries deleted, so they can no longer be put back.
    @discardableResult
    public func forgetDeletedClipboardEntries() -> Bool {
        ferrolight_core_forget_deleted_clipboard_entries(handle)
    }

    /// Deletes every clipboard entry that is not pinned.
    @discardableResult
    public func clearClipboard() -> Bool {
        ferrolight_core_clear_clipboard(handle)
    }

    /// Deletes every clipboard entry, pinned or not.
    @discardableResult
    public func clearClipboardEverything() -> Bool {
        ferrolight_core_clear_clipboard_everything(handle)
    }

    /// Pauses or resumes recording; the history remembers it.
    @discardableResult
    public func setClipboardPaused(_ paused: Bool) -> Bool {
        ferrolight_core_set_clipboard_paused(handle, paused)
    }

    /// Whether recording is paused; false while no history is open.
    public var clipboardIsPaused: Bool {
        ferrolight_core_clipboard_paused(handle)
    }

    /// Keeps unpinned clipboard entries for `days` after they were last copied,
    /// forgetting older ones at once. False for zero days.
    @discardableResult
    public func setClipboardRetention(days: Int) -> Bool {
        ferrolight_core_set_clipboard_retention(handle, UInt32(clamping: days))
    }
}
