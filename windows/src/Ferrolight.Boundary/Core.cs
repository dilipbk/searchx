using System.Runtime.InteropServices;
using System.Text;
using Ferrolight.Boundary.Interop;

// The core's DLL is looked for beside the app and in System32, and nowhere else:
// if it were missing beside the app, Windows would otherwise go on to the current
// folder and PATH, where another file of that name could have been put.
[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.AssemblyDirectory | DllImportSearchPath.System32)]

namespace Ferrolight.Boundary;

/// <summary>The category an <see cref="Item"/> or <see cref="Result"/> belongs to: a FERROLIGHT_KIND_ code.</summary>
public enum Kind : uint
{
    App = Native.FERROLIGHT_KIND_APP,
    File = Native.FERROLIGHT_KIND_FILE,
    Folder = Native.FERROLIGHT_KIND_FOLDER,
    Answer = Native.FERROLIGHT_KIND_ANSWER,
    Clipboard = Native.FERROLIGHT_KIND_CLIPBOARD,
    Settings = Native.FERROLIGHT_KIND_SETTINGS,
    Suggestion = Native.FERROLIGHT_KIND_SUGGESTION,
    Command = Native.FERROLIGHT_KIND_COMMAND,
    WebSearch = Native.FERROLIGHT_KIND_WEB_SEARCH,
    /// <summary>A Scope offered for what is typed: its locator is the Query that narrows to it. Not an Item, so nothing is learned from it.</summary>
    Scope = Native.FERROLIGHT_KIND_SCOPE,
    /// <summary>A Quicklink of the settings: a named address, opened in the default browser or in the app it belongs to.</summary>
    Quicklink = Native.FERROLIGHT_KIND_QUICKLINK,
    /// <summary>A Snippet of the settings: a text to paste, its locator its name and its note the start of its text (ADR 0021).</summary>
    Snippet = Native.FERROLIGHT_KIND_SNIPPET,
    /// <summary>
    /// An open window of another app (ADR 0022): its name is its title, its locator where its
    /// app's icon is, its note its app's name and where it is, and its <see cref="Result.WindowId"/>
    /// its handle; one without is a notice. Never recorded.
    /// </summary>
    Window = Native.FERROLIGHT_KIND_WINDOW,
}

/// <summary>How a Query matched a Result's name: a FERROLIGHT_TIER_ code.</summary>
public enum Tier : uint
{
    ExactName = Native.FERROLIGHT_TIER_EXACT_NAME,
    NamePrefix = Native.FERROLIGHT_TIER_NAME_PREFIX,
    WordPrefix = Native.FERROLIGHT_TIER_WORD_PREFIX,
    Initials = Native.FERROLIGHT_TIER_INITIALS,
    Substring = Native.FERROLIGHT_TIER_SUBSTRING,
    Loose = Native.FERROLIGHT_TIER_LOOSE,
    /// <summary>Not matched by name, as for an answer.</summary>
    None = Native.FERROLIGHT_TIER_NONE,
}

/// <summary>One Item handed to the core: the name a Query is matched against, and where the app finds it to open it.</summary>
public readonly record struct Item(string Name, string Locator);

/// <summary>
/// One Result read back from the core, its text copied out. <see cref="Lead"/> is
/// shown before the name in a quieter style, as "Search the web for" before the
/// Query; <see cref="Note"/> is shown with it, as the web search's search engine.
/// Both are empty for an Item. <see cref="Forgettable"/> is set where what was
/// learned put it, so the selected Result can offer to forget that: first for a
/// Query because of a Pick, listed with nothing typed because it was opened
/// before, or a past Query from the Query History offered as a Suggestion.
/// An answer's <see cref="Name"/> is the text it shows, its <see cref="Copied"/>
/// text is what Enter copies, and its <see cref="Locator"/> is the Query it
/// answers; <see cref="Copied"/> is empty for everything else.
/// The core sets <see cref="IsChoosable"/>, whether Enter or a click can choose
/// it: everything but a notice, such as what <c>=</c> shows while no calculation
/// is kept. It also sets <see cref="MayShowInField"/>, whether this is an Instant
/// Answer that may be drawn in the search field after the Query, when it fits
/// there, instead of as a row: not a recalled calculation, a notice, or an answer
/// converting money at an exchange rate a week older than the others, whose note
/// is read in full in its row.
/// A clipboard entry's <see cref="Name"/> is its preview and its <see cref="Entry"/>
/// says which entry it is; <see cref="Entry"/> is null for every other Result and
/// for a clipboard notice, such as "Clipboard history is off".
/// A Quicklink's <see cref="Words"/> are the ones typed for it, shown after its
/// name and never logged, and its <see cref="Locator"/> is the address with them
/// filled in. While it waits for them, <see cref="Fill"/> is what choosing it puts
/// in the field in place of the Query ("g "), and nothing is opened. Its
/// <see cref="SavedAddress"/> is the address as the settings have it, without any
/// words, which names it there. All three are empty for every other Result.
/// An app, file, folder, settings page, Command or Snippet with a Keyword has it as its
/// <see cref="Keyword"/>, for the line under its name to start with (ADR 0020);
/// it is empty for every other Result, as a Quicklink's note has its own.
/// An open window has its handle as its <see cref="WindowId"/>; 0 for every other Result.
/// </summary>
public sealed record Result(
    string Name, string Locator, Kind Kind, Tier Tier, string Lead = "", string Note = "", bool Forgettable = false, string Copied = "",
    bool IsChoosable = true, bool MayShowInField = false, ClipboardEntry? Entry = null,
    string Words = "", string Fill = "", string SavedAddress = "", string Keyword = "", ulong WindowId = 0)
{
    /// <summary>
    /// Whether this is the same Result as <paramref name="other"/>, wherever either
    /// is listed: the same Kind at the same locator, and the same clipboard entry or window.
    /// </summary>
    public bool IsSame(Result other) => Kind == other.Kind && Locator == other.Locator && Entry?.Id == other.Entry?.Id && WindowId == other.WindowId;
}

/// <summary>
/// Which clipboard entry a Result is, as the clipboard Scope lists it: its
/// <see cref="Id"/>, which the clipboard calls take, when it was last copied,
/// the name of the app it was copied from (empty when not known), what it
/// holds, whether it is pinned, and what it is to a person. <see cref="Colour"/>
/// is the colour it names, as 0xRRGGBBAA; <see cref="HasPicture"/> is whether it
/// has a picture of its own to show in place of its type's glyph: a copied
/// image, or one image file or app alone.
/// </summary>
public sealed record ClipboardEntry(
    long Id, DateTimeOffset CopiedAt, string SourceApp, ContentKind Content, bool Pinned,
    EntryType Type = EntryType.Text, uint Colour = 0, bool HasPicture = false);

/// <summary>
/// The Scope a Query is narrowed to, for the panel to show before its field:
/// <see cref="Label"/> is its name, such as "Files", and
/// <see cref="Prefix"/> the start of the Query that names it, spaces included,
/// such as <c>"/file "</c>; the words after it are what the field holds.
/// </summary>
public sealed record ChosenScope(string Label, string Prefix);

/// <summary>
/// What a Query found: its Results in the core's order, its Completion (the
/// text that would finish the Query as the first Result's name, empty when there
/// is none), the Scope it is narrowed to, if the core names one, and the
/// Correction it was searched for as, in its place, empty when there is none
/// (ADR 0009). <see cref="Selected"/> is the position of the Result to select at
/// first: past the Scopes offered above what was found, unless nothing better was.
/// </summary>
public sealed record Found(IReadOnlyList<Result> Results, string Completion, ChosenScope? Scope, string Correction = "", int Selected = 0);

/// <summary>What the file index is doing: a FERROLIGHT_INDEX_STATE_ code.</summary>
public enum IndexState : uint
{
    /// <summary>No folder is indexed.</summary>
    Idle = Native.FERROLIGHT_INDEX_STATE_IDLE,
    /// <summary>The folder is being read, to build the index or to catch up with the disk.</summary>
    Scanning = Native.FERROLIGHT_INDEX_STATE_SCANNING,
    /// <summary>The index is in line with the disk and follows changes as they happen.</summary>
    Watching = Native.FERROLIGHT_INDEX_STATE_WATCHING,
    /// <summary>Changes cannot be followed as they happen, so the folder is read again every few minutes.</summary>
    NotWatching = Native.FERROLIGHT_INDEX_STATE_NOT_WATCHING,
}

/// <summary>What starting to index came to: a FERROLIGHT_INDEX_FOLDER_ code.</summary>
public enum IndexFolderOutcome : uint
{
    Started = Native.FERROLIGHT_INDEX_FOLDER_STARTED,
    /// <summary>The folder is not one that can be reached, or nothing in it can be indexed.</summary>
    NotAFolder = Native.FERROLIGHT_INDEX_FOLDER_NOT_A_FOLDER,
    CouldNotStart = Native.FERROLIGHT_INDEX_FOLDER_COULD_NOT_START,
}

/// <summary>
/// What the file index holds and what it is doing: its file and folder Items,
/// the folders it could not read and the names it left out as not Unicode, as
/// last counted, its state, and whether it started from a saved index.
/// </summary>
public readonly record struct IndexStatus(
    ulong Files, ulong Folders, ulong UnreadableFolders, ulong NonUnicodeNames, IndexState State, bool LoadedSavedIndex);

/// <summary>What changing a setting came to: a FERROLIGHT_SET_SETTING_ code.</summary>
public enum SetSettingOutcome : uint
{
    /// <summary>Changed, saved and applied.</summary>
    Saved = Native.FERROLIGHT_SET_SETTING_SAVED,
    UnknownKey = Native.FERROLIGHT_SET_SETTING_UNKNOWN_KEY,
    WrongType = Native.FERROLIGHT_SET_SETTING_WRONG_TYPE,
    Invalid = Native.FERROLIGHT_SET_SETTING_INVALID,
    /// <summary>The settings file is not TOML, so it was not changed.</summary>
    Damaged = Native.FERROLIGHT_SET_SETTING_DAMAGED,
    /// <summary>No data folder, or the file could not be written.</summary>
    Failed = Native.FERROLIGHT_SET_SETTING_FAILED,
}

/// <summary>A call on the core's raw handle, made through <see cref="Core.Call{T}"/>.</summary>
public unsafe delegate T CoreCall<T>(FerrolightCore* core);

/// <summary>
/// The Ferrolight core, through its C boundary (ADR 0004). A thin wrapper: it
/// checks the boundary version, converts text to and from UTF-8 and owns the
/// core's handle, and decides nothing itself. Any calls may run at the same time
/// from any threads, <see cref="Dispose"/> included: the core is freed once the
/// calls running on it have returned, and calls made after that throw
/// <see cref="ObjectDisposedException"/>.
/// </summary>
public sealed unsafe partial class Core : IDisposable
{
    /// <summary>The boundary version this code was written for; the core must report the same.</summary>
    public const uint ExpectedAbiVersion = 30;

    // Set once the loaded core was found to speak ExpectedAbiVersion. Two threads
    // that both see it unset only read the version twice.
    private static bool s_abiVersionChecked;

    // Throws where Encoding.UTF8 would write a stand-in, for a path that must stay the path it names.
    private static readonly UTF8Encoding StrictUtf8 = new(encoderShouldEmitUTF8Identifier: false, throwOnInvalidBytes: true);

    private readonly CoreHandle _handle;

    /// <summary>The boundary version the loaded core speaks.</summary>
    public static uint AbiVersion => Native.ferrolight_abi_version();

    /// <summary>The core's version, such as "0.2.0".</summary>
    /// <exception cref="InvalidOperationException">The loaded core speaks another boundary version.</exception>
    public static string Version
    {
        get
        {
            CheckAbiVersion();
            nuint len;
            var text = Native.ferrolight_version(&len);
            return Utf8.Read(text, len);
        }
    }

    /// <summary>Makes an empty core, after checking the loaded core speaks <see cref="ExpectedAbiVersion"/>.</summary>
    /// <exception cref="InvalidOperationException">The core speaks another version, or could not be made.</exception>
    public Core()
    {
        CheckAbiVersion();
        var handle = new CoreHandle(Native.ferrolight_core_new());
        if (handle.IsInvalid)
        {
            handle.Dispose();
            throw new InvalidOperationException("The Ferrolight core could not be made.");
        }
        _handle = handle;
    }

    /// <summary>
    /// Runs <paramref name="call"/> with the core's raw handle, for calls this
    /// wrapper does not cover yet. The core is not freed while it runs, even if it
    /// is disposed meanwhile; the handle must not be used once it returns.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public T Call<T>(CoreCall<T> call)
    {
        ArgumentNullException.ThrowIfNull(call);
        using var core = Hold();
        return call(core.Pointer);
    }

    /// <summary>Replaces every Item of one Kind with <paramref name="items"/>. False if the core refused them.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool ReplaceItems(Kind kind, IReadOnlyList<Item> items)
    {
        using var core = Hold();
        // Every name and locator, as UTF-8, in one buffer the Items point into.
        var lengths = new int[items.Count * 2];
        var total = 0;
        for (var i = 0; i < items.Count; i++)
        {
            lengths[2 * i] = Encoding.UTF8.GetByteCount(items[i].Name);
            lengths[2 * i + 1] = Encoding.UTF8.GetByteCount(items[i].Locator);
            total += lengths[2 * i] + lengths[2 * i + 1];
        }
        var bytes = new byte[total];
        var native = new FerrolightItem[items.Count];
        fixed (byte* start = bytes)
        fixed (FerrolightItem* first = native)
        {
            var at = 0;
            for (var i = 0; i < items.Count; i++)
            {
                Encoding.UTF8.GetBytes(items[i].Name, bytes.AsSpan(at));
                native[i].name = start + at;
                native[i].name_len = (nuint)lengths[2 * i];
                at += lengths[2 * i];
                Encoding.UTF8.GetBytes(items[i].Locator, bytes.AsSpan(at));
                native[i].locator = start + at;
                native[i].locator_len = (nuint)lengths[2 * i + 1];
                at += lengths[2 * i + 1];
            }
            return Native.ferrolight_core_replace_items(core.Pointer, (uint)kind, first, (nuint)items.Count);
        }
    }

    /// <summary>The Results for <paramref name="query"/>, at most <paramref name="limit"/> of them, in the core's order.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public IReadOnlyList<Result> Search(string query, int limit) => Find(query, limit).Results;

    /// <summary>
    /// What <paramref name="query"/> finds: at most <paramref name="limit"/>
    /// Results in the core's order, with the Completion and the Scope the core
    /// gives for it.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public Found Find(string query, int limit)
    {
        var text = Encoding.UTF8.GetBytes(query);
        FerrolightResults* results;
        // Results outlive their core, so the core is held for the search alone.
        using (var core = Hold())
        fixed (byte* start = text)
        {
            results = Native.ferrolight_core_search(core.Pointer, start, (nuint)text.Length, (nuint)Math.Max(limit, 0));
        }
        if (results == null)
        {
            return new Found([], "", null);
        }
        try
        {
            var count = Native.ferrolight_results_count(results);
            var found = new List<Result>((int)count);
            for (nuint i = 0; i < count; i++)
            {
                FerrolightResult result;
                if (!Native.ferrolight_results_get(results, i, &result))
                {
                    continue;
                }
                found.Add(Read(result));
            }
            nuint completionLength;
            var completion = Native.ferrolight_results_completion(results, &completionLength);
            nuint correctionLength;
            var correction = Native.ferrolight_results_correction(results, &correctionLength);
            nuint labelLength, wordsStart;
            var label = Native.ferrolight_results_scope(results, &labelLength, &wordsStart);
            // The words start after whole characters of the Query the core was given, so the bytes before them are its text.
            var scope = label == null || wordsStart > (nuint)text.Length
                ? null
                : new ChosenScope(Utf8.Read(label, labelLength), Encoding.UTF8.GetString(text, 0, (int)wordsStart));
            return new Found(found, Utf8.Read(completion, completionLength), scope, Utf8.Read(correction, correctionLength), (int)Native.ferrolight_results_selected(results));
        }
        finally
        {
            Native.ferrolight_results_free(results);
        }
    }

    /// <summary>
    /// What to do when <paramref name="hotkey"/>, one the settings give an Item, a
    /// Quicklink or a Snippet, is pressed in any app: the one Result to choose as if Enter were
    /// pressed on it, or a notice that names an Item that is gone, which cannot be
    /// chosen; null when nothing has those keys (ADR 0020). Once it is opened, tell
    /// <see cref="RecordPick"/> with an empty Query, which counts it as a use.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public Result? Pressed(string hotkey)
    {
        var text = Encoding.UTF8.GetBytes(hotkey);
        FerrolightResults* results;
        using (var core = Hold())
        fixed (byte* start = text)
        {
            results = Native.ferrolight_core_hotkey(core.Pointer, start, (nuint)text.Length);
        }
        try
        {
            FerrolightResult result;
            return Native.ferrolight_results_get(results, 0, &result) ? Read(result) : null;
        }
        finally
        {
            Native.ferrolight_results_free(results);
        }
    }

    /// <summary>The Result the core described, its text copied.</summary>
    private static Result Read(in FerrolightResult result) => new(
        Utf8.Read(result.name, result.name_len),
        Utf8.Read(result.locator, result.locator_len),
        (Kind)result.kind,
        (Tier)result.tier,
        Utf8.Read(result.lead, result.lead_len),
        Utf8.Read(result.note, result.note_len),
        result.forgettable,
        Utf8.Read(result.copied, result.copied_len),
        result.choosable,
        result.may_show_in_field,
        result.entry_id == 0
            ? null
            : new ClipboardEntry(
                result.entry_id,
                DateTimeOffset.FromUnixTimeMilliseconds(result.copied_at_ms),
                Utf8.Read(result.source_app, result.source_app_len),
                (ContentKind)result.content_kind,
                result.pinned,
                (EntryType)result.entry_type,
                result.colour,
                result.has_picture),
        Utf8.Read(result.words, result.words_len),
        Utf8.Read(result.fill, result.fill_len),
        Utf8.Read(result.saved_address, result.saved_address_len),
        Utf8.Read(result.keyword, result.keyword_len),
        result.window_id);

    /// <summary>
    /// Tells the core <paramref name="result"/> was chosen for <paramref name="query"/>, so it
    /// learns from it. The core takes apps, files, folders, settings pages, Quicklinks,
    /// Snippets and Commands, and refuses anything else, returning false. It also returns false
    /// when what it learned could not be saved in the data folder; it is still
    /// used until the core is freed.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool RecordPick(string query, Result result) =>
        WithUtf8(query, result.Locator, (core, queryStart, queryLength, locatorStart, locatorLength) =>
            Native.ferrolight_core_record_pick(core, queryStart, queryLength, (uint)result.Kind, locatorStart, locatorLength));

    /// <summary>
    /// Tells the core where the person's own folders are, such as Documents, which
    /// may have been moved out of the home folder: while the settings index the
    /// home folder, the next <see cref="IndexFolders"/> indexes them too. A folder
    /// whose name has no UTF-8 form is left out.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool SetOwnFolders(IEnumerable<string> folders) =>
        WithList(folders.Select(StrictUtf8Bytes).OfType<byte[]>().ToArray(), Native.ferrolight_core_set_own_folders);

    /// <summary>
    /// Tells the core where the PC's built-in drives are, and any other place on it
    /// the person keeps files outside the home folder: while the settings index the
    /// home folder and <c>files.built_in_drives</c> is on, the next
    /// <see cref="IndexFolders"/> indexes them too, without Windows' and programs'
    /// own folders. One whose path has no UTF-8 form is left out.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool SetDrives(IEnumerable<string> drives) =>
        WithList(drives.Select(StrictUtf8Bytes).OfType<byte[]>().ToArray(), Native.ferrolight_core_set_drives);

    /// <summary>
    /// Starts indexing the folders the settings name, with <paramref name="home"/>
    /// as the person's home folder (by default the whole of it), saving the index
    /// in <paramref name="dataDirectory"/> and loading the one saved there. What is
    /// skipped is decided by the core. May wait for a saved index to load, so call
    /// it off the interface's thread; the rest happens in the background. A folder
    /// whose name has no UTF-8 form (a lone surrogate) is refused rather than
    /// written with a stand-in, which would name another folder: the home folder
    /// as <see cref="IndexFolderOutcome.NotAFolder"/>, the data folder as
    /// <see cref="IndexFolderOutcome.CouldNotStart"/>, as the core itself answers
    /// for a data folder that is not UTF-8.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public IndexFolderOutcome IndexFolders(string home, string dataDirectory)
    {
        if (StrictUtf8Bytes(home) is not { } homeBytes)
        {
            return IndexFolderOutcome.NotAFolder;
        }
        if (StrictUtf8Bytes(dataDirectory) is not { } dataBytes)
        {
            return IndexFolderOutcome.CouldNotStart;
        }
        using var core = Hold();
        fixed (byte* homeStart = homeBytes)
        fixed (byte* dataStart = dataBytes)
        {
            return (IndexFolderOutcome)Native.ferrolight_core_index_folders(core.Pointer, homeStart, (nuint)homeBytes.Length, dataStart, (nuint)dataBytes.Length);
        }
    }

    /// <summary>What the file index holds and what it is doing. Quick enough to call often.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public IndexStatus IndexStatus()
    {
        using var core = Hold();
        FerrolightIndexStatus status;
        if (!Native.ferrolight_core_index_status(core.Pointer, &status))
        {
            return default;
        }
        return new IndexStatus(
            status.files, status.folders, status.unreadable_folders, status.non_unicode_names,
            (IndexState)status.state, status.loaded_saved_index);
    }

    /// <summary>
    /// Saves the file index in its data folder now; false if no folder is indexed
    /// or it could not be written. Waits while a whole reading is going on, so
    /// call it off the interface's thread.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool SaveIndex()
    {
        using var core = Hold();
        return Native.ferrolight_core_save_index(core.Pointer);
    }

    /// <summary>
    /// Keeps the core's settings and what it learns from what is chosen in
    /// <paramref name="folder"/>, loading what is saved there, so it survives a
    /// restart. False, changing nothing, if <paramref name="folder"/> is empty or
    /// has no UTF-8 form (a lone surrogate), rather than keeping it in a folder of
    /// another name. A folder that cannot be written is not refused here: saving
    /// there fails later, and <see cref="RecordPick"/> then returns false.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool SetDataDirectory(string folder) =>
        StrictUtf8Bytes(folder) is { } bytes && WithBytes(bytes, Native.ferrolight_core_set_data_directory);

    /// <summary>
    /// Forgets what put <paramref name="result"/> where it is among the Results for
    /// <paramref name="query"/>: for an Item and a Query, its Pick for that Query,
    /// leaving the Frecency it added; with nothing typed, everything learned about
    /// the Item; for a past Query offered as a Suggestion, that Query, taken out of
    /// the Query History. False if there was nothing to forget, or if the change
    /// could not be saved (it then holds until the core is freed).
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool Forget(string query, Result result) =>
        WithUtf8(query, result.Locator, (core, queryStart, queryLength, locatorStart, locatorLength) =>
            Native.ferrolight_core_forget(core, queryStart, queryLength, (uint)result.Kind, locatorStart, locatorLength));

    /// <summary>
    /// Records that <paramref name="answer"/> was copied for the calculation
    /// <paramref name="query"/>, so the Query <c>=</c> recalls it, newest first.
    /// False, keeping nothing, without a data folder, for a blank or overlong
    /// Query or answer, or if it could not be saved.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool RecordCalculation(string query, string answer) =>
        WithUtf8(query, answer, Native.ferrolight_core_record_calculation);

    /// <summary>Forgets every recorded calculation. False if that could not be saved.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool ClearCalculations()
    {
        using var core = Hold();
        return Native.ferrolight_core_clear_calculations(core.Pointer);
    }

    /// <summary>Forgets every Query in the Query History, so none is offered as a Suggestion. False if that could not be saved.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool ClearQueryHistory()
    {
        using var core = Hold();
        return Native.ferrolight_core_clear_query_history(core.Pointer);
    }

    /// <summary>
    /// Whether recording Queries in the Query History is paused. Queries kept
    /// before are still offered as Suggestions while it is.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool QueryHistoryPaused
    {
        get
        {
            using var core = Hold();
            return Native.ferrolight_core_query_history_paused(core.Pointer);
        }
    }

    /// <summary>
    /// Pauses recording Queries, or takes it up again; the choice is kept with
    /// the history. False if it could not be saved: it then holds until the core
    /// is freed.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool SetQueryHistoryPaused(bool paused)
    {
        using var core = Hold();
        return Native.ferrolight_core_set_query_history_paused(core.Pointer, paused);
    }

    /// <summary>
    /// Tells the core the region Windows is set to, as two letters such as "NP",
    /// so a currency name several countries share, such as "rs", is read as
    /// that region's. Empty clears it. False, changing nothing, for anything
    /// that is not two ASCII letters, such as "419".
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool SetRegion(string region) => WithUtf8(region, Native.ferrolight_core_set_region);

    /// <summary>The one address the exchange rates are downloaded from (ADR 0006).</summary>
    /// <exception cref="InvalidOperationException">The loaded core speaks another boundary version.</exception>
    public static string ExchangeRatesUrl
    {
        get
        {
            CheckAbiVersion();
            nuint len;
            var text = Native.ferrolight_exchange_rates_url(&len);
            return Utf8.Read(text, len);
        }
    }

    /// <summary>
    /// Whether the app should download the exchange rates now: there is a data
    /// folder, the settings allow it, and the rates held are missing or a day
    /// old. The core decides; the app only asks. Quick.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool ExchangeRatesDue()
    {
        using var core = Hold();
        return Native.ferrolight_core_exchange_rates_due(core.Pointer);
    }

    /// <summary>
    /// Hands the core the body of a response from <see cref="ExchangeRatesUrl"/>,
    /// downloaded just now. True once the rates are saved and used; false, keeping
    /// the rates held before, if they are not exchange rates or could not be saved.
    /// Writes a file, so call it off the interface's thread.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool AcceptExchangeRates(ReadOnlySpan<byte> response)
    {
        using var core = Hold();
        fixed (byte* start = response)
        {
            return Native.ferrolight_core_accept_exchange_rates(core.Pointer, start, (nuint)response.Length);
        }
    }

    /// <summary>
    /// The true-or-false setting <paramref name="key"/>, such as
    /// "privacy.download_exchange_rates", as the core holds it now; null without
    /// a data folder, or if <paramref name="key"/> is no such setting.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool? SettingBool(string key) =>
        WithUtf8<bool?>(key, (core, keyStart, keyLength) =>
        {
            var settings = Native.ferrolight_core_settings(core);
            if (settings == null)
            {
                return null;
            }
            try
            {
                bool value;
                return Native.ferrolight_settings_bool(settings, keyStart, keyLength, &value) ? value : null;
            }
            finally
            {
                Native.ferrolight_settings_free(settings);
            }
        });

    /// <summary>Changes the true-or-false setting <paramref name="key"/> to <paramref name="value"/> and saves it. Writes a small file.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public SetSettingOutcome SetSetting(string key, bool value) =>
        (SetSettingOutcome)WithUtf8(key, (core, keyStart, keyLength) =>
            Native.ferrolight_core_set_setting_bool(core, keyStart, keyLength, value));

    /// <summary>
    /// The number setting <paramref name="key"/>, such as "clipboard.keep_days",
    /// as the core holds it now; null without a data folder, or if
    /// <paramref name="key"/> is no such setting.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public uint? SettingNumber(string key) =>
        WithUtf8<uint?>(key, (core, keyStart, keyLength) =>
        {
            var settings = Native.ferrolight_core_settings(core);
            if (settings == null)
            {
                return null;
            }
            try
            {
                uint value;
                return Native.ferrolight_settings_number(settings, keyStart, keyLength, &value) ? value : null;
            }
            finally
            {
                Native.ferrolight_settings_free(settings);
            }
        });

    /// <summary>Changes the number setting <paramref name="key"/> to <paramref name="value"/> and saves it. Writes a small file.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public SetSettingOutcome SetSetting(string key, uint value) =>
        (SetSettingOutcome)WithUtf8(key, (core, keyStart, keyLength) =>
            Native.ferrolight_core_set_setting_number(core, keyStart, keyLength, value));

    /// <summary>
    /// The text setting <paramref name="key"/>, such as "web.search_engine", as the
    /// core holds it now, a choice as written in the file ("duckduckgo"); null
    /// without a data folder, or if <paramref name="key"/> is no text setting.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public string? SettingText(string key) =>
        WithUtf8<string?>(key, (core, keyStart, keyLength) =>
        {
            var settings = Native.ferrolight_core_settings(core);
            if (settings == null)
            {
                return null;
            }
            try
            {
                nuint length;
                var text = Native.ferrolight_settings_text(settings, keyStart, keyLength, &length);
                return text == null ? null : Utf8.Read(text, length);
            }
            finally
            {
                Native.ferrolight_settings_free(settings);
            }
        });

    /// <summary>Changes the text setting <paramref name="key"/> to <paramref name="value"/> and saves it. Writes a small file.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public SetSettingOutcome SetSetting(string key, string value) =>
        (SetSettingOutcome)WithUtf8(key, value, Native.ferrolight_core_set_setting_text);

    /// <summary>Forgets everything learned from what was chosen. False if that could not be saved.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool ForgetLearned()
    {
        using var core = Hold();
        return Native.ferrolight_core_forget_learned(core.Pointer);
    }

    /// <summary>
    /// Frees the core once no call is running on it: at once if none is, otherwise
    /// when the last one returns, on its thread. Freeing stops any indexing and saves
    /// the index if it changed, which can take a while. A core that is never
    /// disposed is freed when it is collected, but not when the process exits, so
    /// the app disposes it before quitting.
    /// </summary>
    public void Dispose() => _handle.Dispose();

    /// <summary>Holds the core so it is not freed until the hold is disposed.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    private CoreHold Hold()
    {
        ObjectDisposedException.ThrowIf(_handle.IsClosed, this);
        return new CoreHold(_handle);
    }

    /// <summary>A call on the core's raw handle with one text as UTF-8 bytes and their length.</summary>
    private delegate T TextCall<T>(FerrolightCore* core, byte* text, nuint length);

    /// <summary>A call on the core's raw handle with two texts, each as UTF-8 bytes and their length.</summary>
    private delegate T TextsCall<T>(FerrolightCore* core, byte* first, nuint firstLength, byte* second, nuint secondLength);

    /// <summary><paramref name="text"/> as UTF-8, or null if it has no UTF-8 form (a lone surrogate).</summary>
    private static byte[]? StrictUtf8Bytes(string text)
    {
        try
        {
            return StrictUtf8.GetBytes(text);
        }
        catch (EncoderFallbackException)
        {
            return null;
        }
    }

    /// <summary>Runs <paramref name="call"/> with the core held and <paramref name="text"/> as UTF-8, both valid only while it runs.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    private T WithUtf8<T>(string text, TextCall<T> call) => WithBytes(Encoding.UTF8.GetBytes(text), call);

    /// <summary>Runs <paramref name="call"/> with the core held and <paramref name="bytes"/> pinned, both valid only while it runs.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    private T WithBytes<T>(byte[] bytes, TextCall<T> call)
    {
        using var core = Hold();
        fixed (byte* start = bytes)
        {
            return call(core.Pointer, start, (nuint)bytes.Length);
        }
    }

    /// <summary>Runs <paramref name="call"/> with the core held and <paramref name="first"/> and <paramref name="second"/> as UTF-8, all valid only while it runs.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    private T WithUtf8<T>(string first, string second, TextsCall<T> call)
    {
        var firstBytes = Encoding.UTF8.GetBytes(first);
        var secondBytes = Encoding.UTF8.GetBytes(second);
        using var core = Hold();
        fixed (byte* firstStart = firstBytes)
        fixed (byte* secondStart = secondBytes)
        {
            return call(core.Pointer, firstStart, (nuint)firstBytes.Length, secondStart, (nuint)secondBytes.Length);
        }
    }

    /// <summary>Throws unless the loaded core speaks <see cref="ExpectedAbiVersion"/>; the header asks for this before any other call.</summary>
    private static void CheckAbiVersion()
    {
        if (s_abiVersionChecked)
        {
            return;
        }
        var version = AbiVersion;
        if (version != ExpectedAbiVersion)
        {
            throw new InvalidOperationException(
                $"The Ferrolight core speaks boundary version {version}, but this app was written for {ExpectedAbiVersion}.");
        }
        s_abiVersionChecked = true;
    }

    /// <summary>
    /// Owns one core and frees it exactly once, when it is closed (by
    /// <see cref="Dispose"/>, or by being collected) and no <see cref="CoreHold"/> is
    /// left on it.
    /// </summary>
    private sealed class CoreHandle : SafeHandle
    {
        public CoreHandle(FerrolightCore* core)
            : base(IntPtr.Zero, ownsHandle: true)
        {
            SetHandle((IntPtr)core);
        }

        public override bool IsInvalid => handle == IntPtr.Zero;

        protected override bool ReleaseHandle()
        {
            Native.ferrolight_core_free((FerrolightCore*)handle);
            return true;
        }
    }

    /// <summary>A hold on a core for the length of one call; see <see cref="Core.Hold()"/>.</summary>
    private readonly ref struct CoreHold
    {
        private readonly CoreHandle _handle;

        /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
        public CoreHold(CoreHandle handle)
        {
            var added = false;
            handle.DangerousAddRef(ref added);
            _handle = handle;
            Pointer = (FerrolightCore*)handle.DangerousGetHandle();
        }

        /// <summary>The core, valid until this hold is disposed.</summary>
        public FerrolightCore* Pointer { get; }

        public void Dispose() => _handle.DangerousRelease();
    }

    /// <summary>
    /// Reads the settings file again, as after it was edited in a text editor, and
    /// applies it. False without a data folder. Reads a small file.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool ReloadSettings()
    {
        using var core = Hold();
        return Native.ferrolight_core_reload_settings(core.Pointer);
    }

    /// <summary>
    /// Where the core keeps its settings file, for following it when it is
    /// edited by hand; null without a data folder.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public string? SettingsPath
    {
        get
        {
            using var core = Hold();
            var settings = Native.ferrolight_core_settings(core.Pointer);
            if (settings == null)
            {
                return null;
            }
            try
            {
                nuint length;
                var path = Native.ferrolight_settings_path(settings, &length);
                return Utf8.Read(path, length);
            }
            finally
            {
                Native.ferrolight_settings_free(settings);
            }
        }
    }
}

/// <summary>Text crossing the boundary: UTF-8 pointer and length pairs, never NUL-terminated.</summary>
public static unsafe class Utf8
{
    /// <summary>Copies <paramref name="len"/> bytes of UTF-8 at <paramref name="text"/> into a string; null reads as empty.</summary>
    public static string Read(byte* text, nuint len) =>
        text == null || len == 0 ? string.Empty : Encoding.UTF8.GetString(text, checked((int)len));
}
