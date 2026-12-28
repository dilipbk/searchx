using System.Text;
using Ferrolight.Boundary.Interop;

namespace Ferrolight.Boundary;

/// <summary>What a clipboard entry holds: a FERROLIGHT_CONTENT_ code.</summary>
public enum ContentKind : uint
{
    /// <summary>Nothing: every Result that is not a clipboard entry, and a concealed copy whose content was not read.</summary>
    None = Native.FERROLIGHT_CONTENT_NONE,
    Text = Native.FERROLIGHT_CONTENT_TEXT,
    /// <summary>Text with formatting: its plain form, which is listed and searched, with its HTML and RTF forms.</summary>
    RichText = Native.FERROLIGHT_CONTENT_RICH_TEXT,
    Image = Native.FERROLIGHT_CONTENT_IMAGE,
    /// <summary>Copied files and folders, by their full paths.</summary>
    Files = Native.FERROLIGHT_CONTENT_FILES,
}

/// <summary>What a clipboard entry is to a person, for the icon beside it: a FERROLIGHT_ENTRY_ code.</summary>
public enum EntryType : uint
{
    Text = Native.FERROLIGHT_ENTRY_TEXT,
    /// <summary>One web or other address and nothing else.</summary>
    Link = Native.FERROLIGHT_ENTRY_LINK,
    /// <summary>One email address and nothing else.</summary>
    Email = Native.FERROLIGHT_ENTRY_EMAIL,
    /// <summary>One colour and nothing else: <see cref="ClipboardEntry.Colour"/>.</summary>
    Colour = Native.FERROLIGHT_ENTRY_COLOUR,
    /// <summary>Text that looks like code: a guess.</summary>
    Code = Native.FERROLIGHT_ENTRY_CODE,
    /// <summary>A copied image, or image files.</summary>
    Image = Native.FERROLIGHT_ENTRY_IMAGE,
    Video = Native.FERROLIGHT_ENTRY_VIDEO,
    Audio = Native.FERROLIGHT_ENTRY_AUDIO,
    Document = Native.FERROLIGHT_ENTRY_DOCUMENT,
    Folder = Native.FERROLIGHT_ENTRY_FOLDER,
    Archive = Native.FERROLIGHT_ENTRY_ARCHIVE,
    App = Native.FERROLIGHT_ENTRY_APP,
    /// <summary>A file of any other type, or files of several.</summary>
    File = Native.FERROLIGHT_ENTRY_FILE,
}

/// <summary>How an image's bytes are encoded: a FERROLIGHT_IMAGE_ code.</summary>
public enum ImageFormat : uint
{
    Png = Native.FERROLIGHT_IMAGE_PNG,
    Tiff = Native.FERROLIGHT_IMAGE_TIFF,
    Jpeg = Native.FERROLIGHT_IMAGE_JPEG,
    Gif = Native.FERROLIGHT_IMAGE_GIF,
    Heic = Native.FERROLIGHT_IMAGE_HEIC,
    Bmp = Native.FERROLIGHT_IMAGE_BMP,
}

/// <summary>What opening the clipboard history came to: a FERROLIGHT_OPEN_CLIPBOARD_ code.</summary>
public enum OpenClipboardOutcome : uint
{
    Opened = Native.FERROLIGHT_OPEN_CLIPBOARD_OPENED,
    /// <summary>The history in the folder was made with another key. Nothing was changed.</summary>
    WrongKey = Native.FERROLIGHT_OPEN_CLIPBOARD_WRONG_KEY,
    /// <summary>The folder holds files that are not a history this version can read. Nothing was changed.</summary>
    Damaged = Native.FERROLIGHT_OPEN_CLIPBOARD_DAMAGED,
    /// <summary>A key that is not 32 bytes, or a folder that could not be read or written.</summary>
    Failed = Native.FERROLIGHT_OPEN_CLIPBOARD_FAILED,
}

/// <summary>What recording a copy came to: a FERROLIGHT_RECORD_CLIPBOARD_ code.</summary>
public enum RecordClipboardOutcome : uint
{
    /// <summary>Kept: it is the newest entry now.</summary>
    Added = Native.FERROLIGHT_RECORD_CLIPBOARD_ADDED,
    /// <summary>The same content was kept already: that entry is the newest now, with the new time.</summary>
    MovedToTop = Native.FERROLIGHT_RECORD_CLIPBOARD_MOVED_TO_TOP,
    /// <summary>Not kept: marked as concealed, as password managers mark passwords.</summary>
    Concealed = Native.FERROLIGHT_RECORD_CLIPBOARD_CONCEALED,
    /// <summary>Not kept: marked as transient, to be pasted once and not remembered.</summary>
    Transient = Native.FERROLIGHT_RECORD_CLIPBOARD_TRANSIENT,
    /// <summary>Not kept: recording is paused.</summary>
    Paused = Native.FERROLIGHT_RECORD_CLIPBOARD_PAUSED,
    /// <summary>Not kept: it holds no text, no image bytes and no files.</summary>
    Empty = Native.FERROLIGHT_RECORD_CLIPBOARD_EMPTY,
    /// <summary>Not kept: text over 1 MiB, or an image over 20 MiB.</summary>
    TooLarge = Native.FERROLIGHT_RECORD_CLIPBOARD_TOO_LARGE,
    /// <summary>Not kept: the pinned entries alone leave no room within 5,000 entries and 1 GiB.</summary>
    Full = Native.FERROLIGHT_RECORD_CLIPBOARD_FULL,
    /// <summary>Not kept: no history is open, as while the person keeps none.</summary>
    Off = Native.FERROLIGHT_RECORD_CLIPBOARD_OFF,
    /// <summary>Not kept: a format the core does not know, a time it cannot hold, or the history could not be written.</summary>
    Failed = Native.FERROLIGHT_RECORD_CLIPBOARD_FAILED,
}

/// <summary>
/// Something copied: what the app hands to <see cref="Core.RecordClipboard"/>,
/// and what <see cref="Core.ClipboardEntry"/> gives back of a kept entry.
/// <see cref="Text"/> is the text, or rich text's plain form, which is listed
/// and searched; <see cref="Html"/> and <see cref="Rtf"/> are rich text's other
/// forms and <see cref="Image"/> an image's encoded bytes, each kept byte for
/// byte; <see cref="Paths"/> are copied files' and folders' full paths. What
/// <see cref="Content"/> does not use is empty. A copy marked
/// <see cref="Concealed"/> or <see cref="Transient"/> is never kept, so its
/// content need not be read: <see cref="ContentKind.None"/> with nothing else
/// set will do.
/// </summary>
public sealed record Copied(ContentKind Content)
{
    public string Text { get; init; } = "";
    public byte[]? Html { get; init; }
    public byte[]? Rtf { get; init; }
    public byte[]? Image { get; init; }
    public ImageFormat ImageFormat { get; init; }
    /// <summary>An image's width in pixels; 0 when not known.</summary>
    public uint ImageWidth { get; init; }
    /// <summary>An image's height in pixels; 0 when not known.</summary>
    public uint ImageHeight { get; init; }
    public IReadOnlyList<string> Paths { get; init; } = [];
    /// <summary>The app it was copied from: a stable identifier, such as its program's full path; empty when not known.</summary>
    public string SourceAppId { get; init; } = "";
    /// <summary>The app it was copied from: its name as the person sees it; empty when not known.</summary>
    public string SourceAppName { get; init; } = "";
    public DateTimeOffset CopiedAt { get; init; }
    public bool Concealed { get; init; }
    public bool Transient { get; init; }
}

public sealed unsafe partial class Core
{
    /// <summary>How many bytes the clipboard history's key has.</summary>
    public const int ClipboardKeyLength = 32;

    /// <summary>
    /// Opens the clipboard history kept in <paramref name="dataDirectory"/> with
    /// <paramref name="key"/> (<see cref="ClipboardKeyLength"/> bytes), making an
    /// empty one if there is none, after closing any open before, whatever this
    /// returns. The core keeps only keys derived from it; the caller wipes its
    /// own copy. On <see cref="OpenClipboardOutcome.WrongKey"/> or
    /// <see cref="OpenClipboardOutcome.Damaged"/>, <see cref="EraseClipboard"/>
    /// and opening again starts over. Reads the whole history's list, so call it
    /// off the interface's thread.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public OpenClipboardOutcome OpenClipboard(string dataDirectory, ReadOnlySpan<byte> key)
    {
        if (StrictBytes(dataDirectory) is not byte[] folder)
        {
            return OpenClipboardOutcome.Failed;
        }
        // The core overwrites the key it is given, so it gets a copy, wiped here too.
        var copy = key.ToArray();
        try
        {
            using var core = Hold();
            fixed (byte* folderStart = folder)
            fixed (byte* keyStart = copy)
            {
                return (OpenClipboardOutcome)Native.ferrolight_core_open_clipboard(
                    core.Pointer, folderStart, (nuint)folder.Length, keyStart, (nuint)copy.Length);
            }
        }
        finally
        {
            Array.Clear(copy);
        }
    }

    /// <summary>
    /// Closes the clipboard history, as when the person turns it off: nothing is
    /// recorded or listed until it is opened again, and what it holds stays on
    /// disk, encrypted, for then.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool CloseClipboard()
    {
        using var core = Hold();
        return Native.ferrolight_core_close_clipboard(core.Pointer);
    }

    /// <summary>
    /// Closes the clipboard history and deletes the one kept in
    /// <paramref name="dataDirectory"/>, every entry in it, so the next opening
    /// there starts an empty one, with any key; other files there are left. For
    /// a history whose key is lost or that is damaged. True once deleted, also
    /// when there was none.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool EraseClipboard(string dataDirectory) =>
        StrictBytes(dataDirectory) is byte[] folder && WithBytes(folder, Native.ferrolight_core_erase_clipboard);

    /// <summary>
    /// Records <paramref name="copied"/> in the open history; the core decides
    /// whether it is kept. On <see cref="RecordClipboardOutcome.Added"/> or
    /// <see cref="RecordClipboardOutcome.MovedToTop"/>, <paramref name="entryId"/>
    /// is its entry's id; otherwise 0. Writes the history, so call it off the
    /// interface's thread.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public RecordClipboardOutcome RecordClipboard(Copied copied, out long entryId)
    {
        ArgumentNullException.ThrowIfNull(copied);
        // Every text and byte form, in one buffer the copy points into.
        var text = Encoding.UTF8.GetBytes(copied.Text);
        var appId = Encoding.UTF8.GetBytes(copied.SourceAppId);
        var appName = Encoding.UTF8.GetBytes(copied.SourceAppName);
        var paths = copied.Paths.Select(Encoding.UTF8.GetBytes).ToArray();
        byte[][] parts = [text, copied.Html ?? [], copied.Rtf ?? [], copied.Image ?? [], appId, appName, .. paths];
        var bytes = new byte[parts.Sum(part => part.Length)];
        var starts = new int[parts.Length];
        for (int i = 0, at = 0; i < parts.Length; at += parts[i].Length, i++)
        {
            starts[i] = at;
            parts[i].CopyTo(bytes, at);
        }
        var nativePaths = new FerrolightText[paths.Length];
        long id = 0;
        RecordClipboardOutcome outcome;
        using (var core = Hold())
        fixed (byte* start = bytes)
        fixed (FerrolightText* firstPath = nativePaths)
        {
            for (var i = 0; i < paths.Length; i++)
            {
                nativePaths[i].text = start + starts[6 + i];
                nativePaths[i].len = (nuint)paths[i].Length;
            }
            var native = new FerrolightCopied
            {
                content_kind = (uint)copied.Content,
                text = start + starts[0],
                text_len = (nuint)text.Length,
                html = copied.Html is null ? null : start + starts[1],
                html_len = (nuint)(copied.Html?.Length ?? 0),
                rtf = copied.Rtf is null ? null : start + starts[2],
                rtf_len = (nuint)(copied.Rtf?.Length ?? 0),
                image = copied.Image is null ? null : start + starts[3],
                image_len = (nuint)(copied.Image?.Length ?? 0),
                image_format = (uint)copied.ImageFormat,
                image_width = copied.ImageWidth,
                image_height = copied.ImageHeight,
                paths = paths.Length == 0 ? null : firstPath,
                path_count = (nuint)paths.Length,
                source_app_id = start + starts[4],
                source_app_id_len = (nuint)appId.Length,
                source_app_name = start + starts[5],
                source_app_name_len = (nuint)appName.Length,
                copied_at_ms = copied.CopiedAt.ToUnixTimeMilliseconds(),
                concealed = copied.Concealed,
                transient = copied.Transient,
            };
            outcome = (RecordClipboardOutcome)Native.ferrolight_core_record_clipboard(core.Pointer, &native, &id);
        }
        entryId = outcome is RecordClipboardOutcome.Added or RecordClipboardOutcome.MovedToTop ? id : 0;
        return outcome;
    }

    /// <summary>
    /// Clipboard entry <paramref name="entryId"/> whole, as when it is chosen to
    /// paste: every form it was kept in, with its app and time. Null if no
    /// history is open, the entry is gone (deleted, cleared or forgotten since it
    /// was listed) or it could not be read. Decrypts it, which for a large image
    /// takes a few milliseconds.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public Copied? ClipboardEntry(long entryId)
    {
        FerrolightClipboardEntry* entry;
        using (var core = Hold())
        {
            entry = Native.ferrolight_core_clipboard_entry(core.Pointer, entryId);
        }
        if (entry == null)
        {
            return null;
        }
        try
        {
            FerrolightCopied read;
            if (!Native.ferrolight_clipboard_entry_read(entry, &read))
            {
                return null;
            }
            var paths = new string[(int)read.path_count];
            for (var i = 0; i < paths.Length; i++)
            {
                paths[i] = Utf8.Read(read.paths[i].text, read.paths[i].len);
            }
            return new Copied((ContentKind)read.content_kind)
            {
                Text = Utf8.Read(read.text, read.text_len),
                Html = BytesOrNull(read.html, read.html_len),
                Rtf = BytesOrNull(read.rtf, read.rtf_len),
                Image = BytesOrNull(read.image, read.image_len),
                ImageFormat = (ImageFormat)read.image_format,
                ImageWidth = read.image_width,
                ImageHeight = read.image_height,
                Paths = paths,
                SourceAppId = Utf8.Read(read.source_app_id, read.source_app_id_len),
                SourceAppName = Utf8.Read(read.source_app_name, read.source_app_name_len),
                CopiedAt = DateTimeOffset.FromUnixTimeMilliseconds(read.copied_at_ms),
            };
        }
        finally
        {
            Native.ferrolight_clipboard_entry_free(entry);
        }
    }

    /// <summary>
    /// Pins or unpins clipboard entry <paramref name="entryId"/>: a pinned entry
    /// is listed first and is never forgotten for its age or cleared by
    /// <see cref="ClearClipboard"/>. False if no history is open, it holds no such
    /// entry, or it could not be written.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool PinClipboardEntry(long entryId, bool pinned)
    {
        using var core = Hold();
        return Native.ferrolight_core_pin_clipboard_entry(core.Pointer, entryId, pinned);
    }

    /// <summary>Deletes clipboard entry <paramref name="entryId"/>, pinned or not. False if no history is open, it held no such entry, or it could not be written.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool DeleteClipboardEntry(long entryId)
    {
        using var core = Hold();
        return Native.ferrolight_core_delete_clipboard_entry(core.Pointer, entryId);
    }

    /// <summary>
    /// Puts back the clipboard entry deleted last, as it was and where it was, and
    /// returns its id; called again, the one deleted before it. 0 when there is
    /// none to put back, no history is open or it could not be written.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public long UndoDeleteClipboardEntry()
    {
        using var core = Hold();
        return Native.ferrolight_core_undo_delete_clipboard_entry(core.Pointer);
    }

    /// <summary>Forgets the clipboard entries deleted, so they can no longer be put back. False if no history is open.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool ForgetDeletedClipboardEntries()
    {
        using var core = Hold();
        return Native.ferrolight_core_forget_deleted_clipboard_entries(core.Pointer);
    }

    /// <summary>Deletes every clipboard entry that is not pinned, or with <paramref name="pinnedToo"/> every one. False if no history is open or it could not be written.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool ClearClipboard(bool pinnedToo = false)
    {
        using var core = Hold();
        return pinnedToo
            ? Native.ferrolight_core_clear_clipboard_everything(core.Pointer)
            : Native.ferrolight_core_clear_clipboard(core.Pointer);
    }

    /// <summary>Whether recording copies is paused; false while no history is open. Quick.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool ClipboardPaused
    {
        get
        {
            using var core = Hold();
            return Native.ferrolight_core_clipboard_paused(core.Pointer);
        }
    }

    /// <summary>
    /// Pauses recording copies, or takes it up again. The history remembers it,
    /// so it is still paused when opened again. False if no history is open or
    /// it could not be written.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool SetClipboardPaused(bool paused)
    {
        using var core = Hold();
        return Native.ferrolight_core_set_clipboard_paused(core.Pointer, paused);
    }

    /// <summary>
    /// Keeps unpinned clipboard entries for <paramref name="days"/> days after
    /// they were last copied, forgetting older ones at once. The setting
    /// clipboard.keep_days does this by itself; this is for a core with no data
    /// folder. False, changing nothing, for 0 days.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool SetClipboardRetention(uint days)
    {
        using var core = Hold();
        return Native.ferrolight_core_set_clipboard_retention(core.Pointer, days);
    }

    /// <summary><paramref name="text"/> as UTF-8, or null if it is empty or has no UTF-8 form, for a folder that must stay the folder it names.</summary>
    private static byte[]? StrictBytes(string text) => text.Length == 0 ? null : StrictUtf8Bytes(text);

    /// <summary>A copy of <paramref name="length"/> bytes at <paramref name="start"/>, or null where the core gave none.</summary>
    private static byte[]? BytesOrNull(byte* start, nuint length) =>
        start == null ? null : new ReadOnlySpan<byte>(start, checked((int)length)).ToArray();
}
