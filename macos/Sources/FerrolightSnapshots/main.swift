// Renders each screen state of the search window and the alerts to PNG files,
// offscreen, in light and dark appearance, each also with Increase Contrast, so
// they can be looked at without a Mac. Setup, Settings and the update window are
// captured from the screen instead: see WindowSnapshots.swift.
//
// Usage: FerrolightSnapshots <output-directory>

import AppKit
import FerrolightKit
import SwiftUI

let scale: CGFloat = 2

/// The names of the sample apps the screenshots search, given to a real core so
/// every row is a genuine Result in ranked order.
let sampleApps = [
    "Safari", "Safari Technology Preview", "Notes", "Visual Studio Code", "Terminal",
    "System Settings", "Calendar", "Calculator", "Activity Monitor", "App Store", "Preview",
    "Photo Booth", "Font Book", "Mail", "Maps", "Messages", "Music", "Podcasts", "Pages",
    "Microsoft Word", "Microsoft Excel",
    "Microsoft Remote Desktop Connection Assistant for Enterprise Deployments and Shared Workstations",
]

/// The sample files and folders, as paths inside a made-up home folder, with how
/// many days ago each last changed; a path that ends in "/" is a folder. They are
/// written to a temporary folder and indexed by a real core, so their rows are
/// genuine Results too, ranked by the core.
let sampleFiles: [(path: String, daysAgo: Double)] = [
    ("Notes/", 2),
    ("Notes/Groceries.txt", 2),
    ("Documents/Notes.txt", 1),
    ("Documents/Work/Meeting notes.md", 4),
    ("Documents/Work/Offsite 2025/Notes from the offsite.pdf", 9),
    ("Documents/Quotes/Quote 120 + 15% margin.pdf", 5),
    ("Downloads/120 + 15% tip.txt", 6),
    // A name in a language written from the right, which only its own Query finds.
    ("Documents/דוח רבעוני 2025.pdf", 7),
    (
        "Documents/Clients/Northwind Traders/2025/Quarterly Business Reviews/"
            + "Q3 Final Deliverables/Drafts/Northwind Traders quarterly business review"
            + " presentation with appendix, speaker comments and revised forecasts v12 final.pdf",
        3
    ),
]

/// What a screen state searches: the sample apps alone, with no calculation
/// recorded and no clipboard history open; the sample apps and files, with the
/// saved exchange rates and a few recorded calculations; the sample apps with
/// exchange rates of which one is old; the sample apps with a clipboard
/// history holding a copy of each kind, one pinned; or with an empty one; or
/// a copy of each type of thing people copy; or
/// the sample apps and files after a few of them were chosen (see
/// `learnedChoices`), so the core has learned from them; or the sample apps
/// and the Commands the app hands the core; or the sample apps, the Commands and
/// a few files that hold something, with the Preview on; or the sample apps, the
/// Commands and settings pages, some with a Keyword or a hotkey (see `sampleKeys`);
/// or the sample apps and `sampleSnippets`, with the Preview on or off; or the
/// sample apps and `sampleWindows`.
enum Sample {
    case apps
    case files
    case oldRates
    case clipboard
    case emptyClipboard
    case clipboardTypes
    case clipboardPreview
    case learned
    case commands
    case preview
    /// The Preview's sample, after its files were opened with nothing typed.
    case previewOpened
    case keys
    case snippets
    case snippetsPreview
    case windows
    /// The apps, where macOS does not let the windows be read.
    case windowsHidden
}

/// What the Preview is drawn showing: the name of the Result selected first, if
/// not the first one, and what must have been loaded for it.
struct PreviewStep {
    enum Shows { case picture, text, colour, icon, nothing }

    var selecting: String? = nil
    let shows: Shows

    func isMet(by loaded: PreviewLoader.Loaded?) -> Bool {
        // The icon can be shown before a file's details are read.
        if let loaded, [.app, .file, .folder].contains(loaded.result.kind), loaded.details == nil {
            return false
        }
        if let loaded, loaded.result.clipboard != nil, loaded.heading == nil { return false }
        switch (shows, loaded?.content) {
        case (.picture, .picture?), (.text, .text?), (.colour, .colour?),
            (.icon, .icon?), (.nothing, nil): return true
        default: return false
        }
    }
}

/// The list Command-K opens, as a screen state shows it: what can be done with
/// the selected Result, or the apps Open With lists, with the arrow presses
/// made in it.
enum ActionListStep {
    case actions(down: Int)
    case openWith(down: Int)
}

/// The Tip the Preview shows while no Result is selected (ADR 0013): the one
/// with this sign, whether Reduce Motion is on, and where the pointer is over
/// the panel, in its window's coordinates, for Flick's eyes; nil for none.
struct TipStep {
    var sign: Tip.Sign = .slash
    var reducesMotion = false
    var pointer: NSPoint? = nil
}

/// Over the search field, at its left: Flick looks up and to the left.
let pointerOverField = NSPoint(x: 100, y: 392)

/// Where the caret is in the Query field: after the Query, as when it is typed;
/// moved back to a place in it; with a range of it selected; or with its last
/// letter still being composed by an input method.
enum FieldEditing {
    case caretAtEnd
    case caret(at: Int)
    case selected(NSRange)
    case composingLastLetter
}

/// Each screen state, named for its file: a Query typed, the arrow presses after
/// it, what is searched, how many times Return is pressed then (a Command that
/// asks before it runs asks after one press; it is never run here), whether
/// Command is held, so the rows show their shortcuts, the list Command-K
/// opens, if it is open, where the caret is in the field, and what the Preview
/// shows, if it is on.
struct SnapshotState {
    let name: String
    let query: String
    let downPresses: Int
    let sample: Sample
    let returnPresses: Int
    let holdsCommand: Bool
    let actionList: ActionListStep?
    let editing: FieldEditing
    let preview: PreviewStep?
    let tip: TipStep
    /// What opening or running the Result says went wrong; nil when it works.
    let failure: ActionFailure?
    /// Whether the selected clipboard entry is deleted, which the field then offers to undo.
    let deletes: Bool
    /// The hotkey of an Item pressed in any app, once what is typed is; nil for none.
    let hotkey: String?

    init(
        _ name: String, _ query: String, _ downPresses: Int, _ sample: Sample,
        returnPresses: Int = 0, holdsCommand: Bool = false, actionList: ActionListStep? = nil,
        editing: FieldEditing = .caretAtEnd, preview: PreviewStep? = nil, tip: TipStep = TipStep(),
        failure: ActionFailure? = nil, deletes: Bool = false, hotkey: String? = nil
    ) {
        self.hotkey = hotkey
        self.deletes = deletes
        self.failure = failure
        self.tip = tip
        self.name = name
        self.query = query
        self.downPresses = downPresses
        self.sample = sample
        self.returnPresses = returnPresses
        self.holdsCommand = holdsCommand
        self.actionList = actionList
        self.editing = editing
        self.preview = preview
    }
}

let states: [SnapshotState] = [
    SnapshotState("empty-query", "", 0, .apps),
    SnapshotState("query-saf", "saf", 0, .apps),
    SnapshotState("query-saf-second-selected", "saf", 1, .apps),
    // A Scope says when it finds nothing; without one, the web is offered.
    SnapshotState("no-matches", "/app zqxw", 0, .apps),
    SnapshotState("long-name", "micro", 0, .apps),
    SnapshotState("many-results", "a", 0, .apps),
    SnapshotState("files-query-notes", "notes", 0, .files),
    SnapshotState("files-query-notes-file-selected", "notes", 2, .files),
    // The drop on the last of the five rows; the list shown afresh starts at
    // its top, so the last row of a longer list would be out of view.
    SnapshotState("files-query-notes-last-selected", "notes", 4, .files),
    SnapshotState("files-long-name", "quarterly", 0, .files),
    // A name written from the right reads that way, in a row laid out from the left.
    SnapshotState("files-rtl-name", "דוח", 0, .files),
    // An answer that fits is drawn in the field, with any files below it.
    SnapshotState("answer-percentage", "120 + 15%", 0, .files),
    SnapshotState("answer-percentage-file-selected", "120 + 15%", 1, .files),
    SnapshotState("answer-time-zone", "3pm PST in Kathmandu", 0, .files),
    SnapshotState("answer-currency", "100 usd to eur", 0, .files),
    SnapshotState("answer-currency-npr", "100 usd to npr", 0, .files),
    SnapshotState("answer-currency-name", "100 usd to nrs", 0, .files),
    // At most two decimal places.
    SnapshotState("answer-third", "1/3", 0, .files),
    SnapshotState("answer-temperature", "100 f to c", 0, .files),
    // An answer that does not fit, or warns of an old rate, stays a row.
    SnapshotState("answer-long", "5 kilometres per hour to metres per second", 0, .files),
    SnapshotState("answer-currency-old-rate", "100 usd to npr", 0, .oldRates),
    // The calculation history, and what "=" says while it is empty.
    SnapshotState("answer-recall", "=", 0, .files),
    SnapshotState("answer-recall-empty", "=", 0, .apps),
    // The clipboard history through its Scope: an entry of each kind, the
    // pinned one first, as "Show clipboard history" types it; the image
    // selected; filtered by a word after the Scope's first letter; and what it
    // says while it is off and while it is empty.
    SnapshotState("clipboard", "/clipboard ", 0, .clipboard),
    SnapshotState("clipboard-image-selected", "/clipboard ", 2, .clipboard),
    SnapshotState("clipboard-filtered", "/c invoice", 0, .clipboard),
    // One of each type of thing people copy, each with its own icon: the
    // newest, then the files alone.
    SnapshotState("clipboard-types", "/clipboard ", 0, .clipboardTypes),
    SnapshotState("clipboard-types-files", "/clipboard finder", 0, .clipboardTypes),
    // An entry deleted, then the only one the words find: the field says how to undo it.
    SnapshotState("clipboard-deleted", "/clipboard ", 1, .clipboard, deletes: true),
    SnapshotState("clipboard-deleted-nothing-left", "/c ssh", 0, .clipboard, deletes: true),
    SnapshotState("clipboard-off", "/clipboard ", 0, .apps),
    SnapshotState("clipboard-empty", "/clipboard ", 0, .emptyClipboard),
    // After a few choices: with nothing typed, what was opened most, none of
    // it selected, then the first selected by the down arrow, saying how to
    // forget it; a file chosen for "notes" first for it, above the app named
    // Notes, saying the same; and a row nothing learned put there, selected,
    // without it.
    SnapshotState("learned-nothing-typed", "", 0, .learned),
    SnapshotState("learned-nothing-typed-first-selected", "", 1, .learned),
    SnapshotState("learned-picked", "notes", 0, .learned),
    SnapshotState("learned-unpicked-selected", "notes", 1, .learned),
    // Every Scope for "/" alone; the Scopes "/f" could mean; a past Query
    // ("saf") right after the first Result; and the settings pages a Scope lists.
    SnapshotState("suggestions-every-scope", "/", 0, .learned),
    SnapshotState("suggestions-scopes", "/f", 0, .learned),
    SnapshotState("suggestions-past-query", "sa", 0, .learned),
    SnapshotState("settings-pages", "/settings ", 0, .learned),
    // A Scope entered is an icon before the field: with words after it, its
    // name at the right, and with nothing, the field saying what it searches.
    SnapshotState("scope-chip", "/file notes", 0, .learned),
    SnapshotState("scope-chip-nothing-after", "/settings ", 0, .learned),
    // The letters of a Scope's name offer it first and stay in the field: with
    // nothing else that fits, it is selected; over an app that fits, the app
    // is, and the Scope still says Tab enters it; and after "/", as before.
    SnapshotState("scope-offered", "clip", 0, .learned),
    SnapshotState("scope-offered-over-results", "app", 0, .learned),
    SnapshotState("scope-offered-with-slash", "/ap", 0, .learned),
    // Terminal was chosen for "term", so "ter" is completed in grey, after the
    // caret only: not with the caret moved back, with text selected, or while
    // an input method is still composing the last letter.
    SnapshotState("completion", "ter", 0, .learned),
    SnapshotState("completion-caret-moved-back", "ter", 0, .learned, editing: .caret(at: 1)),
    SnapshotState(
        "completion-text-selected", "ter", 0, .learned,
        editing: .selected(NSRange(location: 0, length: 3))),
    SnapshotState("completion-composing", "ter", 0, .learned, editing: .composingLastLetter),
    // Commands, each with its symbol: one found by the start of its name, one
    // by a later word; and Restart after Return, asking before it runs.
    SnapshotState("commands-lock", "lock", 0, .commands),
    SnapshotState("commands-dark-mode", "dark", 0, .commands),
    SnapshotState("commands-restart-asking", "restart", 0, .commands, returnPresses: 1),
    // What failed, on the row that failed: a file that is gone; a Command macOS
    // did not let Ferrolight perform; and an answer drawn in the field, which has
    // no row.
    SnapshotState(
        "failed-open", "notes", 2, .files, returnPresses: 1,
        failure: ActionFailure(
            what: "Couldn't open Meeting notes.md", why: "It was moved or deleted")),
    SnapshotState(
        "failed-command", "empty trash", 0, .commands, returnPresses: 2,
        failure: ActionFailure.of(.emptyTrash, said: "(-1743)")),
    SnapshotState(
        "failed-copy", "120 + 15%", 0, .files, returnPresses: 1,
        failure: ActionFailure(
            what: "Couldn't copy 138", why: "The clipboard did not take it. Try again")),
    SnapshotState(
        "failed-quicklink", "g rust tauri", 0, .apps, returnPresses: 1,
        failure: ActionFailure(
            what: "Couldn't open Google", why: "No app on this Mac opens https: addresses")),
    // A typo the core corrected: the Results of "safari" under the line naming
    // it, the field keeping "safrai"; and the second Result selected, the line
    // never.
    SnapshotState("correction", "safrai", 0, .apps),
    SnapshotState("correction-second-selected", "safrai", 1, .apps),
    // A Query that finds nothing on this device: the offer to search the web.
    SnapshotState("web-search", "rust tauri", 0, .apps),
    SnapshotState(
        "web-search-long", "how to undo a git rebase after pushing to a shared branch", 0,
        .apps),
    // Quicklinks: one with the words after its Keyword, its site under it; one
    // found by its name, waiting for its words; and their Scope.
    SnapshotState("quicklink", "g rust tauri", 0, .apps),
    SnapshotState("quicklink-waiting", "goo", 0, .apps),
    SnapshotState("scope-quicklinks", "/ql ", 0, .apps),
    // Snippets (ADR 0021): one found by its Keyword; their Scope, and with none
    // yet; what can be done with one; one that pastes what was copied, with no
    // text on the clipboard; and the last from its hotkey.
    SnapshotState("snippet", "addr", 0, .snippets),
    SnapshotState("scope-snippets", "/snippet ", 0, .snippets),
    SnapshotState("scope-snippets-none", "/snippet ", 0, .apps),
    SnapshotState("actions-snippet", "addr", 0, .snippets, actionList: .actions(down: 1)),
    SnapshotState("failed-snippet", "quote", 0, .snippets, returnPresses: 1),
    SnapshotState("hotkey-snippet-failed", "", 0, .snippets, hotkey: "Option+Shift+Q"),
    // Open windows (ADR 0022): two among the apps; their Scope, and with none open;
    // asking to read them; what can be done with one; and one closed since.
    SnapshotState("windows-in-search", "not", 0, .windows),
    SnapshotState("scope-windows", "/window ", 0, .windows),
    SnapshotState("scope-windows-none", "/window ", 0, .apps),
    SnapshotState("scope-windows-asks", "/window ", 0, .windowsHidden),
    SnapshotState("actions-window", "/window ", 0, .windows, actionList: .actions(down: 1)),
    SnapshotState("failed-window", "/window ", 1, .windows, returnPresses: 1),
    SnapshotState("actions-save-as-snippet", "/clipboard ", 0, .clipboard, actionList: .actions(down: 3)),
    // Command held: the first nine rows show Command-1 to Command-9, Commands
    // among the apps; and the rows under an answer drawn in the field.
    SnapshotState("row-shortcuts", "s", 0, .commands, holdsCommand: true),
    SnapshotState("row-shortcuts-second-selected", "s", 1, .commands, holdsCommand: true),
    SnapshotState("row-shortcuts-under-answer", "120 + 15%", 0, .files, holdsCommand: true),
    // Command-K: what can be done with an app, a file, a clipboard entry of
    // formatted text and a Command; then the apps Open With lists for the file.
    SnapshotState("actions-app", "saf", 0, .apps, actionList: .actions(down: 0)),
    SnapshotState("actions-file", "notes", 2, .files, actionList: .actions(down: 0)),
    SnapshotState("actions-file-reveal-selected", "notes", 2, .files, actionList: .actions(down: 1)),
    SnapshotState("actions-open-with", "notes", 2, .files, actionList: .openWith(down: 1)),
    SnapshotState(
        "actions-clipboard-rich-text", "/clipboard ", 3, .clipboard, actionList: .actions(down: 0)),
    SnapshotState("actions-command", "restart", 0, .commands, actionList: .actions(down: 0)),
    SnapshotState("actions-settings-page", "sound", 0, .keys, actionList: .actions(down: 1)),
    SnapshotState("actions-quicklink", "g rust tauri", 0, .apps, actionList: .actions(down: 0)),
    // Keywords and hotkeys (ADR 0020): an app found by its Keyword; rows of each
    // Kind that say theirs; an Item that is gone; and a Command that asks first.
    SnapshotState("keyword", "vs", 0, .keys),
    SnapshotState("keyword-rows", "s", 0, .keys),
    SnapshotState("hotkey-not-found", "", 0, .keys, hotkey: "Option+Shift+P"),
    SnapshotState("hotkey-command-asking", "", 0, .keys, hotkey: "Option+Shift+R"),
    // The Preview: Quick Look's picture of an image, the first lines of a text,
    // a folder's icon, the icon of a file not downloaded, and a Command's
    // symbol; the list Command-K opens beside it, and Open With's; under a
    // Correction, both still as tall as eight rows; and with no Result listed as
    // a row, only the wider field.
    SnapshotState(
        "preview-picture", "trip", 0, .preview,
        preview: PreviewStep(selecting: "Trip photo.png", shows: .picture)),
    SnapshotState(
        "preview-text", "trip", 0, .preview,
        preview: PreviewStep(selecting: "Trip plan.md", shows: .text)),
    SnapshotState(
        "preview-code", "trip", 0, .preview,
        preview: PreviewStep(selecting: "Trip map.py", shows: .text)),
    SnapshotState(
        "preview-folder", "trip", 0, .preview,
        preview: PreviewStep(selecting: "Trip", shows: .icon)),
    SnapshotState(
        "preview-not-downloaded", "trip", 0, .preview,
        preview: PreviewStep(selecting: "Trip video.mov", shows: .icon)),
    // What was copied (ADR 0016).
    SnapshotState(
        "preview-copied-text", "/clipboard ", 0, .clipboardPreview,
        preview: PreviewStep(selecting: "Notes for Thursday", shows: .text)),
    SnapshotState(
        "preview-copied-link", "/clipboard ", 0, .clipboardPreview,
        preview: PreviewStep(selecting: "https://", shows: .text)),
    SnapshotState(
        "preview-copied-code", "/clipboard ", 0, .clipboardPreview,
        preview: PreviewStep(selecting: "let total", shows: .text)),
    SnapshotState(
        "preview-copied-color", "/clipboard ", 0, .clipboardPreview,
        preview: PreviewStep(selecting: "#F5A524", shows: .colour)),
    SnapshotState(
        "preview-copied-color-actions", "/clipboard ", 0, .clipboardPreview,
        actionList: .actions(down: 2), preview: PreviewStep(selecting: "#F5A524", shows: .colour)),
    SnapshotState(
        "preview-copied-image", "/clipboard ", 0, .clipboardPreview,
        preview: PreviewStep(selecting: "Image", shows: .picture)),
    SnapshotState(
        "preview-copied-file", "/clipboard ", 0, .clipboardPreview,
        preview: PreviewStep(selecting: "Trip photo.png", shows: .picture)),
    SnapshotState(
        "preview-copied-file-gone", "/clipboard ", 0, .clipboardPreview,
        preview: PreviewStep(selecting: "Invoice 2304.pdf", shows: .icon)),
    SnapshotState(
        "preview-copied-files", "/clipboard ", 0, .clipboardPreview,
        preview: PreviewStep(selecting: "Notes.md", shows: .text)),
    SnapshotState("preview-command", "restart", 0, .preview, preview: PreviewStep(shows: .icon)),
    SnapshotState(
        "preview-quicklink", "maps coffee near Durbar Marg, Kathmandu", 0, .preview,
        preview: PreviewStep(shows: .icon)),
    SnapshotState(
        "preview-snippet", "meeting", 0, .snippetsPreview, preview: PreviewStep(shows: .text)),
    SnapshotState(
        "preview-actions", "trip", 0, .preview, actionList: .actions(down: 5),
        preview: PreviewStep(selecting: "Trip photo.png", shows: .picture)),
    SnapshotState(
        "preview-open-with", "trip", 0, .preview, actionList: .openWith(down: 0),
        preview: PreviewStep(selecting: "Trip plan.md", shows: .text)),
    SnapshotState("preview-correction", "safrai", 0, .preview, preview: PreviewStep(shows: .icon)),
    SnapshotState("preview-bare-field", "", 0, .preview, preview: PreviewStep(shows: .nothing)),
    // With nothing typed, what was opened before, none of it selected: the
    // Preview shows a Tip (ADR 0013), Flick looking ahead with the pointer
    // elsewhere; then with the pointer over the search field, which Flick
    // looks at; the same under Reduce Motion, which keeps Flick's eyes ahead;
    // and Flick asleep for the Commands Tip, beaming with the star, and
    // holding the clock and the Keyword of a Quicklink.
    SnapshotState(
        "preview-nothing-typed", "", 0, .previewOpened, preview: PreviewStep(shows: .nothing)),
    SnapshotState(
        "tip-watching", "", 0, .previewOpened, preview: PreviewStep(shows: .nothing),
        tip: TipStep(pointer: pointerOverField)),
    SnapshotState(
        "tip-reduce-motion", "", 0, .previewOpened, preview: PreviewStep(shows: .nothing),
        tip: TipStep(reducesMotion: true, pointer: pointerOverField)),
    SnapshotState(
        "tip-asleep", "", 0, .previewOpened, preview: PreviewStep(shows: .nothing),
        tip: TipStep(sign: .none)),
    SnapshotState(
        "tip-beaming", "", 0, .previewOpened, preview: PreviewStep(shows: .nothing),
        tip: TipStep(sign: .star)),
    SnapshotState(
        "tip-clock", "", 0, .previewOpened, preview: PreviewStep(shows: .nothing),
        tip: TipStep(sign: .clock)),
    SnapshotState(
        "tip-keyword", "", 0, .previewOpened, preview: PreviewStep(shows: .nothing),
        tip: TipStep(sign: .keyword)),
    SnapshotState(
        "tip-hotkey", "", 0, .previewOpened, preview: PreviewStep(shows: .nothing),
        tip: TipStep(sign: .hotkey)),
    SnapshotState(
        "tip-snippet", "", 0, .previewOpened, preview: PreviewStep(shows: .nothing),
        tip: TipStep(sign: .snippet)),
    SnapshotState(
        "tip-window", "", 0, .previewOpened, preview: PreviewStep(shows: .nothing),
        tip: TipStep(sign: .window)),
    SnapshotState(
        "preview-answer-in-field", "120 + 15%", 0, .preview, preview: PreviewStep(shows: .nothing)),
    SnapshotState(
        "preview-no-matches", "/app zqxw", 0, .preview, preview: PreviewStep(shows: .nothing)),
]

/// The text the Preview shows: prose on long lines, a list and a table.
let samplePlan = """
    # Trip plan

    Two weeks in the hills, first by bus and then on foot. Book the guest house in \
    Bandipur early, as it fills up before the festival.

    ## Packing

    - Rain jacket
    - Headlamp and spare batteries
    - नक्सा (map)

    | Day | Where    | Km |
    | --- | -------- | -- |
    | 1   | Bandipur |  0 |
    | 2   | Ramkot   | 11 |
    | 3   | Bandipur | 11 |

    ## Money

    Cash for the first three days, since the nearest machine is in Dumre.

    """ + String(repeating: "More notes below what fits.\n", count: 40)

/// The code the Preview shows in its colours, one of each part it draws.
let sampleCode = """
    \"\"\"Draws the days of a trip on a map.\"\"\"
    import csv

    # Kilometres walked in an hour, uphill.
    PACE = 3.5

    def hours(days, rest=2):
        total = 0
        for day in days:
            if day["km"] is None:
                continue  # a day by bus
            total += int(day["km"]) / PACE + rest
        return round(total, 1)

    with open('plan.csv') as file:
        print("Hours:", hours(csv.DictReader(file)))

    """ + String(repeating: "# More notes below what fits.\n", count: 40)

/// A core holding the sample apps, the Commands and, indexed from `home`, a
/// folder and four files that hold something.
@MainActor
func previewCore(home: String) throws -> Core {
    let files = FileManager.default
    try files.createDirectory(atPath: home + "/Trip", withIntermediateDirectories: true)
    let contents = [
        "Trip photo.png": try sampleImage(), "Trip plan.md": Data(samplePlan.utf8),
        "Trip video.mov": Data(), "Trip map.py": Data(sampleCode.utf8),
    ]
    for (name, data) in contents {
        try data.write(to: URL(fileURLWithPath: home + "/" + name))
    }
    for name in contents.keys + ["Trip"] {
        try files.setAttributes(
            [.modificationDate: Date().addingTimeInterval(-3 * 86_400)],
            ofItemAtPath: home + "/" + name)
    }
    let core = try commandsCore()
    guard core.indexFolder(home, dataDirectory: nil) == .started else {
        throw SnapshotError.render("indexing the Preview's files did not start")
    }
    let deadline = Date().addingTimeInterval(30)
    while core.indexStatus().state != .watching {
        guard Date() < deadline else {
            throw SnapshotError.render("the Preview's files were not indexed after 30 s")
        }
        Thread.sleep(forTimeInterval: 0.05)
    }
    core.setShowsPreview(true)
    return core
}

/// The Preview's sample, indexed from `home`, after two of its files were
/// opened with nothing typed, so they are listed with nothing typed.
@MainActor
func previewOpenedCore(home: String) throws -> Core {
    let core = try previewCore(home: home)
    for name in ["Trip plan.md", "Trip photo.png"] {
        guard let item = core.search(name, limit: 50).first(where: { $0.name == name }),
            core.recordPick(query: "", result: item)
        else { throw SnapshotError.render("could not open \(name) with nothing typed") }
    }
    return core
}

/// What is read for the Preview: the real file, but for the video, which stands
/// in for one not downloaded, as only a cloud folder can make such a file.
@Sendable func readForPreview(_ path: String) -> PreviewLoader.Read {
    let read = PreviewLoader.readFromDisk(path)
    guard path.hasSuffix(".mov") else { return read }
    return PreviewLoader.Read(
        preview: Core.Preview(shows: .icon, size: 184_300_000, modified: read.preview.modified),
        type: read.type)
}

/// Waits until `loader` has loaded what `step` says the Preview shows.
@MainActor
func waitForPreview(_ loader: PreviewLoader, _ step: PreviewStep) throws {
    loader.begin()
    let deadline = Date().addingTimeInterval(10)
    while !step.isMet(by: loader.loaded) {
        guard Date() < deadline else {
            throw SnapshotError.render(
                "the Preview should show \(step.shows): \(String(describing: loader.loaded))")
        }
        RunLoop.main.run(until: Date().addingTimeInterval(0.02))
    }
}

/// The apps Open With lists for every sample file and folder, the first the
/// default; their icons are the placeholder's.
let sampleOpenWithApps = [
    OpenWithApp(name: "TextEdit", path: "/System/Applications/TextEdit.app", isDefault: true),
    OpenWithApp(name: "Preview", path: "/System/Applications/Preview.app", isDefault: false),
    OpenWithApp(
        name: "Visual Studio Code", path: "/Applications/Visual Studio Code.app", isDefault: false),
]

/// The settings pages the learned sample is given, as System Settings lists them.
let sampleSettingsPages = ["Displays", "Sound", "Wi-Fi", "Desktop & Dock"]

/// What is chosen before the learned screen states are drawn, in order: the
/// Query typed, and the name of the Result chosen with Return; an empty Query
/// opens the Item by that name with nothing typed.
let learnedChoices: [(query: String, name: String)] = [
    ("saf", "Safari"),
    ("saf", "Safari"),
    ("saf", "Safari"),
    ("term", "Terminal"),
    ("term", "Terminal"),
    ("notes", "Meeting notes.md"),
    ("", "Notes.txt"),
]

/// The key the sample clipboard histories are opened with.
let sampleClipboardKey = Data(repeating: 7, count: 32)

/// A made-up photo of 1200 by 800 pixels, a sunset over hills, as copied from
/// Preview; its thumbnail is drawn from these bytes like any copied image's.
func sampleImage() throws -> Data {
    let width = 1200
    let height = 800
    guard
        let bitmap = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: width, pixelsHigh: height, bitsPerSample: 8,
            samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
            bytesPerRow: 0, bitsPerPixel: 0),
        let context = NSGraphicsContext(bitmapImageRep: bitmap)
    else { throw SnapshotError.render("could not draw the sample image") }
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = context
    NSGradient(
        starting: NSColor(srgbRed: 0.99, green: 0.66, blue: 0.30, alpha: 1),
        ending: NSColor(srgbRed: 0.80, green: 0.25, blue: 0.47, alpha: 1)
    )?.draw(in: NSRect(x: 0, y: 0, width: width, height: height), angle: 90)
    NSColor(srgbRed: 1, green: 0.94, blue: 0.62, alpha: 1).setFill()
    NSBezierPath(ovalIn: NSRect(x: 720, y: 380, width: 260, height: 260)).fill()
    NSColor(srgbRed: 0.24, green: 0.20, blue: 0.42, alpha: 1).setFill()
    let hills = NSBezierPath()
    hills.move(to: .zero)
    hills.line(to: NSPoint(x: 0, y: 330))
    hills.curve(
        to: NSPoint(x: 1200, y: 280), controlPoint1: NSPoint(x: 420, y: 560),
        controlPoint2: NSPoint(x: 780, y: 60))
    hills.line(to: NSPoint(x: 1200, y: 0))
    hills.close()
    hills.fill()
    NSGraphicsContext.restoreGraphicsState()
    guard let png = bitmap.representation(using: .png, properties: [:]) else {
        throw SnapshotError.render("could not encode the sample image")
    }
    return png
}

/// A core holding the sample apps, with a clipboard history opened in `data`.
@MainActor
func emptyClipboardCore(data: String) throws -> Core {
    let core = try appsCore()
    guard core.openClipboard(directory: data, key: sampleClipboardKey) == .opened else {
        throw SnapshotError.render("the clipboard history did not open in \(data)")
    }
    return core
}

/// A core holding the sample apps, with a clipboard history in `data` holding a
/// copy of each kind, copied minutes to a day before now, the invoice pinned.
@MainActor
func clipboardCore(data: String) throws -> Core {
    let core = try emptyClipboardCore(data: data)
    let now = Date()
    func record(_ content: ClipboardContent, from app: String, _ identifier: String,
        minutesAgo: Double) throws -> Int64
    {
        let recorded = core.recordClipboard(
            Copied(
                content: content,
                sourceApp: ClipboardSourceApp(identifier: identifier, name: app),
                copiedAt: now.addingTimeInterval(-minutesAgo * 60)))
        guard case .added(let id) = recorded else {
            throw SnapshotError.render("the sample \(content.kind) was not kept: \(recorded)")
        }
        return id
    }
    _ = try record(
        .text("ssh deploy@build-server.local"), from: "Terminal", "com.apple.Terminal",
        minutesAgo: 26 * 60)
    let invoice = try record(
        .text("Invoice 2291 for March: 1,240.00 EUR due 15 April"), from: "Mail",
        "com.apple.mail", minutesAgo: 3 * 60)
    _ = try record(
        .richText(
            plain: "Quarterly review: revenue up 12%, two designers hired, launch moved to May",
            html: Data("<p><b>Quarterly review:</b> revenue up 12%</p>".utf8), rtf: nil),
        from: "Pages", "com.apple.iWork.Pages", minutesAgo: 40)
    _ = try record(
        .image(try sampleImage(), format: .png, width: 1200, height: 800), from: "Preview",
        "com.apple.Preview", minutesAgo: 12)
    _ = try record(
        .files(["/Users/ana/Documents/Invoice 2304.pdf", "/Users/ana/Documents/Receipts"]),
        from: "Finder", "com.apple.finder", minutesAgo: 2)
    guard core.pinClipboardEntry(invoice, pinned: true) else {
        throw SnapshotError.render("the sample invoice could not be pinned")
    }
    return core
}

/// A core whose clipboard history in `data` holds one of each type of thing
/// people copy, copied a minute apart, the text first. The image file and the
/// folder are real, and the app is one every Mac has.
@MainActor
func clipboardTypesCore(data: String) throws -> Core {
    let core = try emptyClipboardCore(data: data)
    let photo = data + "/Trip photo.png"
    let receipts = data + "/Receipts"
    try FileManager.default.createDirectory(
        atPath: receipts, withIntermediateDirectories: true)
    try sampleImage().write(to: URL(fileURLWithPath: photo))
    let copies: [(ClipboardContent, String)] = [
        (.files(["/a/Notes.md", "/a/Trip.mp4"]), "Finder"),
        (.files(["/a/Makefile"]), "Finder"),
        (.files([receipts]), "Finder"),
        (.files(["/a/Fonts.zip"]), "Finder"),
        (.files(["/a/Invoice 2304.pdf"]), "Finder"),
        (.files(["/a/Interview.m4a"]), "Finder"),
        (.text("ana@example.com"), "Mail"),
        (.files(["/System/Applications/Calculator.app"]), "Finder"),
        (.files([photo]), "Finder"),
        (.files(["/a/Designing a Dashboard.mp4"]), "Finder"),
        (.text("let total = items.map(\\.price).reduce(0, +)"), "Xcode"),
        (.text("#F5A524"), "Figma"),
        (.text("https://example.com/images/header.jpg"), "Safari"),
        (.text("Release is right. Now undoing the temporary build"), "Notes"),
    ]
    try record(copies, in: core)
    return core
}

/// Has `core` keep each of `copies`, copied a minute apart, the last the latest.
@MainActor
func record(_ copies: [(ClipboardContent, String)], in core: Core) throws {
    for (index, (content, app)) in copies.enumerated() {
        let recorded = core.recordClipboard(
            Copied(
                content: content, sourceApp: ClipboardSourceApp(name: app),
                copiedAt: Date().addingTimeInterval(Double(index - copies.count) * 60)))
        guard case .added = recorded else {
            throw SnapshotError.render("a sample \(content.kind) was not kept: \(recorded)")
        }
    }
}

/// The text copied in the Preview's screenshots: more than it has room for.
let copiedNote = """
    Notes for Thursday: the launch moves to the 14th so the release notes can be read by everyone first.

    What is left:
    • Record the two short clips for the website
    • Ask Ana to check the Spanish translation
    • Confirm the room for the demo, and that the projector takes USB-C

    Budget stays as agreed in October. If the venue asks for a deposit before Monday, send it to me and I will pay it the same day.

    After the launch we take a week with no new work, only answers to what people write in. The list of what comes next is in the shared folder; add to it, and we choose from it together on the 28th.

    For the demo itself: open with the search, then the clipboard, then the answers. Keep each under a minute and leave the last five for questions.

    Ana has the guest list. Two people cannot come and would like the recording, so please check that it is running before we start, and send it round the same evening.
    """

/// A core with the Preview on whose clipboard history in `data` holds one of
/// each thing the Preview shows its own way.
@MainActor
func clipboardPreviewCore(data: String) throws -> Core {
    let core = try emptyClipboardCore(data: data)
    let photo = data + "/Trip photo.png"
    try sampleImage().write(to: URL(fileURLWithPath: photo))
    let sum = """
        let total = items
            .map(\\.price)
            .reduce(0, +)

        // Nothing is sent below ten.
        guard total >= 10 else { return nil }
        print("Total: \\(total)")

        /* What each one is called,
           and its colour. */
        for item in items where item.isNew {
            show(item.name, in: 0xF5A524)
        }
        """
    try record(
        [
            (.files(["/a/Notes.md", "/a/Trip.mp4", "/a/Receipts"]), "Finder"),
            (.files(["/a/Invoice 2304.pdf"]), "Finder"), (.files([photo]), "Finder"),
            (.text(sum), "Xcode"), (.text("https://example.com/images/header.jpg"), "Safari"),
            (.image(try sampleImage(), format: .png, width: 1200, height: 800), "Preview"),
            (.text("#F5A524"), "Figma"), (.text(copiedNote), "Notes"),
        ], in: core)
    core.setShowsPreview(true)
    return core
}

/// A response from the exchange-rate source with the Nepalese rupee's rate
/// dated more than a week before the US dollar's, so converting between them
/// warns that a rate is old.
let oldExchangeRates = Data(
    #"""
    [{"date":"2026-12-03","base":"EUR","quote":"USD","rate":1.0885},
    {"date":"2026-11-25","base":"EUR","quote":"NPR","rate":160.0}]
    """#.utf8)

/// The calculations recorded before the screenshots, oldest first, as if their
/// answers had been copied with Return, so "=" recalls them newest first.
let recordedCalculations = ["120 + 15%", "15% of 80", "100 usd to eur"]

/// A response saved from the exchange-rate source on 3 December 2026, every
/// currency's rate against the euro: the fixture the core's own tests use, read
/// from this checkout.
func sampleExchangeRates() throws -> Data {
    let fixture = URL(fileURLWithPath: #filePath)
        .deletingLastPathComponent()  // FerrolightSnapshots
        .deletingLastPathComponent()  // Sources
        .deletingLastPathComponent()  // macos
        .deletingLastPathComponent()  // the repository
        .appendingPathComponent("crates/ferrolight-answers/tests/fixtures")
        .appendingPathComponent("frankfurter-eur-2026-12-03.json")
    return try Data(contentsOf: fixture)
}

/// A core holding the sample apps.
@MainActor
func appsCore() throws -> Core {
    guard let core = Core() else { throw SnapshotError.render("could not create the core") }
    core.replaceItems(
        kind: .app,
        items: sampleApps.map { Item(name: $0, locator: "/Applications/\($0).app") })
    return core
}

/// A core holding the sample apps and the Commands, as the app hands them over.
@MainActor
func commandsCore() throws -> Core {
    let core = try appsCore()
    guard core.replaceItems(kind: .command, items: SystemCommand.items) else {
        throw SnapshotError.render("the core refused the Commands")
    }
    return core
}

/// The Items the samples give a Keyword, a hotkey or both; Photoshop is not on
/// this Mac.
let sampleKeys = [
    ItemKeys(
        kind: .app, name: "Visual Studio Code",
        locator: "/Applications/Visual Studio Code.app", keyword: "vs", hotkey: ""),
    ItemKeys(
        kind: .app, name: "Safari", locator: "/Applications/Safari.app", keyword: "",
        hotkey: "Option+Command+S"),
    ItemKeys(
        kind: .command, name: "Sleep", locator: "sleep", keyword: "zz", hotkey: "Control+Option+Z"),
    ItemKeys(
        kind: .settingsPage, name: "Sound", locator: "x-apple.systempreferences:Sound",
        keyword: "snd", hotkey: ""),
    ItemKeys(
        kind: .app, name: "Photoshop", locator: "/Applications/Photoshop.app", keyword: "ps",
        hotkey: "Option+Shift+P"),
    ItemKeys(
        kind: .command, name: "Restart", locator: "restart", keyword: "", hotkey: "Option+Shift+R"),
]

/// Gives `core`, whose settings are kept already, the sample apps, the Commands,
/// a settings page and `sampleKeys`.
@MainActor
func giveSampleKeys(to core: Core) throws {
    core.replaceItems(
        kind: .settingsPage,
        items: [Item(name: "Sound", locator: "x-apple.systempreferences:Sound")])
    for item in sampleKeys where core.changeItem(item) != .saved {
        throw SnapshotError.render("the core refused the keys of \(item.name)")
    }
}

/// A core holding the sample apps and the Commands, with `sampleKeys` in its
/// settings, kept in `data`.
@MainActor
func keysCore(data: String) throws -> Core {
    let core = try commandsCore()
    guard core.setDataDirectory(data) else {
        throw SnapshotError.render("the core refused the data directory \(data)")
    }
    try giveSampleKeys(to: core)
    return core
}

/// The open windows the samples have, front to back: the person is in the first.
let sampleWindows: [OpenWindow] = {
    let windows: [(String, String, OpenWindow.Place)] = [
        ("Inbox – 3 unread", "Mail", .here),
        ("Notes from the offsite - Microsoft Word", "Microsoft Word", .here),
        ("Flights to Kathmandu - Safari", "Safari", .here),
        ("Budget 2027.xlsx - Microsoft Excel", "Microsoft Excel", .minimized),
        ("main.rs — ferrolight", "Visual Studio Code", .onAnotherDesktop),
        ("", "Calculator", .here),
        (
            "Northwind Traders quarterly business review with appendix and speaker comments - final",
            "Preview", .onAnotherDesktop
        ),
    ]
    return windows.enumerated().map { index, window in
        OpenWindow(
            id: UInt64(index + 1), title: window.0, appName: window.1,
            appPath: "/Applications/\(window.1).app", place: window.2)
    }
}()

/// The Snippets the samples have: a text of two lines with a Keyword and a
/// hotkey, one filled in with the date and what was copied, and a long one.
let sampleSnippets = [
    Snippet(
        name: "Address", text: "12 Example Street\nKathmandu 44600\nNepal", keyword: "addr",
        hotkey: "Option+Shift+A"),
    Snippet(
        name: "Meeting notes",
        text: """
            Meeting on {date} at {time}

            Who was there:

            What we decided:

            What was copied before it: {clipboard}
            """, keyword: "mn"),
    Snippet(name: "Quote what I copied", text: "> {clipboard}", hotkey: "Option+Shift+Q"),
    Snippet(
        name: "Thanks for your patience",
        text:
            "Thank you for your patience. We found the cause and the fix is on its way to you, which should take no more than a day.",
        keyword: "ty"),
]

/// Gives `core`, whose settings are kept already, `sampleSnippets`.
@MainActor
func giveSampleSnippets(to core: Core) throws {
    for snippet in sampleSnippets where core.changeSnippet(named: nil, to: snippet) != .saved {
        throw SnapshotError.render("the core refused the Snippet \(snippet.name)")
    }
}

/// A core holding the sample apps, with `sampleSnippets` in its settings, kept in
/// `data`.
@MainActor
func snippetsCore(data: String) throws -> Core {
    let core = try appsCore()
    guard core.setDataDirectory(data) else {
        throw SnapshotError.render("the core refused the data directory \(data)")
    }
    try giveSampleSnippets(to: core)
    return core
}

/// Writes the sample files into `home`, the made-up home folder, and returns a
/// core holding the sample apps and indexing that folder, once its index is
/// watching, with the saved exchange rates and a few recorded calculations kept
/// in `data`.
@MainActor
func filesCore(home: String, data: String) throws -> Core {
    let files = FileManager.default
    for (path, _) in sampleFiles {
        let full = home + "/" + path
        if path.hasSuffix("/") {
            try files.createDirectory(atPath: full, withIntermediateDirectories: true)
        } else {
            try files.createDirectory(
                atPath: (full as NSString).deletingLastPathComponent,
                withIntermediateDirectories: true)
            guard files.createFile(atPath: full, contents: Data()) else {
                throw SnapshotError.render("could not create \(full)")
            }
        }
    }
    // Dated once everything exists: adding an entry to a folder changes its date.
    for (path, daysAgo) in sampleFiles {
        try files.setAttributes(
            [.modificationDate: Date().addingTimeInterval(-daysAgo * 86_400)],
            ofItemAtPath: home + "/" + path)
    }
    let core = try appsCore()
    let started = core.indexFolder(home, dataDirectory: nil)
    guard started == .started else {
        throw SnapshotError.render("indexing the sample files did not start: \(started)")
    }
    let deadline = Date().addingTimeInterval(30)
    while core.indexStatus().state != .watching {
        guard Date() < deadline else {
            throw SnapshotError.render("the sample files were not indexed after 30 s")
        }
        Thread.sleep(forTimeInterval: 0.05)
    }
    guard core.setDataDirectory(data) else {
        throw SnapshotError.render("the core refused the data directory \(data)")
    }
    let rates = try sampleExchangeRates()
    guard core.acceptExchangeRates(rates) else {
        throw SnapshotError.render("the core refused the saved exchange rates")
    }
    let recorder = SearchModel(core: core, open: { _ in }, copy: { _ in })
    for query in recordedCalculations {
        recorder.query = query
        guard recorder.selectedResult?.kind == .answer else {
            throw SnapshotError.render("\(query) has no answer to record")
        }
        recorder.openSelection()
    }
    return core
}

/// The sample apps and files, indexed from `home`, after `learnedChoices`
/// were made through the search model as the app makes them.
@MainActor
func learnedCore(home: String, data: String) throws -> Core {
    let core = try filesCore(home: home, data: data)
    core.replaceItems(
        kind: .settingsPage,
        items: sampleSettingsPages.map {
            Item(name: $0, locator: "x-apple.systempreferences:\($0)")
        })
    for (query, name) in learnedChoices {
        if query.isEmpty {
            guard let item = core.search(name, limit: 50).first(where: { $0.name == name }),
                core.recordPick(query: "", result: item)
            else { throw SnapshotError.render("could not open \(name) with nothing typed") }
            continue
        }
        let chooser = SearchModel(core: core, open: { _ in }, copy: { _ in })
        chooser.query = query
        guard let index = chooser.results.firstIndex(where: { $0.name == name }) else {
            throw SnapshotError.render("\(query) does not find \(name)")
        }
        chooser.select(at: index)
        chooser.openSelection()
    }
    return core
}

/// A core holding the sample apps, with exchange rates of which one is old,
/// kept in `data`.
@MainActor
func oldRatesCore(data: String) throws -> Core {
    let core = try appsCore()
    guard core.setDataDirectory(data) else {
        throw SnapshotError.render("the core refused the data directory \(data)")
    }
    guard core.acceptExchangeRates(oldExchangeRates) else {
        throw SnapshotError.render("the core refused the old exchange rates")
    }
    return core
}

/// The cores the screen states search, one for each sample.
struct SampleCores {
    let apps: Core
    let files: Core
    let oldRates: Core
    let clipboard: Core
    let emptyClipboard: Core
    let clipboardTypes: Core
    let clipboardPreview: Core
    let learned: Core
    let commands: Core
    let preview: Core
    let previewOpened: Core
    let keys: Core
    let snippets: Core
    let snippetsPreview: Core
    let windows: Core
    let windowsHidden: Core

    func core(for sample: Sample) -> Core {
        switch sample {
        case .apps: return apps
        case .files: return files
        case .oldRates: return oldRates
        case .clipboard: return clipboard
        case .emptyClipboard: return emptyClipboard
        case .clipboardTypes: return clipboardTypes
        case .clipboardPreview: return clipboardPreview
        case .learned: return learned
        case .commands: return commands
        case .preview: return preview
        case .previewOpened: return previewOpened
        case .keys: return keys
        case .snippets: return snippets
        case .snippetsPreview: return snippetsPreview
        case .windows: return windows
        case .windowsHidden: return windowsHidden
        }
    }
}

@MainActor
func model(for state: SnapshotState, cores: SampleCores) throws -> SearchModel {
    var made: SearchModel?
    let mayFail = { if let failure = state.failure { made?.fail(failure) } }
    let model = SearchModel(
        core: cores.core(for: state.sample), open: { _ in mayFail() }, copy: { _ in mayFail() },
        run: { _ in mayFail() },
        appsToOpen: { _ in sampleOpenWithApps })
    made = model
    // On the screen, as the app has it, so that a Tip shows where one would.
    model.reducesMotion = { state.tip.reducesMotion }
    model.panelShowing()
    model.query = state.query
    for _ in 0..<state.downPresses { model.selectNext() }
    if let name = state.preview?.selecting {
        // A copied text's row is named by its first words.
        guard
            let index = model.results.firstIndex(where: { $0.name == name })
                ?? model.results.firstIndex(where: { $0.name.hasPrefix(name) })
        else {
            throw SnapshotError.render("\(state.query) does not find \(name)")
        }
        model.select(at: index)
    }
    for _ in 0..<state.returnPresses { model.openSelection() }
    if let hotkey = state.hotkey {
        guard let result = cores.core(for: state.sample).pressed(hotkey) else {
            throw SnapshotError.render("nothing has the hotkey \(hotkey)")
        }
        model.press(result)
    }
    if state.deletes, !model.deleteSelection() || model.deletedToUndo == 0 {
        throw SnapshotError.render("no clipboard entry was deleted")
    }
    // The core gives the Tips in turn; the timer's tick goes on to the one wanted.
    for _ in 0..<Tip.Sign.allCases.count where model.tip != nil && model.tip?.tip.sign != state.tip.sign {
        model.showNextTip()
    }
    if model.tip != nil, model.tip?.tip.sign != state.tip.sign {
        throw SnapshotError.render("the core gave no Tip with the sign \(state.tip.sign)")
    }
    model.showsRowShortcuts = state.holdsCommand
    switch state.actionList {
    case .actions(let down)?:
        model.toggleActions()
        for _ in 0..<down { model.selectNext() }
    case .openWith(let down)?:
        model.perform(.openWith)
        for _ in 0..<down { model.selectNext() }
    case nil:
        break
    }
    return model
}

/// Each appearance a screen is drawn in: light and dark, each also with
/// Increase Contrast, under which Heat gives way to the system accent.
let appearances: [(name: String, appearance: NSAppearance.Name, increasesContrast: Bool)] = [
    ("light", .aqua, false),
    ("dark", .darkAqua, false),
    ("light-contrast", .aqua, true),
    ("dark-contrast", .darkAqua, true),
]

enum SnapshotError: Error, CustomStringConvertible {
    case usage
    case render(String)

    var description: String {
        switch self {
        case .usage:
            return "usage: FerrolightSnapshots <output-directory>\n"
                + "       FerrolightSnapshots --brand <Ferrolight.app> <output-directory> <light|dark>\n"
                + "       FerrolightSnapshots --glass <output-directory>\n"
                + "       FerrolightSnapshots --windows <output-directory>"
        case .render(let message): return message
        }
    }
}

/// Draws `view` through AppKit, hosted in a window that is never shown, at `scale`.
///
/// Going through NSHostingView, as the app does, rather than SwiftUI's ImageRenderer
/// means controls backed by AppKit, such as an editable text field, are drawn too.
@MainActor
func render<Content: View>(
    _ view: Content, appearance: NSAppearance.Name, editsQuery: Bool = true,
    editing: FieldEditing = .caretAtEnd
) throws -> NSBitmapImageRep {
    guard let nsAppearance = NSAppearance(named: appearance) else {
        throw SnapshotError.render("no appearance named \(appearance.rawValue)")
    }
    let hosting = NSHostingView(rootView: view)
    hosting.appearance = nsAppearance
    let size = hosting.fittingSize
    guard size.width > 0, size.height > 0 else {
        throw SnapshotError.render("view has no size")
    }
    hosting.frame = NSRect(origin: .zero, size: size)

    // An offscreen window gives the view an appearance and a backing to lay out in;
    // it is never ordered onto the screen.
    let window = NSWindow(
        contentRect: hosting.frame, styleMask: [.borderless], backing: .buffered, defer: false)
    window.appearance = nsAppearance
    window.isOpaque = false
    window.backgroundColor = .clear
    window.contentView = hosting
    hosting.layoutSubtreeIfNeeded()
    // Let SwiftUI finish its first update before drawing.
    RunLoop.main.run(until: Date().addingTimeInterval(0.2))
    if editsQuery { editQuery(in: hosting, window: window, editing: editing) }
    RunLoop.main.run(until: Date().addingTimeInterval(0.05))
    hosting.layoutSubtreeIfNeeded()

    guard
        let bitmap = NSBitmapImageRep(
            bitmapDataPlanes: nil,
            pixelsWide: Int(size.width * scale),
            pixelsHigh: Int(size.height * scale),
            bitsPerSample: 8,
            samplesPerPixel: 4,
            hasAlpha: true,
            isPlanar: false,
            colorSpaceName: .deviceRGB,
            bytesPerRow: 0,
            bitsPerPixel: 0)
    else {
        throw SnapshotError.render("could not allocate a bitmap")
    }
    bitmap.size = size
    nsAppearance.performAsCurrentDrawingAppearance {
        hosting.cacheDisplay(in: hosting.bounds, to: bitmap)
    }
    try checkNotBlank(bitmap)
    return bitmap
}

/// Makes the Query field the window's first responder with the caret after the
/// Query, or as `editing` says, as in the app, where the field is being edited
/// whenever the panel is open: the field editor then draws the Query, and the
/// field draws an answer after it from where the field editor put the Query.
/// The window is never key, so no caret is drawn.
@MainActor
func editQuery(in view: NSView, window: NSWindow, editing: FieldEditing = .caretAtEnd) {
    guard let field = queryField(in: view), window.makeFirstResponder(field),
        let editor = field.currentEditor() as? NSTextView
    else {
        print("note: the Query field could not be edited; it is drawn by its cell")
        return
    }
    let length = (editor.string as NSString).length
    switch editing {
    case .caretAtEnd:
        editor.setSelectedRange(NSRange(location: length, length: 0))
    case .caret(let location):
        editor.setSelectedRange(NSRange(location: location, length: 0))
    case .selected(let range):
        editor.setSelectedRange(range)
    case .composingLastLetter:
        // The last letter is typed again as marked text, as an input method
        // shows it while composing, with the caret after it.
        let last = (editor.string as NSString).substring(from: length - 1)
        editor.setMarkedText(
            last, selectedRange: NSRange(location: (last as NSString).length, length: 0),
            replacementRange: NSRange(location: length - 1, length: 1))
    }
    field.needsDisplay = true
}

@MainActor
func queryField(in view: NSView) -> QueryTextField? {
    if let field = view as? QueryTextField { return field }
    for subview in view.subviews {
        if let field = queryField(in: subview) { return field }
    }
    return nil
}

/// Fails if the inside of the image holds only a few colours, which means no text
/// was drawn. The edges are left out, because rounded corners alone add colours.
func checkNotBlank(_ bitmap: NSBitmapImageRep) throws {
    var colours = Set<UInt32>()
    let inset = Int(24 * scale)
    guard bitmap.pixelsWide > 2 * inset, bitmap.pixelsHigh > 2 * inset else {
        throw SnapshotError.render("rendered image is too small")
    }
    for y in inset..<(bitmap.pixelsHigh - inset) {
        for x in inset..<(bitmap.pixelsWide - inset) {
            var pixel = [Int](repeating: 0, count: 4)
            bitmap.getPixel(&pixel, atX: x, y: y)
            let packed = pixel.reduce(UInt32(0)) { ($0 << 8) | UInt32($1 & 0xff) }
            colours.insert(packed)
            if colours.count > 16 { return }
        }
    }
    throw SnapshotError.render("rendered image is blank (\(colours.count) colours)")
}

@MainActor
func run() throws {
    let arguments = CommandLine.arguments
    if arguments.count == 5, arguments[1] == "--brand", ["light", "dark"].contains(arguments[4]) {
        let directory = URL(fileURLWithPath: arguments[3], isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        NSApplication.shared.setActivationPolicy(.prohibited)
        let failures = renderBrand(
            app: URL(fileURLWithPath: arguments[2]), to: directory, iconAppearance: arguments[4])
        if failures > 0 { throw SnapshotError.render("\(failures) brand screenshots failed") }
        return
    }
    if arguments.count == 3, arguments[1] == "--glass" {
        let directory = URL(fileURLWithPath: arguments[2], isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let failures = renderOnGlass(to: directory)
        if failures > 0 { throw SnapshotError.render("\(failures) glass screenshots failed") }
        return
    }
    if arguments.count == 3, arguments[1] == "--windows" {
        let directory = URL(fileURLWithPath: arguments[2], isDirectory: true)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let failures = renderWindows(to: directory)
        if failures > 0 { throw SnapshotError.render("\(failures) window screenshots failed") }
        return
    }
    guard arguments.count == 2 else { throw SnapshotError.usage }
    let directory = URL(fileURLWithPath: arguments[1], isDirectory: true)
    try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)

    let app = NSApplication.shared
    app.setActivationPolicy(.prohibited)

    let scratch = FileManager.default.temporaryDirectory.appendingPathComponent(
        "ferrolight-snapshots-\(UUID().uuidString)", isDirectory: true)
    defer { try? FileManager.default.removeItem(at: scratch) }
    let home = scratch.appendingPathComponent("home", isDirectory: true).path
    let data = scratch.appendingPathComponent("data", isDirectory: true).path
    let oldRatesData = scratch.appendingPathComponent("data-old-rates", isDirectory: true).path
    let clipboardData = scratch.appendingPathComponent("data-clipboard", isDirectory: true).path
    let emptyClipboardData = scratch.appendingPathComponent(
        "data-clipboard-empty", isDirectory: true
    ).path
    // The learned sample has a home folder of its own, written as `~` in its
    // rows as the files sample's is in theirs.
    let learnedHome = scratch.appendingPathComponent("learned/home", isDirectory: true).path
    let learnedData = scratch.appendingPathComponent("learned/data", isDirectory: true).path
    let previewHome = scratch.appendingPathComponent("preview/home", isDirectory: true).path
    let previewOpenedHome = scratch.appendingPathComponent(
        "preview-opened/home", isDirectory: true
    ).path
    let cores = try SampleCores(
        apps: appsCore(), files: filesCore(home: home, data: data),
        oldRates: oldRatesCore(data: oldRatesData), clipboard: clipboardCore(data: clipboardData),
        emptyClipboard: emptyClipboardCore(data: emptyClipboardData),
        clipboardTypes: clipboardTypesCore(
            data: scratch.appendingPathComponent("data-clipboard-types", isDirectory: true).path),
        clipboardPreview: clipboardPreviewCore(
            data: scratch.appendingPathComponent("data-clipboard-preview", isDirectory: true).path),
        learned: learnedCore(home: learnedHome, data: learnedData), commands: commandsCore(),
        preview: previewCore(home: previewHome),
        previewOpened: previewOpenedCore(home: previewOpenedHome),
        keys: keysCore(data: scratch.appendingPathComponent("data-keys", isDirectory: true).path),
        snippets: snippetsCore(
            data: scratch.appendingPathComponent("data-snippets", isDirectory: true).path),
        snippetsPreview: snippetsCore(
            data: scratch.appendingPathComponent("data-snippets-preview", isDirectory: true).path),
        windows: appsCore(), windowsHidden: appsCore())
    cores.windows.setWindows(sampleWindows, current: sampleWindows[0].id)
    cores.windowsHidden.hideWindows()
    cores.snippetsPreview.setShowsPreview(true)

    // The stand-in for clear glass is of a Mac that lets the wallpaper
    // through, whatever the runner's own Reduce Transparency says.
    Legibility.reducesTransparency = { false }
    var failures = 0
    for state in states {
        for appearance in appearances {
            Heat.increasesContrast = { appearance.increasesContrast }
            let file = directory.appendingPathComponent(
                "search-\(state.name)-\(appearance.name).png")
            do {
                // Placeholder icons, but a copied image's real thumbnail.
                let icons = IconProvider.placeholder(
                    clipboardEntries: cores.core(for: state.sample))
                let model = try model(for: state, cores: cores)
                let preview = PreviewLoader(model: model, read: readForPreview)
                if let step = state.preview { try waitForPreview(preview, step) }
                let homes: [Sample: String] = [
                    .learned: learnedHome, .preview: previewHome, .previewOpened: previewOpenedHome,
                ]
                let pointer = PanelPointer()
                pointer.location = state.tip.pointer
                let view = SearchView(
                    model: model, icons: icons, home: homes[state.sample] ?? home,
                    preview: preview, pointer: pointer)
                // Its timer stops once it is drawn, and what it deleted is put back for the next.
                defer {
                    model.undoDelete()
                    model.panelHidden()
                }
                // Drawn offscreen, glass hides what it holds, so the window
                // background stands in for the panel's glass.
                let bitmap = try render(
                    view.background(
                        RoundedRectangle(cornerRadius: SearchView.cornerRadius, style: .continuous)
                            .fill(Color(nsColor: .windowBackgroundColor))),
                    appearance: appearance.appearance, editing: state.editing)
                guard let png = bitmap.representation(using: .png, properties: [:]) else {
                    throw SnapshotError.render("could not encode PNG")
                }
                try png.write(to: file)
                print("wrote \(file.path) (\(bitmap.pixelsWide)x\(bitmap.pixelsHigh))")

                // Over clear glass, as a Mac with a GPU draws it over a bright and busy wallpaper.
                guard clearGlassStates.contains(state.name), !appearance.increasesContrast,
                    let nsAppearance = NSAppearance(named: appearance.appearance)
                else { continue }
                let glassFile = directory.appendingPathComponent(
                    "clear-glass-\(state.name)-\(appearance.name).png")
                let onGlass = try render(
                    view.background(ClearGlassStandIn(appearance: nsAppearance)),
                    appearance: appearance.appearance, editing: state.editing)
                guard let glassPNG = onGlass.representation(using: .png, properties: [:]) else {
                    throw SnapshotError.render("could not encode PNG")
                }
                try glassPNG.write(to: glassFile)
                print("wrote \(glassFile.path) (\(onGlass.pixelsWide)x\(onGlass.pixelsHigh))")
            } catch {
                failures += 1
                print("FAILED \(file.lastPathComponent): \(error)")
            }
        }
    }
    // The line that says what was copied, and how to paste when Ferrolight may not.
    for (name, text) in [
        ("answer", CopiedLineText(words: "Copied 138")),
        (
            "paste-it-yourself",
            CopiedLineText(
                words: CopiedLine.pasteItYourself, instruction: CopiedLine.howToAllowPasting)
        ),
    ] {
        for appearance in appearances {
            Heat.increasesContrast = { appearance.increasesContrast }
            let file = directory.appendingPathComponent("copied-\(name)-\(appearance.name).png")
            do {
                let bitmap = try render(
                    text.background(Capsule().fill(Color(nsColor: .windowBackgroundColor)))
                        .padding(24),
                    appearance: appearance.appearance, editsQuery: false)
                guard let png = bitmap.representation(using: .png, properties: [:]) else {
                    throw SnapshotError.render("could not encode PNG")
                }
                try png.write(to: file)
                print("wrote \(file.path) (\(bitmap.pixelsWide)x\(bitmap.pixelsHigh))")
            } catch {
                failures += 1
                print("FAILED \(file.lastPathComponent): \(error)")
            }
        }
    }
    failures += renderLaunchAlerts(to: directory, scratch: scratch)
    if failures > 0 { throw SnapshotError.render("\(failures) snapshots failed") }
}

/// A screen state of the settings window: the settings file it reads, and
/// what is done in the window before it is drawn.
struct SettingsState {
    let name: String
    /// The settings file as a person left it; nil for none, so every default
    /// is written.
    var file: String? = nil
    /// The tabs the state shows on; every tab unless it is one tab's own.
    var pages = SettingsPage.allCases
    /// Whether `sampleKeys` are in the settings.
    var hasKeys = false
    /// Whether `sampleSnippets` are in the settings.
    var hasSnippets = false
    var act: @MainActor (SettingsModel) -> Void = { _ in }
}

/// Where the settings file is shown to be, as on a Mac, rather than the
/// temporary folder the screenshots use.
let shownSettingsPath =
    "/Users/you/Library/Application Support/io.github.dilipbk.ferrolight/settings.toml"

/// An Item with no Keyword or hotkey yet, as the panel hands it to Settings.
let sampleItem = ItemKeys(
    kind: .app, name: "Notes", locator: "/Applications/Notes.app", keyword: "", hotkey: "")

let settingsStates: [SettingsState] = [
    SettingsState(name: "defaults"),
    SettingsState(name: "chosen") { model in
        model.setTheme(.dark)
        model.setStartsAtLogin(true)
        model.addFolder("/Volumes/Archive", to: SettingKey.indexedFolders)
        model.setIndexesBuiltInDrives(false)
        model.addFolder("/Users/you/Library", to: SettingKey.excludedFolders)
        model.addFolder("/Users/you/Projects/app/node_modules", to: SettingKey.excludedFolders)
        model.setKeepsClipboardHistory(true)
        model.setClipboardKeepDays(7)
        model.setClipboardHotKey("Option+Command+V")
        model.setSearchEngine("duckduckgo")
        model.setDownloadsExchangeRates(false)
    },
    SettingsState(name: "recording-hotkey", pages: [.general]) { model in
        model.startRecordingHotKey()
    },
    SettingsState(name: "hotkey-refused", pages: [.general]) { model in
        model.startRecordingHotKey()
        model.recordHotKey(keyCode: 40, modifiers: [])  // K alone
    },
    SettingsState(name: "recording-clipboard-hotkey", pages: [.clipboard]) { model in
        model.startRecordingHotKey(SettingKey.clipboardHotkey)
    },
    SettingsState(name: "clipboard-hotkey-refused", pages: [.clipboard]) { model in
        model.startRecordingHotKey(SettingKey.clipboardHotkey)
        model.recordHotKey(keyCode: 49, modifiers: [.option])  // Option-Space, the hotkey
    },
    SettingsState(name: "windows-hotkey", pages: [.general]) { model in
        model.setShowsWindowsInSearch(false)
        model.setWindowsHotKey("Option+Command+W")
    },
    SettingsState(name: "quicklinks-none", pages: [.web]) { model in
        for link in model.settings.quicklinks { model.removeQuicklink(at: link.address) }
    },
    SettingsState(name: "quicklink-adding", pages: [.web]) { model in
        model.addQuicklink()
    },
    SettingsState(name: "quicklink-changing", pages: [.web]) { model in
        model.editQuicklink(at: "https://github.com/search?q={query}")
    },
    SettingsState(name: "quicklink-refused", pages: [.web]) { model in
        model.addQuicklink()
        model.quicklinkEdit?.link = Quicklink(
            name: "Goodreads", keyword: "g", address: "https://www.goodreads.com/search?q={query}")
        model.saveQuicklink()
    },
    // Items with a Keyword, a hotkey, both, one that is gone, and one whose keys
    // another app has; then one given its first, one whose keys type something,
    // one refused, and one recording its keys.
    SettingsState(name: "items", pages: [.general], hasKeys: true) { model in
        model.hotKeyStatuses = ["Option+Command+S": .takenByAnotherApp]
    },
    SettingsState(name: "item-adding", pages: [.general]) { model in
        model.editItem(sampleItem)
    },
    SettingsState(name: "item-changing", pages: [.general], hasKeys: true) { model in
        model.editItem(sampleKeys[4])
    },
    SettingsState(name: "item-refused", pages: [.general], hasKeys: true) { model in
        model.editItem(sampleItem)
        model.itemEdit?.keyword = "vs"
        model.saveItem()
    },
    SettingsState(name: "item-recording", pages: [.general]) { model in
        model.editItem(sampleItem)
        model.startRecordingHotKey(SettingKey.items)
    },
    SettingsState(name: "quicklink-hotkey", pages: [.web]) { model in
        guard var google = model.settings.quicklinks.first else { return }
        google.hotkey = "Option+G"
        model.editQuicklink(at: google.address)
        model.quicklinkEdit?.link = google
        model.saveQuicklink()
        model.hotKeyStatuses = ["Option+G": .takenByAnotherApp]
    },
    SettingsState(name: "quicklink-hotkey-changing", pages: [.web]) { model in
        guard let google = model.settings.quicklinks.first else { return }
        model.editQuicklink(at: google.address)
        model.quicklinkEdit?.link.hotkey = "Option+G"
    },
    // Snippets: the list, with one whose keys another app has; one being made of
    // a copied text, changed, and refused; and one removed, which Undo puts back.
    SettingsState(name: "snippets", pages: [.clipboard], hasSnippets: true) { model in
        model.hotKeyStatuses = ["Option+Shift+Q": .takenByAnotherApp]
    },
    SettingsState(name: "snippet-adding", pages: [.clipboard]) { model in
        model.addSnippet(text: "Thank you for the quick reply.\n\nKind regards,\nAna")
    },
    SettingsState(name: "snippet-changing", pages: [.clipboard], hasSnippets: true) { model in
        model.editSnippet(named: "Meeting notes")
    },
    SettingsState(name: "snippet-refused", pages: [.clipboard], hasSnippets: true) { model in
        model.addSnippet(text: "Nepal")
        model.snippetEdit?.snippet.name = "address"
        model.saveSnippet()
    },
    SettingsState(name: "snippet-removed", pages: [.clipboard], hasSnippets: true) { model in
        model.removeSnippet(named: "Meeting notes")
    },
    SettingsState(
        name: "problems",
        file: "[general]\ntheme = \"purple\"\n\n[web]\nsearch_engine = \"altavista\"\n"),
    SettingsState(name: "damaged", file: "[general\nhotkey = \"Option+Space\"\n"),
]

/// A settings model over a real core whose settings file is the state's.
@MainActor
func settingsModel(for state: SettingsState, scratch: URL) throws -> SettingsModel {
    let data = scratch.appendingPathComponent(
        "settings-\(state.name)-\(UUID().uuidString)", isDirectory: true)
    try FileManager.default.createDirectory(at: data, withIntermediateDirectories: true)
    if let text = state.file {
        try text.write(
            to: data.appendingPathComponent("settings.toml"), atomically: true, encoding: .utf8)
    }
    let core = try commandsCore()
    guard core.setDataDirectory(data.path) else {
        throw SnapshotError.render("the core refused \(data.path)")
    }
    if state.hasKeys { try giveSampleKeys(to: core) }
    if state.hasSnippets { try giveSampleSnippets(to: core) }
    var store = SettingsModel.Store.core(core)
    let read = store.read
    store.read = {
        read().map { settings in
            var shown = settings
            shown.path = shownSettingsPath
            return shown
        }
    }
    guard let settings = store.read() else {
        throw SnapshotError.render("no settings in \(data.path)")
    }
    return SettingsModel(settings: settings, store: store, home: "/Users/you")
}

/// A screen state of first-run setup: the settings file it starts from, what
/// macOS answers, and what is done before it is drawn.
struct SetupState {
    let name: String
    var file: String? = nil
    /// Whether Spotlight still holds ⌘Space.
    var spotlightOn = true
    /// Each folder's answer by name; a folder not named is still being asked.
    var allowed: [String: Bool] = ["Desktop": true, "Documents": true, "Downloads": true]
    var act: @MainActor (SetupModel) -> Void = { _ in }
}

let setupStates: [SetupState] = [
    SetupState(name: "welcome"),
    SetupState(name: "hotkey") { setup in
        setup.open(.hotkey)
    },
    SetupState(name: "hotkey-other", file: "[general]\nhotkey = \"Control+Option+K\"\n") { setup in
        setup.open(.hotkey)
    },
    SetupState(name: "hotkey-recording") { setup in
        setup.open(.hotkey)
        setup.startRecordingHotKey()
    },
    SetupState(name: "hotkey-taken") { setup in
        setup.open(.hotkey)
        setup.hotKeyApplied(.takenByAnotherApp)
    },
    SetupState(name: "hotkey-command-space") { setup in
        setup.open(.hotkey)
        setup.chooseHotKey(.commandSpace)
        setup.hotKeyApplied(.registered)
    },
    SetupState(name: "spotlight-on") { setup in
        setup.chooseHotKey(.commandSpace)
        setup.open(.spotlight)
    },
    SetupState(name: "spotlight-off", spotlightOn: false) { setup in
        setup.chooseHotKey(.commandSpace)
        setup.open(.spotlight)
    },
    SetupState(name: "files") { setup in
        setup.open(.files)
    },
    SetupState(name: "files-asking", allowed: ["Desktop": true]) { setup in
        setup.open(.files)
        setup.allowAccess()
    },
    SetupState(name: "files-allowed") { setup in
        setup.open(.files)
        setup.allowAccess()
    },
    SetupState(
        name: "files-denied", allowed: ["Desktop": true, "Documents": true, "Downloads": false]
    ) { setup in
        setup.open(.files)
        setup.allowAccess()
    },
    SetupState(name: "clipboard") { setup in
        setup.open(.clipboard)
    },
    SetupState(name: "clipboard-keep") { setup in
        setup.open(.clipboard)
        setup.setKeepsClipboardHistory(true)
        setup.setClipboardKeepDays(7)
    },
    SetupState(name: "clipboard-hotkey-recording") { setup in
        setup.open(.clipboard)
        setup.setKeepsClipboardHistory(true)
        setup.settings.startRecordingHotKey(SettingKey.clipboardHotkey)
    },
    SetupState(name: "clipboard-hotkey") { setup in
        setup.open(.clipboard)
        setup.setKeepsClipboardHistory(true)
        setup.settings.setClipboardHotKey("Option+Command+V")
    },
    SetupState(name: "clipboard-hotkey-taken") { setup in
        setup.open(.clipboard)
        setup.setKeepsClipboardHistory(true)
        setup.settings.setClipboardHotKey("Option+Command+V")
        setup.clipboardHotKeyApplied(.takenByAnotherApp)
    },
    SetupState(name: "start-at-login") { setup in
        setup.open(.startAtLogin)
        setup.setStartsAtLogin(true)
    },
    SetupState(name: "done") { setup in
        setup.open(.done)
    },
    SetupState(name: "done-command-space") { setup in
        setup.chooseHotKey(.commandSpace)
        setup.open(.done)
    },
]

/// A setup model over a real core in a folder of its own, with what the state
/// does done.
@MainActor
func setupModel(for state: SetupState, scratch: URL) throws -> SetupModel {
    let settings = try settingsModel(
        for: SettingsState(name: "setup-\(state.name)", file: state.file),
        scratch: scratch)
    let folders = ["Desktop", "Documents", "Downloads"].map {
        SetupModel.ProtectedFolder(name: $0, path: "/Users/you/\($0)")
    }
    let allowed = state.allowed
    let senses = SetupModel.Senses(
        spotlightHoldsCommandSpace: { state.spotlightOn },
        startIndexing: {},
        checkAccess: { path, done in
            let name = (path as NSString).lastPathComponent
            if let answer = allowed[name] { done(answer) }
        },
        openKeyboardSettings: {}, openPrivacySettings: {}, finish: { true })
    let setup = SetupModel(settings: settings, folders: folders, senses: senses)
    state.act(setup)
    return setup
}

MainActor.assumeIsolated {
    do {
        try run()
    } catch {
        FileHandle.standardError.write(Data("FerrolightSnapshots: \(error)\n".utf8))
        exit(1)
    }
}
