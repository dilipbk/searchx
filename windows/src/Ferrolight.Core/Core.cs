using System.Text;
using Ferrolight.Core.Interop;

namespace Ferrolight.Core;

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
/// Both are empty for an Item.
/// </summary>
public sealed record Result(string Name, string Locator, Kind Kind, Tier Tier, string Lead = "", string Note = "")
{
    /// <summary>Whether this is the same Result as <paramref name="other"/>, wherever either is listed: the same Kind at the same locator.</summary>
    public bool IsSame(Result other) => Kind == other.Kind && Locator == other.Locator;
}

/// <summary>
/// The Ferrolight core, through its C boundary (ADR 0004). A thin wrapper: it
/// converts text to and from UTF-8 and owns the handles, and decides nothing
/// itself. Any calls may run at the same time from any threads, except
/// <see cref="Dispose"/>, which needs the core to itself.
/// </summary>
public sealed unsafe class Core : IDisposable
{
    /// <summary>The boundary version this code was written for; the core must report the same.</summary>
    public const uint ExpectedAbiVersion = 16;

    private FerrolightCore* _handle;

    /// <summary>The boundary version the loaded core speaks.</summary>
    public static uint AbiVersion => Native.ferrolight_abi_version();

    /// <summary>The core's version, such as "0.2.0".</summary>
    public static string Version
    {
        get
        {
            nuint len;
            var text = Native.ferrolight_version(&len);
            return Utf8.Read(text, len);
        }
    }

    /// <summary>Makes an empty core, after checking the loaded core speaks <see cref="ExpectedAbiVersion"/>.</summary>
    /// <exception cref="InvalidOperationException">The core speaks another version, or could not be made.</exception>
    public Core()
    {
        var version = AbiVersion;
        if (version != ExpectedAbiVersion)
        {
            throw new InvalidOperationException(
                $"The Ferrolight core speaks boundary version {version}, but this app was written for {ExpectedAbiVersion}.");
        }
        _handle = Native.ferrolight_core_new();
        if (_handle == null)
        {
            throw new InvalidOperationException("The Ferrolight core could not be made.");
        }
    }

    /// <summary>The raw handle, for calls this wrapper does not cover yet. Valid until disposed.</summary>
    public FerrolightCore* Handle
    {
        get
        {
            ObjectDisposedException.ThrowIf(_handle == null, this);
            return _handle;
        }
    }

    /// <summary>Replaces every Item of one Kind with <paramref name="items"/>. False if the core refused them.</summary>
    public bool ReplaceItems(Kind kind, IReadOnlyList<Item> items)
    {
        var core = Handle;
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
            return Native.ferrolight_core_replace_items(core, (uint)kind, first, (nuint)items.Count);
        }
    }

    /// <summary>The Results for <paramref name="query"/>, at most <paramref name="limit"/> of them, in the core's order.</summary>
    public IReadOnlyList<Result> Search(string query, int limit)
    {
        var core = Handle;
        var text = Encoding.UTF8.GetBytes(query);
        FerrolightResults* results;
        fixed (byte* start = text)
        {
            results = Native.ferrolight_core_search(core, start, (nuint)text.Length, (nuint)Math.Max(limit, 0));
        }
        if (results == null)
        {
            return [];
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
                found.Add(new Result(
                    Utf8.Read(result.name, result.name_len),
                    Utf8.Read(result.locator, result.locator_len),
                    (Kind)result.kind,
                    (Tier)result.tier,
                    Utf8.Read(result.lead, result.lead_len),
                    Utf8.Read(result.note, result.note_len)));
            }
            return found;
        }
        finally
        {
            Native.ferrolight_results_free(results);
        }
    }

    /// <summary>
    /// Tells the core <paramref name="result"/> was chosen for <paramref name="query"/>, so it
    /// learns from it. The core takes apps, files, folders, settings pages and
    /// Commands, and refuses anything else, returning false.
    /// </summary>
    public bool RecordPick(string query, Result result)
    {
        var core = Handle;
        var queryBytes = Encoding.UTF8.GetBytes(query);
        var locatorBytes = Encoding.UTF8.GetBytes(result.Locator);
        fixed (byte* queryStart = queryBytes)
        fixed (byte* locatorStart = locatorBytes)
        {
            return Native.ferrolight_core_record_pick(
                core, queryStart, (nuint)queryBytes.Length, (uint)result.Kind, locatorStart, (nuint)locatorBytes.Length);
        }
    }

    /// <summary>Frees the core. The caller makes sure no other call on it is running.</summary>
    public void Dispose()
    {
        var handle = _handle;
        _handle = null;
        Native.ferrolight_core_free(handle);
    }
}

/// <summary>Text crossing the boundary: UTF-8 pointer and length pairs, never NUL-terminated.</summary>
public static unsafe class Utf8
{
    /// <summary>Copies <paramref name="len"/> bytes of UTF-8 at <paramref name="text"/> into a string; null reads as empty.</summary>
    public static string Read(byte* text, nuint len) =>
        text == null || len == 0 ? string.Empty : Encoding.UTF8.GetString(text, checked((int)len));
}
