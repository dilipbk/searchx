using System.Runtime.InteropServices.WindowsRuntime;
using Ferrolight.Boundary;
using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Graphics.Imaging;
using Windows.Storage.Streams;
using Windows.UI.ViewManagement;
using CoreLibrary = Ferrolight.Boundary.Core;

namespace Ferrolight.App;

/// <summary>
/// <c>Ferrolight.exe --snapshots folder --theme light|dark</c>: renders each
/// screen state of the panel to a PNG, as the Mac's FerrolightSnapshots does,
/// over a real core filled with sample Items. The pictures use placeholder
/// icons and a solid background, so they are the same on every machine; one
/// more, of the real window as Windows composited it, shows the backdrop and
/// corners, one lists the apps the machine really has, with their own icons, to
/// see the icons drawn; files and folders, from a sample folder the run writes
/// and indexes, are pictured the same way, with placeholder icons and then with
/// the icons Windows has for their types, and the user folder's own folders
/// with theirs; two show the real window over bright and dark stripes, to see
/// its grey text read through the acrylic; the clipboard history is pictured with sample copies in it;
/// five show the notification-area menu, with the hotkey working and taken, the
/// file index being read and the clipboard history off and paused, and one the question its "Forget
/// what Ferrolight learned…" asks first. A picture that comes out blank or too
/// small fails the run.
/// </summary>
internal static partial class Snapshots
{
    /// <summary>Sample apps, with locators as Start's app list gives them (AppUserModelIDs). Only data for the pictures.</summary>
    private static readonly Item[] SampleApps =
    [
        new("Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"),
        new("Calendar", "microsoft.windowscommunicationsapps_8wekyb3d8bbwe!microsoft.windowslive.calendar"),
        new("Camera", "Microsoft.WindowsCamera_8wekyb3d8bbwe!App"),
        new("Clock", "Microsoft.WindowsAlarms_8wekyb3d8bbwe!App"),
        new("File Explorer", "Microsoft.Windows.Explorer"),
        new("Microsoft Edge", "MSEdge"),
        new("Notepad", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"),
        new("Paint", "Microsoft.Paint_8wekyb3d8bbwe!App"),
        new("Photos", "Microsoft.Windows.Photos_8wekyb3d8bbwe!App"),
        new("Snipping Tool", "Microsoft.ScreenSketch_8wekyb3d8bbwe!App"),
        new("Terminal", "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"),
        new("Visual Studio Code", "Microsoft.VisualStudioCode"),
        new("Weather", "Microsoft.BingWeather_8wekyb3d8bbwe!App"),
        new("Windows Media Player Legacy Edition with Visualizations, Plug-ins and Enhancements for Home and Pro", @"{6D809377-6AF0-444B-8957-A3773F02200E}\Windows Media Player\wmplayer.exe"),
    ];

    /// <summary>Each screen state: its name, and how to put the model in it.</summary>
    private static readonly (string Name, Action<SearchModel> Apply)[] States =
    [
        ("empty-query", model => model.Edit("")),
        ("query-cal", model => model.Edit("cal")),
        ("query-cal-second-selected", model => { model.Edit("cal"); model.SelectNext(); }),
        ("no-matches", model => model.Edit("zzqqxx")),
        ("long-name", model => model.Edit("windows media")),
        ("many-results", model => model.Edit("e")),
        ("many-results-ninth-selected", model => { model.Edit("e"); for (var i = 0; i < 8; i++) { model.SelectNext(); } }),
        ("settings-pages", model => model.Edit("bluetooth")),
        ("empty-query-first-selected", model => { model.Edit(""); model.SelectNext(); }),
        ("query-network-picked", model => model.Edit("network")),
        ("query-network-forgotten", model => { model.Edit("network"); model.ForgetSelection(); }),
        ("long-name-picked", model => model.Edit("player")),
        ("files", model => model.Edit("sample")),
        ("files-third-selected", model => { model.Edit("sample"); model.SelectNext(); model.SelectNext(); }),
        // Two files of one name, deep in folders too long for the row: their last folders tell them apart (#77).
        ("files-deep-folders", model => model.Edit("acme contract")),
        // Instant Answers (#53): one that fits is drawn in the field, selected; Down moves into the rows, and Up back to it.
        ("answer-in-field", model => model.Edit("120 + 15%")),
        ("answer-in-field-row-selected", model => { model.Edit("120 + 15%"); model.SelectNext(); }),
        ("answer-in-field-up-returns", model => { model.Edit("120 + 15%"); model.SelectNext(); model.SelectPrevious(); }),
        ("answer-in-field-with-note", model => model.Edit("100 usd in eur")),
        // An answer that fits whose note does not: the answer alone is drawn in the field.
        ("answer-in-field-note-does-not-fit", model => model.Edit("12345678 usd in eur")),
        // Too long for the field, and warning of an old rate: rows, where the whole note is read.
        ("answer-too-long", model => model.Edit("5 kilometres per hour to metres per second")),
        ("answer-old-rate", model => model.Edit("100 usd to npr")),
        // Too long for its row too: cut in its middle, so its ISO code stays in sight.
        ("answer-row-cut-in-its-middle", model => model.Edit("1e90 usd in eur")),
        // The Calculation History: empty, then after two answers were copied with Enter.
        ("calculation-history-empty", model => model.ShowCalculationHistory()),
        ("calculation-history", model =>
        {
            model.Edit("1 + 1");
            model.OpenSelection();
            model.Edit("120 + 15%");
            model.OpenSelection();
            model.ShowCalculationHistory();
        }),
        // Scopes, Completion and Suggestions (#54). Several Scopes fit "/f": each is offered, then the Query is searched.
        ("suggestions-scopes", model => model.Edit("/f")),
        // "/" alone offers every Scope.
        ("suggestions-every-scope", model => model.Edit("/")),
        // The letters of one Scope's name offer it above what is found, and stay in the field; with "/" too.
        ("scope-offered", model => model.Edit("clip")),
        ("scope-offered-with-slash", model => model.Edit("/ap")),
        // Tab enters it: its glyph takes the magnifying glass's place, and its row leaves the list.
        ("scope-entered-with-tab", model => { model.Edit("clip"); model.EnterScope(); }),
        ("scope-left-with-backspace", model => { model.Edit("clip"); model.EnterScope(); model.EditField("inv"); model.RemoveScope(); }),
        // Enter on one enters it too; the field is empty and says what it searches.
        ("scope-chip-from-suggestion", model => { model.Edit("/f"); model.OpenSelection(); }),
        ("scope-chip", model => model.Edit("/file sample")),
        ("scope-chip-nothing-after", model => model.Edit("/settings ")),
        // Backspace at the start: the Scope is left, the words stay.
        ("scope-removed", model => { model.Edit("/file sample"); model.RemoveScope(); }),
        // Shown again within a minute: the whole Query written out, so typing replaces it.
        ("scope-written-out", model =>
        {
            model.Edit("/file sample");
            var hidden = DateTimeOffset.Now;
            model.PanelHidden(hidden);
            model.PanelShowing(hidden + TimeSpan.FromSeconds(5));
        }),
        // A path names no Scope, so it is searched as typed.
        ("path-no-chip", model => model.Edit("/usr/local")),
        // Clipboard history not turned on yet: the Notice says where it is turned on.
        ("scope-clipboard", model => model.Edit("/clipboard ")),
        // Terminal was chosen for "term": "te" offers that past Query, and "ter" is completed in grey.
        ("suggestions-past-query", model => model.Edit("te")),
        ("completion", model => model.Edit("ter")),
        ("completion-accepted", model => { model.Edit("ter"); model.AcceptCompletion(); }),
        ("scope-chip-with-completion", model => model.Edit("/app ter")),
        // The long-named app chosen for "player" would complete "windows m", but its name does not fit after it. "windows" alone offers the open windows.
        ("completion-does-not-fit", model => model.Edit("windows m")),
        // Correction (#141): a typo searched as the spelling the core corrected it to, named above the rows; the field keeps the typo.
        ("correction", model => model.Edit("calcualtor")),
        // Commands (#56), each with its glyph: found by the start of its name and by a later word; Restart and
        // Empty Recycle Bin after Enter, asking before they run.
        ("commands-lock", model => model.Edit("lock")),
        ("commands-dark-mode", model => model.Edit("dark")),
        ("commands-restart-asking", model => { model.Edit("restart"); model.OpenSelection(); }),
        ("commands-empty-recycle-bin-asking", model => { model.Edit("empty recycle"); model.OpenSelection(); }),
        // Ctrl held: the first nine rows show Ctrl+1 to Ctrl+9, Commands among them; and the rows under an answer drawn in the field.
        ("row-shortcuts", model => { model.Edit("s"); model.ShowsRowShortcuts = true; }),
        ("row-shortcuts-second-selected", model => { model.Edit("s"); model.SelectNext(); model.ShowsRowShortcuts = true; }),
        ("row-shortcuts-many", model => { model.Edit("e"); model.ShowsRowShortcuts = true; }),
        ("row-shortcuts-under-answer", model => { model.Edit("120 + 15%"); model.ShowsRowShortcuts = true; }),
        // Ctrl+K: what can be done with a desktop app, a Store app, a file, a program, a Command and the web search;
        // then the apps Open with lists for the file.
        ("actions-app-desktop", model => { model.Edit("visual studio code"); model.ToggleActions(); }),
        ("actions-app-store", model => { model.Edit("calculator"); model.ToggleActions(); }),
        ("actions-file", model => { model.Edit("sample notes"); model.ToggleActions(); }),
        ("actions-file-reveal-selected", model => { model.Edit("sample notes"); model.ToggleActions(); model.SelectNext(); }),
        ("actions-open-with", model => { model.Edit("sample notes"); model.ToggleActions(); model.Perform(ResultAction.OpenWith); }),
        ("actions-program", model => { model.Edit("sample setup"); model.ToggleActions(); }),
        ("actions-command", model => { model.Edit("restart"); model.ToggleActions(); }),
        ("actions-settings-page", model => { model.Edit("sound"); model.ToggleActions(); }),
        ("actions-web-search", model => { model.Edit("rust tauri"); model.ToggleActions(); }),
        // A Query that finds nothing on this PC: the offer to search the web, with the engine chosen in settings.
        ("web-search", model => model.Edit("rust tauri")),
        ("web-search-long", model => model.Edit("how to undo a git rebase after pushing to a shared branch")),
        // Quicklinks (ADR 0019): one with the words after its Keyword, one found by its name and waiting for its words, and their Scope.
        ("quicklink", model => model.Edit("g rust tauri")),
        ("quicklink-waiting", model => model.Edit("goo")),
        ("scope-quicklinks", model => model.Edit("/ql ")),
        ("actions-quicklink", model => { model.Edit("g rust tauri"); model.ToggleActions(); }),
    ];

    /// <summary>The Snippets the pictures have, as on the Mac (ADR 0021): one with a Keyword and a hotkey, one that asks for the clipboard's text, and one of its name alone.</summary>
    internal static readonly Snippet[] SampleSnippets =
    [
        new("Address", "12 Example Street\nKathmandu 44600\nNepal", "addr", "Ctrl+Alt+A"),
        new("Meeting reply", "Hello,\n\nThank you for the meeting on {date}. You wrote:\n\n> {clipboard}\n\nI will answer by tomorrow.", "mr"),
        new("Signature", "Kind regards,\nSample Person"),
    ];

    /// <summary>Adds <see cref="SampleSnippets"/> to <paramref name="core"/>; false if one was refused.</summary>
    private static bool AddSnippets(CoreLibrary core) =>
        SampleSnippets.All(snippet => core.ChangeSnippet(null, snippet) == SetSettingOutcome.Saved);

    /// <summary>The Snippets' screen states, pictured once the sample ones are added; choosing the one that asks finds no text on the clipboard.</summary>
    private static readonly (string Name, Action<SearchModel> Apply)[] SnippetStates =
    [
        ("snippet", model => model.Edit("addr")),
        ("scope-snippets", model => model.Edit("/snippet ")),
        ("actions-snippet", model => { model.Edit("addr"); model.ToggleActions(); }),
        ("failed-snippet", model => { model.Edit("mr"); model.OpenSelection(); }),
    ];

    /// <summary>The open windows the pictures have, front to back, as on the Mac (ADR 0022): the person is in the first.</summary>
    private static readonly OpenWindow[] SampleWindows =
    [
        new(1, "Inbox – 3 unread - Microsoft Edge", "Microsoft Edge", "MSEdge"),
        new(2, "Notes from the offsite - Notepad", "Notepad", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"),
        new(3, "Flights to Kathmandu - Microsoft Edge", "Microsoft Edge", "MSEdge"),
        new(4, "main.rs - ferrolight - Visual Studio Code", "Visual Studio Code", "Microsoft.VisualStudioCode", WindowPlace.OnAnotherDesktop),
        new(5, "Calculator", "Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"),
        new(6, "Northwind Traders quarterly business review with appendix and speaker comments - final", "Photos", "Microsoft.Windows.Photos_8wekyb3d8bbwe!App", WindowPlace.OnAnotherDesktop),
        new(7, "Budget 2027 - Paint", "Paint", "Microsoft.Paint_8wekyb3d8bbwe!App", WindowPlace.Minimized),
    ];

    /// <summary>The open windows' screen states, pictured with <see cref="SampleWindows"/>; nothing brings one to the front in the pictures, as if it was closed.</summary>
    private static readonly (string Name, Action<SearchModel> Apply)[] WindowStates =
    [
        ("windows-in-search", model => model.Edit("not")),
        ("scope-windows", model => model.Edit("/window ")),
        ("actions-window", model => { model.Edit("/window "); model.ToggleActions(); }),
        ("failed-window", model => { model.Edit("/window "); model.SelectNext(); model.OpenSelection(); }),
    ];

    /// <summary>The apps the pictures' Open with lists for every file, the first the default.</summary>
    private static readonly OpenWithApp[] SampleOpenWithApps =
    [
        new("Notepad", @"C:\Windows\System32\notepad.exe", true),
        new("WordPad", @"C:\Program Files\Windows NT\Accessories\wordpad.exe", false),
        new("Visual Studio Code", @"C:\Users\Sample\AppData\Local\Programs\Microsoft VS Code\Code.exe", false),
    ];

    /// <summary>Start's entries for two sample apps: Visual Studio Code, a desktop app, and Calculator, a Store app.</summary>
    private static readonly ShellApp[] SampleEntries =
    [
        new("Visual Studio Code", "Microsoft.VisualStudioCode", @"C:\Users\Sample\AppData\Local\Programs\Microsoft VS Code\Code.exe", null),
        new("Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", null, null),
    ];

    /// <summary>The Items the pictures give a Keyword, a hotkey or both, as on the Mac (ADR 0020); Photoshop is not on this PC.</summary>
    private static readonly ItemKeys[] SampleKeys =
    [
        new(Kind.App, "Visual Studio Code", "Microsoft.VisualStudioCode", "vs", ""),
        new(Kind.App, "Microsoft Edge", "MSEdge", "", "Ctrl+Alt+E"),
        KeysOf(Kind.Command, SystemCommands.Items, "Sleep", "zz", "Ctrl+Alt+Z"),
        KeysOf(Kind.Settings, SettingsPages.Items, "Sound", "snd", ""),
        new(Kind.App, "Photoshop", "Adobe.Photoshop", "ps", "Ctrl+Alt+Q"),
        KeysOf(Kind.Command, SystemCommands.Items, "Restart", "", "Ctrl+Alt+R"),
    ];

    private static ItemKeys KeysOf(Kind kind, IReadOnlyList<Item> items, string name, string keyword, string hotkey) =>
        new(kind, name, items.First(item => item.Name == name).Locator, keyword, hotkey);

    /// <summary>Gives <paramref name="core"/>'s Items <see cref="SampleKeys"/>, or takes them away; false if one was refused.</summary>
    private static bool GiveKeys(CoreLibrary core, bool gives = true) =>
        SampleKeys.All(item => core.ChangeItem(gives ? item : item with { Keyword = "", Hotkey = "" }) == SetSettingOutcome.Saved);

    /// <summary>
    /// The clipboard history's screen states (#55), pictured after the others,
    /// with a history opened in the pictures' data folder and the sample entries
    /// recorded: listed, an image selected, searched, emptied, then paused.
    /// </summary>
    private static readonly (string Name, Action<SearchModel> Apply)[] ClipboardStates =
    [
        ("clipboard", model => model.ShowClipboardHistory()),
        // Pinned first, then the newest: the image is the fourth entry.
        ("clipboard-image-selected", model => { model.ShowClipboardHistory(); for (var i = 0; i < 3; i++) { model.SelectNext(); } }),
        ("clipboard-filtered", model => model.Edit("/clipboard quarterly")),
        ("actions-clipboard-text", model => { model.ShowClipboardHistory(); model.ToggleActions(); }),
        // An entry deleted, then the only one the words find: the field says how to undo it; both are put back.
        ("clipboard-deleted", model => { model.ShowClipboardHistory(); model.SelectNext(); model.DeleteSelection(); }),
        ("clipboard-undone", model => model.UndoDelete()),
        ("clipboard-deleted-nothing-left", model => { model.Edit("/clipboard quarterly"); model.DeleteSelection(); }),
        ("clipboard-undone-nothing-left", model => model.UndoDelete()),
        // Clearing keeps pinned entries: the pinned one, first, is unpinned with Ctrl+P first.
        ("clipboard-empty", model => { model.ShowClipboardHistory(); model.TogglePinSelection(); model.ClearClipboardHistory(); }),
        ("clipboard-paused", model => { model.SetClipboardPaused(true); model.ShowClipboardHistory(); }),
    ];

    /// <summary>What is copied for each type, oldest first; the image file and the folder are made, and the app is one every Windows has.</summary>
    private static readonly (EntryType Type, string Copied, string App)[] EachType =
    [
        (EntryType.File, @"C:\a\Makefile", "File Explorer"),
        (EntryType.Folder, "Receipts", "File Explorer"),
        (EntryType.Archive, @"C:\a\Fonts.zip", "File Explorer"),
        (EntryType.Document, @"C:\a\Invoice 2304.pdf", "File Explorer"),
        (EntryType.Audio, @"C:\a\Interview.m4a", "File Explorer"),
        (EntryType.Email, "ana@example.com", "Outlook"),
        (EntryType.App, @"C:\Windows\explorer.exe", "File Explorer"),
        (EntryType.Image, "Trip photo.png", "File Explorer"),
        (EntryType.Video, @"C:\a\Designing a Dashboard.mp4", "File Explorer"),
        (EntryType.Code, "var total = items.Sum(item => item.Price);", "Visual Studio Code"),
        (EntryType.Colour, "#F5A524", "Figma"),
        (EntryType.Link, "https://example.com/images/header.jpg", "Microsoft Edge"),
        (EntryType.Text, "Release is right. Now undoing the temporary build", "Notepad"),
    ];

    /// <summary>One of each type of thing people copy, each with its own icon: the newest, then the oldest.</summary>
    private static readonly (string Name, Action<SearchModel> Apply)[] ClipboardTypeStates =
    [
        ("clipboard-types", model => model.ShowClipboardHistory()),
        ("clipboard-types-end", model => { model.ShowClipboardHistory(); for (var i = 0; i < EachType.Length - 1; i++) { model.SelectNext(); } }),
    ];

    /// <summary>Records <see cref="EachType"/> in <paramref name="core"/>'s open clipboard history, a minute apart; false if one was not recorded.</summary>
    private static bool RecordEachType(CoreLibrary core, string folder, DateTimeOffset now)
    {
        Directory.CreateDirectory(Path.Combine(folder, "Receipts"));
        File.WriteAllBytes(Path.Combine(folder, "Trip photo.png"), SampleImage()!);
        return EachType.Index().All(copy =>
        {
            var (type, text, app) = copy.Item;
            var at = now.AddMinutes(copy.Index - EachType.Length);
            // Path.Combine leaves a full path as it is.
            var copied = type is EntryType.Text or EntryType.Link or EntryType.Email or EntryType.Colour or EntryType.Code
                ? new Copied(ContentKind.Text) { Text = text, SourceAppName = app, CopiedAt = at }
                : new Copied(ContentKind.Files) { Paths = new[] { Path.Combine(folder, text) }, SourceAppName = app, CopiedAt = at };
            return core.RecordClipboard(copied, out _) == RecordClipboardOutcome.Added;
        });
    }

    /// <summary>The sample image copied, its size in pixels: a gradient drawn here, so it is the same on every machine.</summary>
    private const int SampleImageWidth = 96, SampleImageHeight = 64;

    private static byte[]? SampleImage()
    {
        var bgra = new byte[SampleImageWidth * SampleImageHeight * 4];
        for (var y = 0; y < SampleImageHeight; y++)
        {
            for (var x = 0; x < SampleImageWidth; x++)
            {
                var at = (y * SampleImageWidth + x) * 4;
                bgra[at] = (byte)(255 * y / SampleImageHeight);
                bgra[at + 1] = (byte)(160 + 80 * x / SampleImageWidth);
                bgra[at + 2] = (byte)(255 - 200 * x / SampleImageWidth);
                bgra[at + 3] = 255;
            }
        }
        return ImageCodec.EncodePng(new DecodedImage(SampleImageWidth, SampleImageHeight, bgra));
    }

    /// <summary>
    /// Records the sample entries in <paramref name="core"/>'s open clipboard
    /// history, each copied a while before <paramref name="now"/>, one of each
    /// kind and one pinned; false if one was not recorded.
    /// </summary>
    private static bool RecordSampleCopies(CoreLibrary core, DateTimeOffset now)
    {
        var copies = new (Copied Copied, bool Pinned)[]
        {
            (new Copied(ContentKind.Text) { Text = "https://github.com/dilipbk/searchx", SourceAppName = "Microsoft Edge", CopiedAt = now.AddDays(-3) }, true),
            (new Copied(ContentKind.Files) { Paths = new[] { @"C:\Users\Sample\Documents\Report.docx", @"C:\Users\Sample\Pictures\Holiday.jpg" }, SourceAppName = "File Explorer", CopiedAt = now.AddDays(-1) }, false),
            (new Copied(ContentKind.Image) { Image = SampleImage(), ImageFormat = ImageFormat.Png, ImageWidth = SampleImageWidth, ImageHeight = SampleImageHeight, SourceAppName = "Snipping Tool", CopiedAt = now.AddHours(-2) }, false),
            (new Copied(ContentKind.RichText)
            {
                Text = "Quarterly figures, second draft",
                Html = System.Text.Encoding.UTF8.GetBytes("<b>Quarterly figures</b>, second draft"),
                SourceAppName = "Microsoft Word",
                CopiedAt = now.AddHours(-1),
            }, false),
            (new Copied(ContentKind.Text) { Text = "Meeting moved to 3 pm, room 4B", SourceAppName = "Notepad", CopiedAt = now.AddMinutes(-5) }, false),
        };
        foreach (var (copied, pinned) in copies)
        {
            if (copied.Content == ContentKind.Image && copied.Image is null
                || core.RecordClipboard(copied, out var id) != RecordClipboardOutcome.Added
                || pinned && !core.PinClipboardEntry(id, true))
            {
                return false;
            }
        }
        return true;
    }

    /// <summary>
    /// Whether the first two <paramref name="results"/> offer the Scopes "/f"
    /// fits, Files then Folders; for the pictures' checks and the
    /// self-check. Compared with an array, as WinRT's check of the app compiled
    /// ahead of time asks.
    /// </summary>
    internal static bool OffersFileAndFolderFirst(IReadOnlyList<Result> results) =>
        results.Take(2).Select(r => (r.Name, r.Kind)).SequenceEqual(new[] { ("Files", Kind.Scope), ("Folders", Kind.Scope) });

    /// <summary>
    /// What some screen states must show, checked as they are pictured, so a
    /// picture that no longer shows what its name says fails the run.
    /// </summary>
    private static readonly Dictionary<string, (Func<PanelWindow, SearchModel, bool> Holds, string What)> Expected = new()
    {
        ["empty-query"] = ((panel, model) => panel.ChipText.Length == 0 && panel.PlaceholderShown == SearchField.DefaultPlaceholder
                && model.Results.Count > 0 && model.SelectedIndex is null,
            $"the empty field says \"{SearchField.DefaultPlaceholder}\", with no Scope, over what was opened before, none of it selected"),
        ["empty-query-first-selected"] = ((_, model) => model.SelectedIndex == 0 && model.Selected!.Forgettable,
            "the down arrow selects the first of what was opened before, which can be forgotten"),
        ["answer-in-field-up-returns"] = ((panel, model) => panel.ShowsAnswerInField && model.SelectedIndex == 0,
            "Up from the first row selects the answer drawn in the field again"),
        ["answer-in-field-with-note"] = ((panel, _) => panel.ShowsAnswerInField && panel.AnswerInField.Note.Length > 0,
            "the answer is drawn in the field with its note"),
        ["answer-in-field-note-does-not-fit"] = ((panel, _) => panel.ShowsAnswerInField && panel.AnswerInField.Note.Length == 0,
            "the answer is drawn in the field without its note, which does not fit"),
        ["answer-row-cut-in-its-middle"] = ((panel, model) => !panel.ShowsAnswerInField && model.Selected is { Kind: Kind.Answer }
                && panel.LastAnswerRowName.Contains('…') && panel.LastAnswerRowName.EndsWith(" EUR", StringComparison.Ordinal),
            "the answer too long for its row is cut in its middle, its currency still shown"),
        ["suggestions-scopes"] = ((panel, model) => panel.ChipText.Length == 0 && OffersFileAndFolderFirst(model.Results),
            "the Scopes /f fits, Files and Folders, are offered first, and none is entered"),
        ["scope-offered"] = ((panel, model) => panel.ChipText.Length == 0 && panel.FieldShows == "clip" && panel.CompletionShown == "board"
                && model.Results[0] is { Kind: Kind.Scope, Name: "Clipboard history" } && model.Selected is { Kind: Kind.Settings, Name: "Clipboard" }
                && panel.KeyHintShown == "Tab Search in it" && panel.FieldGlyphShown == ScopeGlyphs.Unknown,
            "\"clip\" stays in the field with \"board\" after it, Clipboard history is offered first with its Tab hint, and the settings page under it is selected"),
        ["scope-offered-with-slash"] = ((panel, model) => panel.ChipText.Length == 0 && panel.FieldShows == "/ap"
                && model.Selected is { Kind: Kind.Scope, Name: "Apps" },
            "\"/ap\" stays in the field, and Apps is offered"),
        ["scope-entered-with-tab"] = ((panel, model) => panel.ChipText == "Clipboard history" && panel.FieldShows.Length == 0
                && panel.FieldGlyphShown == ScopeGlyphs.For("Clipboard history") && panel.PlaceholderShown == "Search clipboard history"
                && panel.FieldNoteShown.Length == 0 && model.Results.All(r => r.Kind != Kind.Scope),
            "Tab empties the field, which says \"Search clipboard history\", draws two pages before it, and takes the row away"),
        ["scope-left-with-backspace"] = ((panel, _) => panel.ChipText.Length == 0 && panel.FieldShows == "clip inv" && panel.FieldGlyphShown == ScopeGlyphs.Unknown,
            "Backspace puts \"clip\" back before \"inv\", and the magnifying glass with it"),
        ["scope-chip-from-suggestion"] = ((panel, _) => panel.ChipText == "Files" && panel.FieldShows.Length == 0 && panel.PlaceholderShown == "Search files",
            "choosing Files enters it, empties the field and says \"Search files\""),
        ["scope-chip"] = ((panel, model) => panel.ChipText == "Files" && panel.FieldShows == "sample" && model.Results.All(r => r.Kind == Kind.File)
                && panel.FieldGlyphShown == ScopeGlyphs.For("Files") && panel.FieldNoteShown == "Files",
            "the Files glyph is drawn before \"sample\" and its name at the field's right, and only files are listed"),
        ["scope-chip-nothing-after"] = ((panel, model) => panel.ChipText == "Settings pages" && panel.FieldShows.Length == 0
                && panel.PlaceholderShown == "Search settings pages" && model.Results.Count > 0,
            "entered, Settings pages lists the settings pages, and the field says \"Search settings pages\""),
        ["scope-removed"] = ((panel, _) => panel.ChipText.Length == 0 && panel.FieldShows == "sample" && panel.PlaceholderShown == SearchField.DefaultPlaceholder,
            "with the Scope left, the field keeps \"sample\""),
        ["scope-written-out"] = ((panel, _) => panel.ChipText.Length == 0 && panel.FieldShows == "/file sample",
            "shown again, the whole Query is written out, with no Scope before it"),
        ["path-no-chip"] = ((panel, _) => panel.ChipText.Length == 0 && panel.FieldShows == "/usr/local",
            "a path enters no Scope and stays in the field as typed"),
        ["scope-clipboard"] = ((panel, model) => panel.ChipText == "Clipboard history"
                && model.Results is [{ Name: "Clipboard history is off", Note: var note }] && note.Contains("notification area", StringComparison.Ordinal),
            "entered, Clipboard history lists the Notice, which names the notification area"),
        ["clipboard"] = ((panel, model) => panel.ChipText == "Clipboard history"
                && model.Results.Select(r => (r.Entry?.Content, r.Entry?.Pinned)).SequenceEqual(new (ContentKind?, bool?)[]
                {
                    (ContentKind.Text, true), (ContentKind.Text, false), (ContentKind.RichText, false), (ContentKind.Image, false), (ContentKind.Files, false),
                })
                && ResultText.Subtitle(model.Results[0]) is string subtitle && subtitle.StartsWith("Pinned · Microsoft Edge · ", StringComparison.Ordinal),
            "the five copies are listed, the pinned one first and said to be pinned, then the newest first"),
        ["clipboard-image-selected"] = ((panel, model) => model.Selected is { Name: "Image 96 × 64", Entry.Content: ContentKind.Image } && panel.ThumbnailsShown == 1,
            "the image copied is selected, named by its size, and drawn as a thumbnail"),
        ["clipboard-types"] = ((panel, model) => model.Results.Select(r => r.Entry?.Type).SequenceEqual(EachType.Reverse().Select(copy => (EntryType?)copy.Type))
                && panel.ThumbnailsShown == 2,
            "each thing copied is listed as what it is, the image file and the app with a picture of their own"),
        ["clipboard-types-end"] = ((_, model) => model.Selected is { Name: "Makefile", Entry.Type: EntryType.File },
            "the last entry is selected"),
        ["clipboard-filtered"] = ((_, model) => model.Results is [{ Name: "Quarterly figures, second draft", Entry.Content: ContentKind.RichText }],
            "\"quarterly\" lists only the rich text copied"),
        ["clipboard-empty"] = ((_, model) => model.Results is [{ Name: "Nothing copied yet", Entry: null }],
            "unpinned and cleared, the history says nothing is copied yet"),
        ["clipboard-paused"] = ((_, model) => model.ClipboardPaused
                && model.Results is [{ Name: "Nothing copied yet", Note: var note }] && note.Contains("paused", StringComparison.Ordinal),
            "paused and empty, the history says how to resume it"),
        ["suggestions-past-query"] = ((_, model) => model.Results.Any(r => r is { Kind: Kind.Suggestion, Name: "term" }),
            "the past Query \"term\" is offered as a Suggestion"),
        ["completion"] = ((panel, _) => panel.FieldShows == "ter" && panel.CompletionShown == "minal" && panel.CompletionPlacedAfterText,
            "\"minal\" is drawn right after \"ter\""),
        ["completion-accepted"] = ((panel, model) => panel.FieldShows == "terminal" && panel.CompletionShown.Length == 0 && model.Selected?.Name == "Terminal",
            "Tab types \"terminal\", and Terminal is first"),
        ["scope-chip-with-completion"] = ((panel, _) => panel.ChipText == "Apps" && panel.FieldShows == "ter" && panel.CompletionShown == "minal" && panel.CompletionPlacedAfterText,
            "within Apps, \"minal\" is drawn right after \"ter\""),
        ["completion-does-not-fit"] = ((panel, model) => model.Completion.Length > 0 && panel.CompletionShown.Length == 0,
            "a Completion too long for the field is not drawn"),
        ["correction"] = ((panel, model) => panel.CorrectionShown == "calculator" && panel.FieldShows == "calcualtor"
                && model.Selected?.Name == "Calculator",
            "\"calcualtor\" shows \"Showing results for calculator\" above Calculator, selected, and the field keeps the typo"),
        ["commands-lock"] = ((_, model) => model.Results.Count > 0 && model.Results[0] is { Name: "Lock", Kind: Kind.Command },
            "the Command Lock is first for \"lock\""),
        ["commands-dark-mode"] = ((_, model) => model.Results.Count > 0 && model.Results[0] is { Name: "Toggle dark mode", Kind: Kind.Command },
            "\"dark\" finds Toggle dark mode by a later word"),
        ["commands-restart-asking"] = ((_, model) => model.Confirming is { Name: "Restart" } && model.Selected is { Name: "Restart" },
            "Enter on Restart asks first, in its row"),
        ["clipboard-deleted"] = ((panel, model) => panel.FieldNoteShown == SearchField.UndoOffer && model.Results.Count == 4 && model.SelectedIndex == 1,
            "a deleted entry leaves the list, and the field says how to undo it"),
        ["clipboard-undone"] = ((panel, model) => panel.FieldNoteShown.Length == 0 && model.Results.Count == 5 && model.SelectedIndex == 1,
            "the entry is back where it was, selected, and the offer is gone"),
        ["clipboard-deleted-nothing-left"] = ((panel, model) => panel.FieldNoteShown == SearchField.UndoOffer && model.Selected?.Entry is null,
            "with no entry left, the field still says how to undo the delete"),
        ["clipboard-undone-nothing-left"] = ((panel, model) => panel.FieldNoteShown == "Clipboard history" && model.Results.Count == 1,
            "the entry is found again, and the field says the Scope's name again"),
        ["failed-open"] = ((panel, model) => model.Failure is not null && panel.KeyHintShown.Length == 0,
            "a file that is gone says so on its row, with no Key Hint"),
        ["failed-command"] = ((_, model) => model.Failure?.What == "Couldn't empty the Recycle Bin",
            "a Command that failed says so on its row"),
        ["failed-copy"] = ((panel, model) => model.Failure?.What == "Couldn't copy 138" && (!panel.ShowsAnswerInField || panel.AnswerInField.Note == "Couldn't copy 138"),
            "an answer that could not be copied says so at the field's right"),
        ["commands-empty-recycle-bin-asking"] = ((_, model) => model.Confirming is { Name: "Empty Recycle Bin" },
            "Enter on Empty Recycle Bin asks first, in its row"),
        ["row-shortcuts"] = ((panel, model) => panel.RowShortcutsShown == Math.Min(RowShortcuts.Count, model.Results.Count)
                && panel.RowShortcutLabels.FirstOrDefault() == "Ctrl+1" && model.Results.Any(r => r.Kind == Kind.Command),
            "the first rows show Ctrl+1 onwards, with Commands among them"),
        ["row-shortcuts-many"] = ((panel, model) => model.Results.Count > RowShortcuts.Count && panel.RowShortcutsShown == RowShortcuts.Count
                && panel.RowShortcutLabels.LastOrDefault() == "Ctrl+9",
            "only the first nine rows show a shortcut, the last Ctrl+9"),
        ["row-shortcuts-under-answer"] = ((panel, model) => panel.ShowsAnswerInField
                && panel.RowShortcutsShown == Math.Min(RowShortcuts.Count, model.Results.Count - 1),
            "the rows under the answer drawn in the field are numbered from Ctrl+1"),
        ["actions-app-desktop"] = ((panel, model) => model.ActionList is { } list && panel.EntriesShown == list.Count
                && list.Actions.SequenceEqual(new[] { ResultAction.Choose, ResultAction.RevealInExplorer, ResultAction.CopyPath, ResultAction.CopyName, ResultAction.RunAsAdministrator, ResultAction.SetKeys, ResultAction.TogglePreview }),
            "a desktop app lists Open, Reveal, Copy path, Copy name, Run as administrator, Set keyword or hotkey and Show Preview"),
        ["actions-app-store"] = ((panel, model) => model.ActionList is { } list && panel.EntriesShown == 4
                && list.Actions.SequenceEqual(new[] { ResultAction.Choose, ResultAction.CopyName, ResultAction.SetKeys, ResultAction.TogglePreview }),
            "a Store app lists Open, Copy name, Set keyword or hotkey and Show Preview only"),
        ["actions-file"] = ((panel, model) => model.ActionList is { } list && panel.EntriesShown == 7
                && list.Actions.SequenceEqual(new[] { ResultAction.Choose, ResultAction.RevealInExplorer, ResultAction.CopyPath, ResultAction.CopyName, ResultAction.OpenWith, ResultAction.SetKeys, ResultAction.TogglePreview }),
            "a text file lists Open, Reveal, Copy path, Copy name, Open with, Set keyword or hotkey and Show Preview, and not Run as administrator"),
        ["actions-file-reveal-selected"] = ((_, model) => model.ActionList is { SelectedIndex: 1 },
            "Down selects Reveal in File Explorer"),
        ["actions-open-with"] = ((panel, model) => model.ActionList is { IsOpenWith: true } && panel.EntriesShown == SampleOpenWithApps.Length,
            "Open with lists the apps, the default first"),
        ["actions-program"] = ((_, model) => model.ActionList is { } list && list.Actions.Contains(ResultAction.RunAsAdministrator),
            "a program lists Run as administrator"),
        ["actions-command"] = ((panel, model) => model.ActionList is { } list && panel.EntriesShown == 2 && list.Actions.SequenceEqual(new[] { ResultAction.Choose, ResultAction.SetKeys }),
            "a Command lists only Run, and Set keyword or hotkey"),
        ["actions-settings-page"] = ((panel, model) => model.ActionList is { Result.Kind: Kind.Settings } list && panel.EntriesShown == 2
                && list.Actions.SequenceEqual(new[] { ResultAction.Choose, ResultAction.SetKeys }),
            "a settings page lists only Open, and Set keyword or hotkey"),
        ["keyword"] = ((_, model) => model.Results.FirstOrDefault() is { Name: "Visual Studio Code" } first && ResultText.Subtitle(first)?.StartsWith("vs \u00B7 ", StringComparison.Ordinal) == true,
            "\"vs\" puts Visual Studio Code first, with its Keyword under its name"),
        ["keyword-rows"] = ((_, model) => model.Results.Any(r => ResultText.Subtitle(r)?.StartsWith("snd \u00B7 ", StringComparison.Ordinal) == true),
            "Sound shows its Keyword under its name"),
        ["hotkey-not-found"] = ((_, model) => model.ShowsAlone && model.Results is [{ Name: "Photoshop was not found" } gone] && ResultText.NamesGoneItem(gone),
            "the hotkey of an app that is gone shows it alone, saying it was not found"),
        ["hotkey-command-asking"] = ((_, model) => model.ShowsAlone && model.Results is [{ Name: "Restart" }] && model.Confirming is { Name: "Restart" },
            "the hotkey of Restart shows it alone, asking first"),
        ["actions-web-search"] = ((panel, model) => model.ActionList is { Result.Kind: Kind.WebSearch } && panel.EntriesShown == 1,
            "the web search lists only Search the web"),
        ["web-search"] = ((_, model) => model.Results is [{ Kind: Kind.WebSearch, Name: "rust tauri", Note: "Google" }],
            "\"rust tauri\" finds nothing here and offers to search Google for it"),
        ["web-search-duckduckgo"] = ((_, model) => model.Results is [{ Kind: Kind.WebSearch, Note: "DuckDuckGo" } row]
                && row.Locator.StartsWith("https://duckduckgo.com/?q=", StringComparison.Ordinal),
            "with DuckDuckGo chosen in the settings, the web search row names it and searches there"),
        ["quicklink"] = ((_, model) => model.Results.FirstOrDefault() is { Kind: Kind.Quicklink, Name: "Google", Words: "rust tauri", Note: "google.com" },
            "\"g rust tauri\" lists Google first, with the words, and its site under them"),
        ["quicklink-waiting"] = ((_, model) => model.Results.Any(r => r is { Kind: Kind.Quicklink, Name: "Google", Fill: "g ", Note: "g \u00B7 google.com" }),
            "\"goo\" lists Google waiting for its words, with its Keyword and site under it"),
        ["actions-quicklink"] = ((panel, model) => model.ActionList is { } list && panel.EntriesShown == 4
                && list.Actions.SequenceEqual(new[] { ResultAction.Choose, ResultAction.CopyPath, ResultAction.SetKeys, ResultAction.EditInSettings }),
            "a Quicklink lists Open, Copy address, Set keyword or hotkey and Edit in Settings"),
        ["failed-quicklink"] = ((panel, model) => model.Failure?.Why == "No app on this PC opens https: addresses" && panel.KeyHintShown.Length == 0,
            "a Quicklink no app opens says so on its row, with no Key Hint"),
        ["scope-snippets-none"] = ((panel, model) => panel.ChipText == "Snippets" && panel.KeyHintShown.Length == 0
                && model.Results is [{ Name: "No Snippets yet", Note: "Add one in Settings", IsChoosable: false }],
            "with none, the Snippets Scope says where to add one"),
        ["snippet"] = ((panel, model) => model.Results.FirstOrDefault() is { Kind: Kind.Snippet, Name: "Address" } first
                && ResultText.Subtitle(first) == "addr \u00B7 12 Example Street Kathmandu 44600 Nepal" && panel.KeyHintShown.StartsWith("Enter Paste \u00B7 Ctrl+K Actions", StringComparison.Ordinal),
            "\"addr\" lists Address first, its Keyword and the start of its text under it, and Enter pastes it"),
        ["scope-snippets"] = ((_, model) => model.Results.Select(r => r.Name).SequenceEqual(SampleSnippets.Select(snippet => snippet.Name)) && model.Results.All(r => r.Kind == Kind.Snippet),
            "the Snippets Scope lists the three by name"),
        ["actions-snippet"] = ((panel, model) => model.ActionList is { } list && panel.EntriesShown == 5
                && list.Actions.SequenceEqual(new[] { ResultAction.Choose, ResultAction.CopyText, ResultAction.SetKeys, ResultAction.EditInSettings, ResultAction.TogglePreview }),
            "a Snippet lists Paste, Copy, Set keyword or hotkey, Edit in Settings and Show Preview"),
        ["failed-snippet"] = ((panel, model) => model.Failure == ActionFailure.NoClipboardText && model.Selected is { Name: "Meeting reply" } && panel.KeyHintShown.Length == 0,
            "a Snippet that asks for the clipboard's text says on its row that there is none, with no Key Hint"),
        ["scope-windows-none"] = ((panel, model) => panel.ChipText == "Open windows" && panel.KeyHintShown.Length == 0
                && model.Results is [{ Name: "No open windows", Note: "Open one in any app to find it here", IsChoosable: false }],
            "with none, the Open windows Scope says so"),
        ["windows-in-search"] = ((_, model) => model.Results.FirstOrDefault() is { Kind: Kind.App, Name: "Notepad" }
                && model.Results.Any(r => r is { Kind: Kind.Window, Name: "Notes from the offsite", Note: "Notepad" }),
            "\"not\" lists Notepad, and the window whose title starts so under the apps"),
        ["scope-windows"] = ((panel, model) => model.Results.Select(r => r.WindowId).SequenceEqual(new ulong[] { 2, 3, 4, 5, 6, 7, 1 })
                && model.Results[^2].Note == "Paint \u00B7 Minimized" && panel.KeyHintShown.StartsWith("Enter Switch \u00B7 Ctrl+K Actions", StringComparison.Ordinal),
            "the Open windows Scope lists the seven, the one before the current first and the current last"),
        ["actions-window"] = ((panel, model) => model.ActionList is { } list && panel.EntriesShown == 3
                && list.Actions.SequenceEqual(new[] { ResultAction.Choose, ResultAction.CloseWindow, ResultAction.MinimizeWindow }),
            "a window lists Switch to window, Close window and Minimize window"),
        ["failed-window"] = ((panel, model) => model.Failure == ActionFailure.WindowGone("Flights to Kathmandu") && panel.KeyHintShown.Length == 0,
            "a window closed since says so on its row, with no Key Hint"),
        ["actions-clipboard-text"] = ((panel, model) => model.ActionList is { } list && panel.EntriesShown == 5
                && list.Actions.SequenceEqual(new[] { ResultAction.Choose, ResultAction.TogglePin, ResultAction.Delete, ResultAction.SaveAsSnippet, ResultAction.TogglePreview }),
            "a copied text lists Paste, Unpin, Delete, Save as snippet and Show Preview"),
        ["scope-quicklinks"] = ((_, model) => model.Results.Count == 6 && model.Results.All(r => r.Kind == Kind.Quicklink),
            "the Quicklinks Scope lists the six that come with Ferrolight"),
    };

    /// <summary>
    /// What the redesign (ADR 0010, #155) draws in each state, checked beside
    /// <see cref="Expected"/>: the drop behind the Selected Result's row, or none,
    /// and the Key Hint on it alone.
    /// </summary>
    private static readonly Dictionary<string, (Func<PanelWindow, SearchModel, bool> Holds, string What)> RedesignExpected = new()
    {
        ["empty-query"] = ((panel, _) => panel.DropRow is null && panel.KeyHintShown.Length == 0,
            "with nothing selected there is no drop and no Key Hint"),
        ["empty-query-first-selected"] = ((panel, _) => panel.DropRow == 0
                && panel.KeyHintShown.EndsWith(" · " + ResultText.ForgetHint, StringComparison.Ordinal),
            "the drop is behind the first row, whose Key Hint offers to forget it"),
        ["query-cal"] = ((panel, _) => panel.DropRow == 0 && panel.KeyHintShown.StartsWith("Enter Open · Ctrl+K Actions", StringComparison.Ordinal),
            "the drop is behind the first row, whose Key Hint is \"Enter Open · Ctrl+K Actions\""),
        ["query-cal-second-selected"] = ((panel, model) => panel.DropRow == 1 && model.Selected is { } selected
                && panel.KeyHintShown == ResultText.KeyHint(selected, model.ActionsFor(selected)),
            "the drop has moved to the second row, and the Key Hint with it: the second row's own"),
        ["many-results-ninth-selected"] = ((panel, _) => panel.DropRow == 8,
            "the drop is behind the ninth row"),
        ["settings-pages"] = ((panel, model) => model.Selected is { Kind: Kind.Settings } && panel.KeyHintShown == "Enter Open \u00B7 Ctrl+K Actions",
            "a settings page's Key Hint names Ctrl+K, which can give it a Keyword or a hotkey"),
        ["query-network-picked"] = ((panel, _) => panel.KeyHintShown.EndsWith(" · " + ResultText.ForgetHint, StringComparison.Ordinal),
            "the Pick's Key Hint ends with the key that forgets it"),
        ["answer-in-field"] = ((panel, _) => panel.DropRow is null && panel.KeyHintShown.Length == 0,
            "the answer drawn in the field is selected: no row has the drop"),
        ["answer-in-field-row-selected"] = ((panel, _) => panel.DropRow == 0,
            "Down puts the drop on the first row under the field"),
        ["answer-too-long"] = ((panel, _) => panel.DropRow == 0 && panel.KeyHintShown == "Enter Copy",
            "an answer in a row says \"Enter Copy\""),
        ["files"] = ((panel, model) => model.Selected is { Kind: Kind.File or Kind.Folder } selected
                && ResultText.Subtitle(selected, userFolder: panel.UserFolder) is string line
                && panel.UserFolder is not null && !line.StartsWith(panel.UserFolder, StringComparison.OrdinalIgnoreCase)
                && line.StartsWith(@"AppData\", StringComparison.OrdinalIgnoreCase),
            "the sample folder, inside the user folder, is shown from there (\"AppData\\Local\\Temp\\…\")"),
        ["commands-lock"] = ((panel, _) => panel.KeyHintShown.StartsWith("Enter Run", StringComparison.Ordinal),
            "a Command's Key Hint is \"Enter Run\""),
        ["commands-restart-asking"] = ((panel, _) => panel.KeyHintShown.Length == 0,
            "a Command asking before it runs shows no Key Hint: its row says what Enter and Esc do"),
        ["row-shortcuts"] = ((panel, _) => panel.KeyHintShown.Length == 0,
            "while Ctrl is held the shortcuts show, and no Key Hint"),
        ["web-search"] = ((panel, _) => panel.KeyHintShown == "Enter Search",
            "the web search row's Key Hint is \"Enter Search\""),
        ["actions-file"] = ((panel, _) => panel.DropRow == 0,
            "the drop is behind Open, the first entry of the list Ctrl+K opened"),
        ["actions-file-reveal-selected"] = ((panel, _) => panel.DropRow == 1,
            "the drop has moved to Reveal in File Explorer"),
    };

    /// <summary>
    /// Exchange rates for the pictures, as the source writes them: each against the
    /// euro, the Nepalese rupee's a week older than the rest. Only data for the pictures.
    /// </summary>
    private static byte[] SampleRates() =>
        Ferrolight.Tests.SampleExchangeRates.Body(("USD", 1.0885, 0), ("GBP", 0.8412, 0), ("NPR", 160.0, 8));

    /// <summary>The sample folder's files and folders, each found by "sample", of the types a person has most.</summary>
    private static readonly string[] SampleFiles =
    [
        @"Documents\sample notes.txt",
        @"Documents\Taxes\sample tax report.pdf",
        @"Documents\sample letter.docx",
        @"Pictures\sample photo.png",
        @"Downloads\sample archive.zip",
        @"Downloads\sample data",
        @"Sample folder\inside.txt",
        @"Documents\Clients\2026\Acme Holdings International\Contracts and Agreements\Signed\acme contract.pdf",
        @"Documents\Clients\2026\Acme Holdings International\Contracts and Agreements\Drafts\acme contract.pdf",
        // Found by a calculation too, so the answer drawn in the field has a row under it.
        @"Documents\120 + 15% receipt.pdf",
    ];

    /// <summary>
    /// Writes the sample folder at <paramref name="root"/>: the files above, a
    /// program and a shortcut to it, which carry icons of their own.
    /// </summary>
    private static void WriteSampleFolder(string root)
    {
        foreach (var file in SampleFiles)
        {
            var path = Path.Combine(root, file);
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            File.WriteAllText(path, "");
        }
        var program = Path.Combine(root, "Downloads", "sample setup.exe");
        File.Copy(Path.Combine(Environment.SystemDirectory, "cmd.exe"), program, overwrite: true);
        Directory.CreateDirectory(Path.Combine(root, "Desktop"));
        Shortcuts.Create(Path.Combine(root, "Desktop", "sample shortcut.lnk"), program);
    }

    /// <summary>Waits up to a minute for <paramref name="core"/>'s index to be in line with the disk.</summary>
    private static async Task<bool> IndexedAsync(CoreLibrary core)
    {
        for (var waited = 0; waited < 600; waited++)
        {
            if (core.IndexStatus().State == IndexState.Watching)
            {
                return true;
            }
            await Task.Delay(100);
        }
        return false;
    }

    public static async Task RunAsync(string folder, PanelTheme theme)
    {
        var themeName = theme.FileName();
        var report = new CheckReport(Path.Combine(folder, $"snapshots-{themeName}.txt"));
        if (theme == PanelTheme.Contrast && !new AccessibilitySettings().HighContrast)
        {
            // Pictures said to be in a contrast theme must be: CI turns one on in Windows first.
            report.Fail("Windows is not in a contrast theme, so the contrast pictures were not taken");
            report.WriteAndExit();
            return;
        }
        // A data folder of its own, for the exchange rates and the calculations copied in the pictures,
        // and a sample folder of files to index: both emptied first, so nothing from an earlier run is
        // pictured, and removed at the end.
        var data = Path.Combine(Path.GetTempPath(), $"Ferrolight snapshot data {themeName} {Environment.ProcessId}");
        // The sample folder by its long name, inside the user folder as a person's files are: the runners' TEMP is
        // written in 8.3 form (C:\Users\RUNNER~1\…), which is not seen as inside C:\Users\runneradmin.
        var sample = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "Temp", $"Ferrolight sample {themeName} {Environment.ProcessId}");
        CoreLibrary? core = null;
        try
        {
            Directory.CreateDirectory(folder);
            Remove(data);
            Remove(sample);
            core = new CoreLibrary();
            report.Check(core.SetDataDirectory(data), "the pictures' core has a data folder of its own");
            report.Check(core.AcceptExchangeRates(SampleRates()), "the pictures' core took the sample exchange rates");
            core.ReplaceItems(Kind.App, SampleApps);
            core.ReplaceItems(Kind.Settings, SettingsPages.Items);
            core.ReplaceItems(Kind.Command, SystemCommands.Items);
            // A few apps opened before, so the empty Query lists them as it would on a used PC.
            // Advanced network settings chosen for "network", so it comes first for it, above the better match
            // Network & internet, until forgotten; and the long-named app for "player", to show the hint beside a long name.
            var picks = new[]
            {
                ("calc", "Calculator"),
                ("term", "Terminal"),
                ("code", "Visual Studio Code"),
                ("network", "Advanced network settings"),
                ("player", SampleApps[^1].Name),
            };
            foreach (var (query, name) in picks)
            {
                core.RecordPick(query, core.Search(query, 10).First(r => r.Name == name));
            }

            // Files and folders from the sample folder, indexed without saving.
            WriteSampleFolder(sample);
            core.IndexFolders(sample, "");
            report.Check(await IndexedAsync(core), $"the sample folder was indexed ({core.IndexStatus().Files} files)");

            // Nothing is run, revealed or opened: Open with lists the stand-in apps, and Start's entries are the samples'.
            var actions = new SystemActions
            {
                AppsToOpen = _ => SampleOpenWithApps,
                AppFor = aumid => SampleEntries.FirstOrDefault(entry => entry.Aumid == aumid),
            };
            // What opening and running say went wrong, for the pictures of a row that failed; null otherwise.
            ActionFailure? failing = null;
            SearchModel model = null!;
            void MayFail()
            {
                if (failing is not null)
                {
                    model.Fail(failing);
                }
            }
            actions.Run = _ => MayFail();
            model = new SearchModel(core, _ => MayFail(), () => { }, _ => failing is null, actions: actions);
            // Paths inside the user folder are written from there, as for a person (ADR 0010); the sample folder is in it, under the temporary folder.
            var panel = new PanelWindow(model) { HidesWhenDeactivated = false, UserFolder = KnownFolders.Profile };
            report.Note($"the panel's text is set in {panel.FontShown}");
            if (theme == PanelTheme.Contrast)
            {
                report.Note($"Windows' contrast theme is {new AccessibilitySettings().HighContrastScheme}");
            }
            panel.UseSolidBackground();
            var (workArea, scale) = Monitors.UnderPointer();
            panel.ShowAt(workArea, scale);
            var panelSize = (Width: (int)(PanelLayout.Width * scale * 0.9), Height: (int)(PanelLayout.FieldHeight * scale * 0.9));

            async Task PictureStatesAsync((string Name, Action<SearchModel> Apply)[] states, int settle)
            {
            foreach (var (name, apply) in states)
            {
                // Ctrl is let go between pictures.
                model.ShowsRowShortcuts = false;
                apply(model);
                await Task.Delay(settle);
                var bitmap = new RenderTargetBitmap();
                await bitmap.RenderAsync(panel.Contents);
                var image = new BgraImage((await bitmap.GetPixelsAsync()).ToArray(), bitmap.PixelWidth, bitmap.PixelHeight);
                await CheckAndSaveAsync(folder, $"search-{name}-{themeName}.png", image, scale, panelSize, report);
                if (Expected.TryGetValue(name, out var expected))
                {
                    report.Check(expected.Holds(panel, model), $"search-{name}: {expected.What}");
                }
                if (RedesignExpected.TryGetValue(name, out var redesign))
                {
                    report.Check(redesign.Holds(panel, model), $"search-{name}: {redesign.What}");
                }
                report.Note($"search-{name}: {(panel.DropRow is int dropRow ? $"the drop is behind row {dropRow + 1}" : "no drop")}"
                    + (panel.KeyHintShown.Length > 0 ? $", Key Hint \"{panel.KeyHintShown}\"" : ", no Key Hint"));
                if (panel.ShowsAnswerInField)
                {
                    report.Check(panel.AnswerGap > 0, $"search-{name}: a gap is left between the Query and the answer drawn after it");
                    report.Note($"search-{name}: the field draws \"{model.Query}{InlineAnswer.QueryGap}{panel.AnswerInField.Answer}\"{(panel.AnswerInField.Note.Length > 0 ? $" and \"{panel.AnswerInField.Note}\" at its right" : ", with no note")}; {panel.AnswerPlacement}");
                }
                if (panel.CorrectionShown.Length > 0)
                {
                    report.Note($"search-{name}: \"Showing results for {panel.CorrectionShown}\" is drawn above {panel.RowCount} rows; the field keeps \"{panel.FieldShows}\"");
                }
                if (panel.CompletionShown.Length > 0)
                {
                    report.Check(!panel.ShowsAnswerInField, $"search-{name}: no Completion is drawn beside an answer");
                    // Rule C5: in a contrast theme its grey alone would tell it from what was typed.
                    report.Check(panel.CompletionUnderlined == (theme == PanelTheme.Contrast),
                        $"search-{name}: the Completion is {(theme == PanelTheme.Contrast ? "underlined" : "not underlined")}");
                    report.Note($"search-{name}: the field draws \"{panel.FieldShows}\" then \"{panel.CompletionShown}\" in grey; {panel.CompletionPlacement}");
                }
            }
            }
            await PictureStatesAsync(States, 400);

            // The web search row with another engine chosen in the settings, as a person would in settings.toml; then Google again.
            report.Check(core.SetSetting("web.search_engine", "duckduckgo") == SetSettingOutcome.Saved, "the pictures' core took DuckDuckGo as its search engine");
            await PictureStatesAsync(new (string, Action<SearchModel>)[] { ("web-search-duckduckgo", model => model.Edit("rust tauri")) }, 400);
            core.SetSetting("web.search_engine", "google");

            // What failed, on the row that failed (rulebook, E8): a file that is gone, a Command, and an answer drawn in the field.
            await PictureStatesAsync(new (string, Action<SearchModel>)[]
            {
                ("failed-open", model =>
                {
                    model.Edit("sample");
                    failing = ActionFailure.Gone($"Couldn't open {model.Selected?.Name}");
                    model.OpenSelection();
                }),
                ("failed-command", model =>
                {
                    model.Edit("empty recycle");
                    failing = ActionFailure.Of(SystemCommand.EmptyRecycleBin);
                    model.OpenSelection();
                    model.OpenSelection();
                }),
                ("failed-quicklink", model =>
                {
                    model.Edit("g rust tauri");
                    failing = ActionFailure.NoApp($"Couldn't open {model.Selected?.Name}", model.Selected?.Locator ?? ":");
                    model.OpenSelection();
                }),
                ("failed-copy", model => { model.Edit("120 + 15%"); model.OpenSelection(); }),
            }, 400);
            failing = null;

            // Keywords and hotkeys (ADR 0020), as on the Mac: an app found by its Keyword, rows of each kind of Item with one,
            // and what the hotkey of an app that is gone and of a Command that asks first show, alone.
            report.Check(GiveKeys(core), "the pictures' core gave the sample Items their Keywords and hotkeys");
            void Press(SearchModel model, string keys)
            {
                model.Edit("");
                if (core.Pressed(keys) is { } result)
                {
                    model.Press(result);
                }
            }
            await PictureStatesAsync(new (string, Action<SearchModel>)[]
            {
                ("keyword", model => model.Edit("vs")),
                ("keyword-rows", model => model.Edit("s")),
                ("hotkey-not-found", model => Press(model, "Ctrl+Alt+Q")),
                ("hotkey-command-asking", model => Press(model, "Ctrl+Alt+R")),
            }, 400);
            report.Check(GiveKeys(core, gives: false), "the sample Items' Keywords and hotkeys were taken away");

            // Snippets (ADR 0021): none yet, then the samples, which are taken away again.
            await PictureStatesAsync(new (string, Action<SearchModel>)[] { ("scope-snippets-none", model => model.Edit("/snippet ")) }, 400);
            report.Check(AddSnippets(core), "the pictures' core took the sample Snippets");
            await PictureStatesAsync(SnippetStates, 400);
            report.Check(SampleSnippets.All(snippet => core.ChangeSnippet(snippet.Name, null) == SetSettingOutcome.Saved), "the sample Snippets were taken away");

            // The open windows (ADR 0022): none, then the samples, which are taken away again.
            await PictureStatesAsync(new (string, Action<SearchModel>)[] { ("scope-windows-none", model => model.Edit("/window ")) }, 400);
            report.Check(core.SetWindows(SampleWindows, current: 1), "the pictures' core took the sample windows");
            await PictureStatesAsync(WindowStates, 400);
            report.Check(core.SetWindows([]), "the sample windows were taken away");

            // The clipboard history, opened in the pictures' data folder with a key of zeros, and the sample copies in it.
            report.Check(core.OpenClipboard(data, new byte[CoreLibrary.ClipboardKeyLength]) == OpenClipboardOutcome.Opened,
                "the pictures' core opened a clipboard history");
            report.Check(RecordSampleCopies(core, DateTimeOffset.Now), "the sample copies were recorded");
            panel.ReadClipboardEntry = core.ClipboardEntry;
            // Longer, for the image's thumbnail, which is made off the interface's thread.
            await PictureStatesAsync(ClipboardStates, 1000);
            model.SetClipboardPaused(false);
            core.CloseClipboard();
            // Another history, with one of each type of thing people copy.
            var types = Path.Combine(data, "types");
            report.Check(core.OpenClipboard(types, new byte[CoreLibrary.ClipboardKeyLength]) == OpenClipboardOutcome.Opened
                && RecordEachType(core, types, DateTimeOffset.Now), "one of each type of thing people copy was recorded");
            await PictureStatesAsync(ClipboardTypeStates, 1000);
            core.CloseClipboard();

            // The settings window, first-run setup and "Check for updates" (#57), over a core and data folder of their own.
            // The panel stays on top of every window, and would cover these on screen.
            panel.HidePanel();
            await PictureSettingsWindowsAsync(folder, themeName, scale, report);

            // Ferrolight's icon from Ferrolight.exe, and the tray glyph for each taskbar (#156).
            await PictureIconsAsync(folder, theme, report);

            // The Preview beside the Results (ADR 0012), over a core and sample folder of its own.
            await PicturePreviewAsync(folder, themeName, workArea, scale, panelSize, report);

            // The real window, acrylic and corners, as Windows drew it on screen.
            model.Edit("cal");
            panel.UseAcrylic();
            await ShowAndSaveAsync(panel, workArea, scale, 1000, folder, $"window-composited-{themeName}.png", panelSize, report);

            if (theme == PanelTheme.Light)
            {
                await CheckDropMovesAsync(panel, model, workArea, scale, report);
            }

            // The line that says what was copied, in the place the panel left: an answer, and a path too long for it.
            panel.HidePanel();
            var copiedLine = new CopiedLine();
            foreach (var (name, text) in new[]
            {
                ("answer", "138"),
                ("path", @"C:\Users\Sample\Documents\Acme\Contracts\2026\Signed and countersigned\Acme contract, final version.pdf"),
            })
            {
                copiedLine.Show(text, panel);
                await Task.Delay(500);
                var line = WindowStyle.ClientArea(Ui.Handle(copiedLine));
                await CheckAndSaveAsync(folder, $"copied-{name}-{themeName}.png", ScreenCapture.Capture(line), scale, ((int)(80 * scale), (int)(PanelLayout.FieldHeight * scale)), report,
                    WindowStyle.IsSeenAt(Ui.Handle(copiedLine), line) ? null : "is not of the line: another window covers it on screen", SnapshotCheck.MenuInset);
                report.Check(line.Width <= PanelLayout.Width * scale + 1 && line.Y == panel.ClientArea.Y, $"copied-{name}: no wider than the Results, at the panel's top ({line.Width} pixels wide)");
            }
            copiedLine.Close();

            // The apps this machine has, with their own icons, as Windows drew them.
            core.ReplaceItems(Kind.App, AppRules.Select(await AppsFolder.ReadAsync()));
            using (var icons = new Icons())
            {
                panel.Icons = icons;
                model.Edit("c");
                await ShowAndSaveAsync(panel, workArea, scale, 3000, folder, $"window-app-icons-{themeName}.png", panelSize, report);
                panel.Icons = null;
            }

            // Files and folders with the icons Windows has for their types, and a program's and a shortcut's own.
            using (var icons = new Icons())
            {
                panel.Icons = icons;
                model.Edit("sample");
                await ShowAndSaveAsync(panel, workArea, scale, 3000, folder, $"window-file-icons-{themeName}.png", panelSize, report);
                panel.Icons = null;
            }

            // The real window over a bright and busy backdrop, as over a photo wallpaper: whether the rows'
            // paths, the grey answer in the field and its note can still be read through the acrylic. The
            // runners have no GPU and draw the acrylic solid, even with transparency effects on, so there it
            // shows only the fallback; on a PC it shows the acrylic.
            var backdrop = BackdropWindow.Cover(workArea, scale);
            try
            {
                await Task.Delay(500);
                model.Edit("sample");
                await ShowAndSaveAsync(panel, workArea, scale, 1500, folder, $"window-on-backdrop-files-{themeName}.png", panelSize, report);
                model.Edit("120 + 15%");
                await ShowAndSaveAsync(panel, workArea, scale, 1500, folder, $"window-on-backdrop-answer-{themeName}.png", panelSize, report);
            }
            finally
            {
                backdrop.Close();
            }

            // The user folder's own folders, such as Documents and Downloads, drawn with their own icons.
            if (KnownFolders.Profile is string profile)
            {
                using var profileCore = new CoreLibrary();
                profileCore.IndexFolders(profile, "");
                report.Check(await IndexedAsync(profileCore), $"the user folder was indexed for its folders' icons ({profileCore.IndexStatus().Folders} folders)");
                var profileModel = new SearchModel(profileCore, _ => { }, () => { }, _ => true);
                var profilePanel = new PanelWindow(profileModel) { HidesWhenDeactivated = false, FoldersWithOwnIcons = KnownFolders.WithOwnIcons(), UserFolder = profile };
                using var icons = new Icons();
                profilePanel.Icons = icons;
                panel.HidePanel();
                profileModel.Edit("do");
                await ShowAndSaveAsync(profilePanel, workArea, scale, 3000, folder, $"window-folder-icons-{themeName}.png", panelSize, report);
                profilePanel.Icons = null;
                profilePanel.HidePanel();
            }
            panel.HidePanel();

            // Windows draws an app's menus in its own light style whatever the app's theme, so they are pictured once.
            if (theme == PanelTheme.Light)
            {
                using var messages = new MessageWindow((_, _, _) => false);
                using var tray = new TrayIcon(messages.Handle);
                var menuSize = (Width: (int)(120 * scale), Height: (int)(40 * scale));
                var culture = System.Globalization.CultureInfo.CurrentCulture;
                var indexed = IndexStatusText.MenuText(IndexFolderOutcome.Started, new IndexStatus(48_210, 5_312, 0, 0, IndexState.Watching, true), culture);
                var reading = IndexStatusText.MenuText(IndexFolderOutcome.Started, new IndexStatus(12_345, 1_024, 0, 0, IndexState.Scanning, false), culture);
                var clipboardOn = new ClipboardMenuState(On: true, Paused: false, KeepDays: 30, Problem: null);
                foreach (var (name, status, indexLine, clipboard, setupDue) in new[]
                {
                    ("hotkey-registered", HotKeyStatus.RegisteredAs(HotKeyStatus.DefaultKeys), indexed, clipboardOn, false),
                    ("hotkey-taken", HotKeyStatus.FromError(HotKeyStatus.AlreadyRegistered, HotKeyStatus.DefaultKeys), indexed, clipboardOn, false),
                    ("indexing", HotKeyStatus.RegisteredAs(HotKeyStatus.DefaultKeys), reading, clipboardOn, false),
                    // Not turned on: "Pause clipboard history" and "Clear clipboard history" are greyed.
                    ("clipboard-off", HotKeyStatus.RegisteredAs(HotKeyStatus.DefaultKeys), indexed, new ClipboardMenuState(On: false, Paused: false, KeepDays: 30, Problem: null), false),
                    ("clipboard-paused", HotKeyStatus.RegisteredAs(HotKeyStatus.DefaultKeys), indexed, clipboardOn with { Paused = true, KeepDays = 7 }, false),
                    // First-run setup closed before it was finished: "Continue setup…" is offered (#57).
                    ("setup-due", HotKeyStatus.RegisteredAs("Win+Alt+Space"), indexed, clipboardOn, true),
                })
                {
                    var file = $"tray-menu-{name}.png";
                    // In the middle of the screen, not by the notification area: Windows' notifications appear over that corner.
                    var menu = await MenuPictureAsync(tray, messages.Handle, workArea.X + workArea.Width / 2, workArea.Y + workArea.Height / 2, status.MenuText, indexLine, clipboard, setupDue,
                        // Chosen in one picture, and not in the others, as it is until it is chosen.
                        name == "clipboard-paused" ? HotKeyStatus.RegisteredAs("Ctrl+Alt+V").ClipboardMenuText : null);
                    if (menu is { } picture)
                    {
                        await CheckAndSaveAsync(folder, file, picture.Image, scale, menuSize, report,
                            picture.Seen ? null : "is not of the menu: another window covers it on screen", SnapshotCheck.MenuInset);
                    }
                    else
                    {
                        report.Fail($"{file}: the menu was not found on screen");
                    }
                }

                // The question "Forget what Ferrolight learned…" asks first, closed once pictured.
                const string questionFile = "forget-learned-question.png";
                var questionSize = (Width: (int)(300 * scale), Height: (int)(120 * scale));
                if (await QuestionPictureAsync(messages.Handle) is { } question)
                {
                    await CheckAndSaveAsync(folder, questionFile, question.Image, scale, questionSize, report,
                        question.Seen ? null : "is not of the question: another window covers it on screen", SnapshotCheck.MenuInset);
                    report.Check(!question.Forgot, "closing the question is Cancel: nothing is forgotten");
                }
                else
                {
                    report.Fail($"{questionFile}: the question was not found on screen");
                }
            }
        }
        catch (Exception exception)
        {
            report.Fail($"the snapshots stopped: {exception}");
        }

        // The core lets go of the sample folder it watches and the data folder it writes before they are removed.
        core?.Dispose();
        foreach (var made in new[] { data, sample })
        {
            if (!Remove(made))
            {
                report.Note($"{made} could not be removed; it is left for the runner to clean up");
            }
        }
        report.WriteAndExit();
    }

    /// <summary>A release as GitHub's API gives it, cut to what the core reads; only data for the pictures.</summary>
    private const string SampleRelease = "{\"tag_name\":\"v0.2.0\",\"html_url\":\"https://github.com/dilipbk/searchx/releases/tag/v0.2.0\",\"draft\":false,\"prerelease\":false}";

    /// <summary>
    /// The settings window, first-run setup and the "Check for updates" window
    /// (#57), each state rendered to a picture over a core with a data folder of its
    /// own, so changing its folders or resetting its settings touches nothing else
    /// pictured. Every window is drawn in the theme of the run, as settings.toml's
    /// theme is "system" there.
    /// </summary>
    private static async Task PictureSettingsWindowsAsync(string folder, string themeName, double scale, CheckReport report)
    {
        var data = Path.Combine(Path.GetTempPath(), $"Ferrolight settings pictures {themeName} {Environment.ProcessId}");
        Remove(data);
        using var core = new CoreLibrary();
        if (!report.Check(core.SetDataDirectory(data), "the settings pictures' core has a data folder of its own"))
        {
            return;
        }
        const string Home = @"C:\Users\Sample";
        var minimum = (Width: (int)(300 * scale), Height: (int)(150 * scale));
        var settingsFile = Path.Combine(data, "settings.toml");
        try
        {
            async Task PictureAsync(string file, FrameworkElement contents, Func<bool>? holds = null, string? what = null)
            {
                await Task.Delay(400);
                // Mica is Windows' to draw, behind the contents, so it is not in a picture of them: a plain background stands in for it.
                var root = (Panel)contents;
                var clear = root.Background;
                root.Background = Ui.Brush("SolidBackgroundFillColorBaseBrush");
                var bitmap = new RenderTargetBitmap();
                await bitmap.RenderAsync(contents);
                root.Background = clear;
                var image = new BgraImage((await bitmap.GetPixelsAsync()).ToArray(), bitmap.PixelWidth, bitmap.PixelHeight);
                await CheckAndSaveAsync(folder, $"{file}-{themeName}.png", image, scale, minimum, report);
                if (holds is not null)
                {
                    report.Check(holds(), $"{file}: {what}");
                }
            }

            // The window as Windows drew it on screen, with Mica, which is not in the pictures above.
            async Task OnScreenAsync(string file, Window shown)
            {
                var hwnd = Ui.Handle(shown);
                WindowStyle.BringToFront(hwnd);
                await Task.Delay(400);
                var control = FocusManager.GetFocusedElement(shown.Content.XamlRoot) as Control;
                report.Check(control?.Focus(FocusState.Keyboard) == true, $"{file}: a control has the keyboard");
                await Task.Delay(600);
                var area = WindowStyle.ClientArea(hwnd);
                var image = ScreenCapture.Capture(area);
                await CheckAndSaveAsync(folder, $"{file}-{themeName}.png", image, scale, minimum, report,
                    WindowStyle.IsSeenAt(hwnd, area) ? null : "is not of the window: another window covers it on screen", SnapshotCheck.MenuInset);
                // Counted only around the control, as Heat is elsewhere too, in the wordmark.
                const double Beyond = 6;
                var ring = control!.TransformToVisual(null).TransformBounds(
                    new(-Beyond, -Beyond, control.ActualWidth + 2 * Beyond, control.ActualHeight + 2 * Beyond));
                int Drawn(uint heat) => Enumerable.Range(0, image.Pixels.Length / 4).Count(at =>
                    ring.Contains(new(at % image.Width / scale, at / image.Width / scale))
                    && (BitConverter.ToUInt32(image.Pixels, at * 4) & 0xFFFFFF) == (heat & 0xFFFFFF));
                var (light, dark) = (Drawn(Tokens.Color.Heat.Light), Drawn(Tokens.Color.Heat.Dark));
                var around = $"{file}: the ring around what has the keyboard, {control.GetType().Name}, is";
                if (themeName == PanelTheme.Contrast.FileName())
                {
                    report.Check(light + dark == 0, $"{around} the contrast theme's, not Heat ({light + dark} pixels)");
                }
                else
                {
                    var drawn = themeName == PanelTheme.Dark.FileName() ? dark : light;
                    report.Check(drawn >= 100, $"{around} Heat ({drawn} pixels)");
                }
            }

            // Every control of the window can be reached with Tab alone; of a group of choices one, as the arrows reach the rest.
            void CheckTabReaches(string file, FrameworkElement contents)
            {
                static object Stop(DependencyObject control)
                {
                    for (var at = control; at is not null; at = VisualTreeHelper.GetParent(at))
                    {
                        if (at is RadioButtons group)
                        {
                            return group;
                        }
                    }
                    return control;
                }
                static IEnumerable<Control> Controls(DependencyObject from) =>
                    Enumerable.Range(0, VisualTreeHelper.GetChildrenCount(from)).Select(i => VisualTreeHelper.GetChild(from, i))
                        // Not the arrows of a scroll bar, which the keyboard scrolls without.
                        .Where(child => child is not (UIElement { Visibility: Visibility.Collapsed } or Microsoft.UI.Xaml.Controls.Primitives.RangeBase))
                        .SelectMany(child => child is Microsoft.UI.Xaml.Controls.Primitives.ButtonBase or ComboBox or TextBox
                            ? new[] { (Control)child } : Controls(child));
                var controls = Controls(contents).Where(control => control.IsEnabled).ToList();
                var reached = new HashSet<object>();
                for (var press = 0; press < 2 * controls.Count + 2; press++)
                {
                    FocusManager.TryMoveFocus(FocusNavigationDirection.Next, new FindNextElementOptions { SearchRoot = contents });
                    if (FocusManager.GetFocusedElement(contents.XamlRoot) is DependencyObject focused)
                    {
                        reached.Add(Stop(focused));
                    }
                }
                var missed = controls.Where(control => !reached.Contains(Stop(control)))
                    .Select(control => $"{control.GetType().Name} \"{(control as ContentControl)?.Content}\"").ToList();
                report.Check(controls.Count > 0 && missed.Count == 0,
                    $"{file}: Tab reaches each of its {controls.Count} controls{(missed.Count == 0 ? "" : $", but not {string.Join(", ", missed)}")}");
            }

            // The settings window.
            var settings = SettingsModel.Over(core, Home)!;
            var window = new SettingsWindow(settings, (_, _) => null, () => { });
            window.Activate();
            await PictureAsync("settings-defaults", window.Contents,
                () => window.HotKeyButtonText == "Alt+Space" && window.BannerTitle.Length == 0, "Alt+Space on the hotkey's button, and no banner");
            // The top of the window as Windows drew it on screen: the title bar, with Ferrolight's icon (#156).
            var handle = Ui.Handle(window);
            var titleBar = new PixelRect(window.AppWindow.Position.X, window.AppWindow.Position.Y, window.AppWindow.Size.Width, (int)(40 * scale));
            await CheckAndSaveAsync(folder, $"settings-title-bar-{themeName}.png", ScreenCapture.Capture(titleBar), scale, ((int)(300 * scale), (int)(32 * scale)), report,
                WindowStyle.IsSeenAt(handle, titleBar) ? null : "is not of the settings window: another window covers it on screen", SnapshotCheck.MenuInset);
            report.Check(AppIcon.IsSetOn(handle), "the settings window has Ferrolight's icon, small and large");
            await OnScreenAsync("settings-on-screen", window);
            settings.SetHotKey("Win+Alt+Space");
            settings.SetStartAtLogin(true);
            settings.AddFolder(@"D:\Projects", SettingKeys.IndexedFolders);
            settings.SetBuiltInDrives(false);
            settings.AddFolder(@"C:\Users\Sample\Documents\Archive", SettingKeys.ExcludedFolders);
            settings.SetKeepClipboardHistory(true);
            settings.SetClipboardKeepDays(7);
            settings.SetSearchEngine("duckduckgo");
            settings.SetDownloadExchangeRates(false);
            await PictureAsync("settings-chosen", window.Contents,
                () => HotKeyKeys.Same(window.HotKeyButtonText, "Win+Alt+Space") && settings.Settings.ExcludedFolders is [@"~\Documents\Archive"],
                "the choices made are shown, the folder in the user folder written from ~");
            settings.StartRecordingHotKey();
            await PictureAsync("settings-recording-hotkey", window.Contents,
                () => window.HotKeyButtonText == "Type the new hotkey…", "the hotkey's button asks for the new keys");
            settings.RecordHotKey(0x4B, Modifiers.None);
            await PictureAsync("settings-hotkey-refused", window.Contents,
                () => window.NoticesShown.Any(notice => notice.Contains("modifier", StringComparison.Ordinal)), "keys without a modifier are refused with the core's reason");
            settings.CancelRecordingHotKey();
            settings.SetHotKey("Alt+Space");
            settings.HotKeyApplied(HotKeyStatus.FromError(HotKeyStatus.AlreadyRegistered, "Alt+Space"));
            await PictureAsync("settings-hotkey-taken", window.Contents,
                () => window.NoticesShown.Any(notice => notice.Contains("Copilot or PowerToys Run", StringComparison.Ordinal)), "Alt+Space held by another app is said under the hotkey");
            settings.HotKeyApplied(HotKeyStatus.RegisteredAs("Alt+Space"));
            File.WriteAllText(settingsFile, File.ReadAllText(settingsFile).Replace("theme = \"system\"", "theme = \"purple\"", StringComparison.Ordinal));
            core.ReloadSettings();
            settings.Refresh();
            await PictureAsync("settings-problems", window.Contents,
                () => window.BannerTitle == "One line in settings.toml could not be used", "a value the core cannot use is a problem in the banner");
            File.WriteAllText(settingsFile, "not [toml\n");
            core.ReloadSettings();
            settings.Refresh();
            await PictureAsync("settings-damaged", window.Contents,
                () => window.BannerTitle == "settings.toml is not valid TOML", "a file that is not TOML is said to be damaged");
            CheckTabReaches("settings-damaged", window.Contents);
            settings.Reset();
            window.ShowClipboardHotKey();
            settings.StartRecordingHotKey(SettingKeys.ClipboardHotkey);
            settings.RecordHotKey(0x20, Modifiers.Alt);
            await PictureAsync("settings-clipboard-hotkey-refused", window.Contents,
                () => window.ClipboardHotKeyButtonText == "Type the new hotkey…" && window.HotKeyButtonText == "Alt+Space"
                    && window.NoticesShown.Any(notice => notice.Contains("already shows Ferrolight", StringComparison.Ordinal)),
                "the hotkey's own keys are refused for the clipboard history, and its button goes on asking");
            settings.CancelRecordingHotKey();
            settings.SetClipboardHotKey("Ctrl+Alt+V");
            await PictureAsync("settings-clipboard-hotkey", window.Contents,
                () => window.ClipboardHotKeyButtonText == "Ctrl+Alt+V" && window.NoticesShown.Count == 0, "Ctrl+Alt+V on the clipboard hotkey's button");
            settings.SetWindowsHotKey("Ctrl+Alt+W");
            settings.SetShowWindowsInSearch(false);
            window.ShowWindowsSettings();
            await PictureAsync("settings-windows", window.Contents,
                () => window.WindowsShown == (false, "Ctrl+Alt+W") && window.NoticesShown.Count == 0, "open windows left out of search, and Ctrl+Alt+W on their hotkey's button");
            settings.SetWindowsHotKey("");
            settings.SetShowWindowsInSearch(true);
            settings.AddFolder(@"C:\Users\Sample\Documents\Archive", SettingKeys.ExcludedFolders);
            await Task.Delay(400);
            CheckTabReaches("settings", window.Contents);
            settings.SetClipboardHotKey("");
            // The Quicklinks (ADR 0019): the six that come with Ferrolight, one changed, one refused, one added, then none.
            window.ShowQuicklinks();
            await PictureAsync("settings-quicklinks", window.Contents,
                () => settings.Settings.Quicklinks.Count == 6 && window.QuicklinkTyped is null, "the six Quicklinks that come with Ferrolight");
            settings.EditQuicklink("https://github.com/search?q={query}");
            await PictureAsync("settings-quicklink-changing", window.Contents,
                () => window.QuicklinkTyped == new Quicklink("GitHub", "gh", "https://github.com/search?q={query}") && window.KeyboardIn == "Name",
                "GitHub's name, Keyword and address are in the fields, and the first has the keyboard");
            CheckTabReaches("settings-quicklink-changing", window.Contents);
            settings.CancelQuicklink();
            settings.AddQuicklink();
            var refused = new Quicklink("Goodreads", "g", "https://www.goodreads.com/search?q={query}");
            settings.SaveQuicklink(refused);
            await PictureAsync("settings-quicklink-refused", window.Contents,
                () => window.QuicklinkTyped == refused && window.NoticesShown.Any(notice => notice.Contains("Google", StringComparison.Ordinal)),
                "a Keyword another Quicklink has is refused with the core's reason, and what was typed stays");
            settings.CancelQuicklink();
            settings.AddQuicklink();
            await PictureAsync("settings-quicklink-adding", window.Contents,
                () => window.QuicklinkTyped == new Quicklink("", "", "") && window.NoticesShown.Count == 0 && window.KeyboardIn == "Name",
                "the fields are empty, each saying what goes in it by an example, and the first has the keyboard");
            await OnScreenAsync("settings-quicklink-on-screen", window);
            settings.CancelQuicklink();
            foreach (var link in settings.Settings.Quicklinks)
            {
                settings.RemoveQuicklink(link.Address);
            }
            window.ShowQuicklinks();
            await PictureAsync("settings-quicklinks-none", window.Contents,
                () => settings.Settings.Quicklinks.Count == 0, "with none left, it says what to add");
            // The Items with a Keyword or a hotkey (ADR 0020): none yet; the first given one, its keys recorded, changed, refused; then each kind of row.
            // The Items are the samples', and Ctrl+Alt+Q types what it does on a German keyboard, whatever the runner's.
            core.ReplaceItems(Kind.App, SampleApps);
            core.ReplaceItems(Kind.Settings, SettingsPages.Items);
            core.ReplaceItems(Kind.Command, SystemCommands.Items);
            settings.TypedBy = keys => HotKeyKeys.Same(keys, "Ctrl+Alt+Q") ? "@" : null;
            window.ShowItems();
            await PictureAsync("settings-items-none", window.Contents,
                () => window.RowsShown.Items.Count == 0, "with none, it says how to give an Item its keys");
            var notepad = new ItemKeys(Kind.App, "Notepad", SampleApps.First(app => app.Name == "Notepad").Locator, "", "");
            settings.EditItem(notepad);
            await PictureAsync("settings-item-adding", window.Contents,
                () => window.ItemTyped == notepad && window.KeyboardIn == "Keyword" && window.FormHotKeyShown == ("Choose keys…", "") && window.ItemFormInSight,
                "Notepad's Keyword and hotkey are empty, the Keyword has the keyboard, and all of the form is in sight, its name too");
            CheckTabReaches("settings-item-adding", window.Contents);
            settings.StartRecordingHotKey(SettingKeys.Items);
            await PictureAsync("settings-item-recording", window.Contents,
                () => window.FormHotKeyShown.Button == "Type the new hotkey…", "the form's hotkey asks for the new keys");
            settings.CancelRecordingHotKey();
            settings.CancelItem();
            report.Check(GiveKeys(core), "the settings pictures' core gave the sample Items their Keywords and hotkeys");
            settings.Refresh();
            settings.ItemHotKeysApplied(new Dictionary<string, HotKeyStatus> { ["Ctrl+Alt+E"] = HotKeyStatus.FromError(HotKeyStatus.AlreadyRegistered, "Ctrl+Alt+E") });
            window.ShowItems();
            await PictureAsync("settings-items", window.Contents,
                () => window.RowsShown.Items is [_, { Problem: var taken }, _, _, { Problem: "Not found" }, { Details: "Ctrl+Alt+R", Problem: "" }]
                    && taken.Contains("used by another app", StringComparison.Ordinal),
                "each Item shows its Keyword and hotkey, Edge that another app has its keys, and Photoshop that it is not found");
            settings.EditItem(settings.Settings.Items[4]);
            await PictureAsync("settings-item-changing", window.Contents,
                () => window.ItemTyped is { Keyword: "ps", Hotkey: "Ctrl+Alt+Q" } && window.FormHotKeyShown.Note.Contains("types @", StringComparison.Ordinal) && window.ItemFormInSight,
                "Photoshop's Keyword and hotkey are in the form, which says that Ctrl+Alt+Q types @ on this keyboard");
            CheckTabReaches("settings-item-changing", window.Contents);
            await OnScreenAsync("settings-item-on-screen", window);
            settings.CancelItem();
            settings.EditItem(notepad);
            settings.SaveItem("vs");
            await PictureAsync("settings-item-refused", window.Contents,
                () => window.ItemTyped is not null && window.NoticesShown.Any(notice => notice.Contains("Visual Studio Code", StringComparison.Ordinal)),
                "a Keyword another Item has is refused with the core's reason, and the form stays");
            settings.CancelItem();
            // A Quicklink's hotkey: in its form, then in its row, with another app having it.
            const string Google = "https://www.google.com/search?q={query}";
            settings.AddQuicklink();
            settings.SaveQuicklink(new Quicklink("Google", "g", Google));
            settings.EditQuicklink(Google);
            settings.StartRecordingHotKey(SettingKeys.Quicklinks);
            settings.RecordHotKey(0x47, Modifiers.Control | Modifiers.Alt);
            await PictureAsync("settings-quicklink-hotkey-changing", window.Contents,
                () => window.QuicklinkTyped == new Quicklink("Google", "g", Google, "Ctrl+Alt+G") && window.FormHotKeyShown == ("Ctrl+Alt+G", ""),
                "Ctrl+Alt+G, recorded in Google's form, is on the hotkey's button");
            settings.SaveQuicklink(new Quicklink("Google", "g", Google));
            settings.ItemHotKeysApplied(new Dictionary<string, HotKeyStatus> { ["Ctrl+Alt+G"] = HotKeyStatus.FromError(HotKeyStatus.AlreadyRegistered, "Ctrl+Alt+G") });
            window.ShowQuicklinks();
            await PictureAsync("settings-quicklink-hotkey", window.Contents,
                () => window.RowsShown.Quicklinks is [{ Problem: var held } row] && row.Details == $"g · Ctrl+Alt+G · {Google}"
                    && held.Contains("used by another app", StringComparison.Ordinal),
                "Google's row shows its Keyword, hotkey and address, and that another app has its keys");
            // The Snippets (ADR 0021): none yet, one being added, one refused, listed, one changed, and one removed, which Undo puts back.
            window.ShowSnippets();
            await PictureAsync("settings-snippets-none", window.Contents,
                () => window.SnippetRowsShown.Count == 0 && window.SnippetTyped is null, "with none, it says how to add one");
            settings.AddSnippet("Kind regards,\nSample Person");
            await PictureAsync("settings-snippet-adding", window.Contents,
                () => window.SnippetTyped == new Snippet("", "Kind regards,\nSample Person") && window.KeyboardIn == "Name" && window.SnippetFormInSight,
                "the text copied is in the form, its name has the keyboard, and all of the form is in sight");
            CheckTabReaches("settings-snippet-adding", window.Contents);
            await OnScreenAsync("settings-snippet-on-screen", window);
            settings.CancelSnippet();
            report.Check(AddSnippets(core), "the settings pictures' core took the sample Snippets");
            settings.Refresh();
            settings.ItemHotKeysApplied(new Dictionary<string, HotKeyStatus> { ["Ctrl+Alt+A"] = HotKeyStatus.FromError(HotKeyStatus.AlreadyRegistered, "Ctrl+Alt+A") });
            window.ShowSnippets();
            await PictureAsync("settings-snippets", window.Contents,
                () => window.SnippetRowsShown is [{ Details: "addr \u00B7 Ctrl+Alt+A \u00B7 12 Example Street Kathmandu 44600 Nepal", Problem: var held }, { Name: "Meeting reply" }, { Name: "Signature", Problem: "" }]
                    && held.Contains("used by another app", StringComparison.Ordinal),
                "each Snippet shows its Keyword, hotkey and text on one line, and Address that another app has its keys");
            settings.EditSnippet("Meeting reply", atKeyword: true);
            await PictureAsync("settings-snippet-changing", window.Contents,
                () => window.SnippetTyped == SampleSnippets[1] && window.KeyboardIn == "Keyword" && window.SnippetFormInSight,
                "Meeting reply's name, text and Keyword are in the fields, its Keyword has the keyboard, and all of the form is in sight");
            settings.SaveSnippet(SampleSnippets[1] with { Keyword = "addr" });
            await PictureAsync("settings-snippet-refused", window.Contents,
                () => window.SnippetTyped is { Keyword: "addr" } && window.NoticesShown.Any(notice => notice.Contains("Address", StringComparison.Ordinal)),
                "a Keyword another Snippet has is refused with the core's reason, and what was typed stays");
            settings.CancelSnippet();
            settings.RemoveSnippet("Meeting reply");
            await PictureAsync("settings-snippet-removed", window.Contents,
                () => window.SnippetRowsShown is [_, { Name: "Meeting reply", IsRemoved: true }, _] && settings.Settings.Snippets.Count == 2,
                "the Snippet removed is said to be in its place, with Undo");
            settings.UndoRemoveSnippet();
            await PictureAsync("settings-snippet-put-back", window.Contents,
                () => window.SnippetRowsShown is [_, { Name: "Meeting reply", IsRemoved: false }, _] && settings.Settings.Snippets.SequenceEqual(SampleSnippets),
                "Undo puts it back as it was");
            // A closed list draws its own ring, not the system's.
            window.FocusKeepDays();
            await OnScreenAsync("settings-list-on-screen", window);
            window.Close();

            // First-run setup, with Alt+Space held by another app on the page that says so.
            var setupSettings = SettingsModel.Over(core, Home)!;
            var setup = new SetupModel(setupSettings, Home, new SetupSenses { IsFree = keys => !HotKeyKeys.Same(keys, "Alt+Space"), Finish = core.FinishSetup });
            var setupWindow = new SetupWindow(setup, (_, _) => null);
            setupWindow.Activate();
            await PictureAsync("setup-welcome", setupWindow.Contents,
                () => setup.Page == SetupPage.Welcome && setupWindow.KeyboardDescribed.StartsWith("Button \"Continue\"", StringComparison.Ordinal)
                    && setupWindow.WordmarkSpoken == "Ferrolight",
                "the welcome page, Continue with the keyboard and the wordmark read as Ferrolight");
            await OnScreenAsync("setup-on-screen", setupWindow);
            CheckTabReaches("setup-welcome", setupWindow.Contents);
            setup.GoForward();
            await PictureAsync("setup-hotkey", setupWindow.Contents,
                () => setup.Page == SetupPage.Hotkey && setup.HotKeyProblem is null, "the hotkey page, Alt+Space chosen");
            setup.HotKeyApplied(HotKeyStatus.FromError(HotKeyStatus.AlreadyRegistered, "Alt+Space"));
            await PictureAsync("setup-hotkey-taken", setupWindow.Contents,
                () => HotKeyKeys.Same(setup.HotKey, "Win+Alt+Space") && setup.HotKeyProblem?.Contains("Copilot or PowerToys Run", StringComparison.Ordinal) == true,
                "Alt+Space held by another app is said, and Win+Alt+Space chosen instead");
            setup.StartRecordingHotKey();
            await PictureAsync("setup-hotkey-recording", setupWindow.Contents, () => setupSettings.IsRecordingHotKey, "other keys are being recorded");
            setupSettings.CancelRecordingHotKey();
            await Task.Delay(400);
            CheckTabReaches("setup-hotkey", setupWindow.Contents);
            setup.Open(SetupPage.Files);
            await PictureAsync("setup-files", setupWindow.Contents,
                () => setupWindow.WordsShown.Contains(@"Ferrolight finds the files and folders in C:\Users\Sample and elsewhere on this PC's built-in drives by their names."), "one line says what is indexed");
            setup.ChooseFolder(@"D:\Work");
            await PictureAsync("setup-files-changed", setupWindow.Contents,
                () => setupWindow.WordsShown.Contains(@"Ferrolight finds the files and folders in D:\Work by their names."), "the folder chosen is indexed instead");
            CheckTabReaches("setup-files", setupWindow.Contents);
            setup.Open(SetupPage.Clipboard);
            await PictureAsync("setup-clipboard", setupWindow.Contents, () => !setup.CanContinue, "Continue waits for an answer");
            setup.SetKeepClipboardHistory(true);
            await PictureAsync("setup-clipboard-keep", setupWindow.Contents, () => setup.CanContinue, "keeping it shows how long, and Continue is allowed");
            setupSettings.StartRecordingHotKey(SettingKeys.ClipboardHotkey);
            await PictureAsync("setup-clipboard-hotkey-recording", setupWindow.Contents, () => !setup.CanContinue, "the clipboard history's keys are being recorded, and Continue waits");
            setupSettings.CancelRecordingHotKey();
            setupSettings.SetClipboardHotKey("Ctrl+Alt+V");
            setupSettings.ClipboardHotKeyApplied(HotKeyStatus.FromError(HotKeyStatus.AlreadyRegistered, "Ctrl+Alt+V"));
            await PictureAsync("setup-clipboard-hotkey-taken", setupWindow.Contents,
                () => setup.CanContinue && setupSettings.ClipboardHotKeyProblem == "Ctrl+Alt+V is used by another app.", "keys another app holds are said, and Continue is still allowed");
            setupSettings.ClipboardHotKeyApplied(HotKeyStatus.RegisteredAs("Ctrl+Alt+V"));
            await PictureAsync("setup-clipboard-hotkey", setupWindow.Contents, () => setup.CanContinue && setupSettings.ClipboardHotKeyProblem is null, "Ctrl+Alt+V is the clipboard history's hotkey");
            CheckTabReaches("setup-clipboard", setupWindow.Contents);
            setup.Open(SetupPage.StartAtLogin);
            await PictureAsync("setup-start-at-login", setupWindow.Contents);
            CheckTabReaches("setup-start-at-login", setupWindow.Contents);
            setup.Open(SetupPage.Done);
            await PictureAsync("setup-done", setupWindow.Contents,
                () => setup.IsFinished && setupWindow.WordsShown.Any(words => words.StartsWith("Press ", StringComparison.Ordinal)), "setup is finished, and says how to try it");
            CheckTabReaches("setup-done", setupWindow.Contents);
            setupWindow.Close();

            // "Check for updates", each state, GitHub's answers read by the core.
            var updates = new UpdateCheckWindow();
            updates.Activate();
            var release = System.Text.Encoding.UTF8.GetBytes(SampleRelease);
            foreach (var (name, screen) in new (string, UpdateCheckScreen)[]
            {
                ("checking", UpdateCheckText.Checking),
                ("up-to-date", UpdateCheckText.For(CoreLibrary.ReadLatestRelease(200, release, "0.2.0"), "0.2.0")),
                ("newer", UpdateCheckText.For(CoreLibrary.ReadLatestRelease(200, release, "0.1.0"), "0.1.0")),
                ("no-release-yet", UpdateCheckText.For(CoreLibrary.ReadLatestRelease(404, "{\"message\":\"Not Found\"}"u8, "0.1.0"), "0.1.0")),
                ("offline", UpdateCheckText.For(CoreLibrary.ReadLatestRelease(0, [], "0.1.0"), "0.1.0")),
                ("rate-limited", UpdateCheckText.For(CoreLibrary.ReadLatestRelease(403, "{\"message\":\"API rate limit exceeded for 192.0.2.1.\"}"u8, "0.1.0"), "0.1.0")),
                ("refused", UpdateCheckText.For(CoreLibrary.ReadLatestRelease(503, "<html>busy</html>"u8, "0.1.0"), "0.1.0")),
                ("unreadable", UpdateCheckText.For(CoreLibrary.ReadLatestRelease(200, "<html></html>"u8, "0.1.0"), "0.1.0")),
            })
            {
                updates.Show(screen);
                await PictureAsync($"updates-{name}", updates.Contents, () => updates.Screen.Title.Length > 0, $"says \"{screen.Title}\"");
                CheckTabReaches($"updates-{name}", updates.Contents);
            }
            await OnScreenAsync("updates-on-screen", updates);
            updates.Close();
        }
        catch (Exception exception)
        {
            report.Fail($"the settings pictures stopped: {exception}");
        }
        finally
        {
            Remove(data);
        }
    }

    /// <summary>Removes the folder at <paramref name="path"/> with everything in it, if it is there; false if it is still there.</summary>
    private static bool Remove(string path)
    {
        try
        {
            if (Directory.Exists(path))
            {
                Directory.Delete(path, recursive: true);
            }
            return true;
        }
        catch (Exception exception) when (exception is IOException or UnauthorizedAccessException)
        {
            return false;
        }
    }

    /// <summary>
    /// Opens the notification-area menu saying <paramref name="hotKeyLine"/> and
    /// <paramref name="indexLine"/> and copies it off the screen, with whether it was the window seen there.
    /// The menu holds this thread in its own loop until it closes, so a task on
    /// another thread waits for it to show, copies it and closes it; null when
    /// it never showed.
    /// </summary>
    private static async Task<(BgraImage Image, bool Seen)?> MenuPictureAsync(TrayIcon tray, nint owner, int x, int y, string hotKeyLine, string indexLine, ClipboardMenuState clipboard, bool setupDue = false, string? clipboardHotKeyLine = null)
    {
        var picture = Task.Run(async () =>
        {
            try
            {
                for (var tries = 0; tries < 50; tries++)
                {
                    await Task.Delay(100);
                    if (OpenMenus.Find() is OpenMenu menu)
                    {
                        // Past the menu's fade-in.
                        await Task.Delay(400);
                        return ((BgraImage Image, bool Seen)?)(ScreenCapture.Capture(menu.Area), WindowStyle.IsSeenAt(menu.Handle, menu.Area));
                    }
                }
                return null;
            }
            finally
            {
                OpenMenus.Close(owner);
            }
        });
        tray.ShowMenu(x, y, new TrayMenuState(hotKeyLine, () => indexLine, DownloadExchangeRates: true, QueryHistoryPaused: false, clipboard, setupDue, clipboardHotKeyLine));
        return await picture;
    }

    /// <summary>
    /// Asks the question the menu's "Forget what Ferrolight learned…" asks and
    /// copies it off the screen, with whether it was the window seen there and
    /// whether closing it answered Forget. The question holds this thread in its
    /// own loop until it is answered, so a task on another thread waits for it to
    /// show, copies it and closes it; null when it never showed.
    /// </summary>
    private static async Task<(BgraImage Image, bool Seen, bool Forgot)?> QuestionPictureAsync(nint owner)
    {
        var picture = Task.Run(async () =>
        {
            OpenDialog? found = null;
            try
            {
                for (var tries = 0; tries < 50; tries++)
                {
                    await Task.Delay(100);
                    if ((found = OpenDialogs.Find()) is { } dialog)
                    {
                        // Past the dialog's fade-in.
                        await Task.Delay(400);
                        return ((BgraImage Image, bool Seen)?)(ScreenCapture.Capture(dialog.Area), WindowStyle.IsSeenAt(dialog.Handle, dialog.Area));
                    }
                }
                return null;
            }
            finally
            {
                if (found is { } open)
                {
                    OpenDialogs.Close(open.Handle);
                }
            }
        });
        var forgot = ConfirmBox.Ask(owner, App.ForgetQuestion, App.ForgetExplanation, App.ForgetButton);
        return await picture is { } shot ? (shot.Image, shot.Seen, forgot) : null;
    }

    /// <summary>
    /// Shows <paramref name="panel"/>, waits <paramref name="settleMilliseconds"/> for Windows to draw it,
    /// and checks and saves it as seen on screen: its client area, without the window's invisible borders.
    /// </summary>
    private static async Task ShowAndSaveAsync(PanelWindow panel, PixelRect workArea, double scale, int settleMilliseconds,
        string folder, string file, (int Width, int Height) minimum, CheckReport report)
    {
        panel.ShowAt(workArea, scale);
        await Task.Delay(settleMilliseconds);
        var area = panel.ClientArea;
        var covered = !WindowStyle.IsSeenAt(panel.Handle, area);
        await CheckAndSaveAsync(folder, file, ScreenCapture.Capture(area), scale, minimum, report,
            covered ? "is not of the panel: another window covers it on screen" : null);
    }

    /// <summary>
    /// Checks one picture, unless its problem is already known, and whatever it
    /// shows writes it, so a failed one can be looked at too.
    /// </summary>
    private static async Task CheckAndSaveAsync(string folder, string file, BgraImage image, double scale,
        (int Width, int Height) minimum, CheckReport report, string? knownProblem = null, int inset = SnapshotCheck.Inset)
    {
        var problem = knownProblem ?? SnapshotCheck.Problem(image, minimum.Width, minimum.Height, inset);
        await File.WriteAllBytesAsync(Path.Combine(folder, file), await PngAsync(image, scale));
        report.Check(problem is null, problem is null ? $"{file} ({image.Width}×{image.Height})" : $"{file} {problem}");
    }

    private static async Task<byte[]> PngAsync(BgraImage image, double scale)
    {
        using var stream = new InMemoryRandomAccessStream();
        var encoder = await BitmapEncoder.CreateAsync(BitmapEncoder.PngEncoderId, stream);
        encoder.SetPixelData(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied, (uint)image.Width, (uint)image.Height, 96 * scale, 96 * scale, image.Pixels);
        await encoder.FlushAsync();
        var png = new byte[stream.Size];
        using var reader = new DataReader(stream.GetInputStreamAt(0));
        await reader.LoadAsync((uint)stream.Size);
        reader.ReadBytes(png);
        return png;
    }
}
