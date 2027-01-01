using System.Text;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.System.Memory;
using Windows.Win32.System.Ole;
using Windows.Win32.UI.Shell;
using static Ferrolight.Shell.ClipboardFormatNames;

namespace Ferrolight.Win32;

/// <summary>
/// One copy as read off the clipboard: what <see cref="ClipboardReading"/> made
/// of its formats, and the bytes of the forms that needs, copied out so the
/// clipboard is held only while they are read. Rich text's <see cref="Html"/>
/// and <see cref="Rtf"/> are as the app put them, up to their first NUL; an
/// image is its <see cref="Png"/> or its <see cref="Dib"/>, a packed DIB.
/// </summary>
public sealed record ClipboardSnapshot(CopyReading Reading, string Text, byte[]? Html, byte[]? Rtf, byte[]? Png, byte[]? Dib, IReadOnlyList<string> Paths)
{
    public static ClipboardSnapshot Only(CopyReading reading) => new(reading, "", null, null, null, null, []);
}

/// <summary>
/// Every form the clipboard history reads and writes on the real clipboard:
/// told of each change, reading a copy's formats and what it needs of them,
/// and writing an entry back to paste, marked as Ferrolight's own.
/// </summary>
public static unsafe class ClipboardContent
{
    private const uint CfUnicodeText = (uint)CLIPBOARD_FORMAT.CF_UNICODETEXT;
    private const uint CfHdrop = (uint)CLIPBOARD_FORMAT.CF_HDROP;
    private const uint CfDib = (uint)CLIPBOARD_FORMAT.CF_DIB;
    private const uint CfDibV5 = (uint)CLIPBOARD_FORMAT.CF_DIBV5;
    private const uint FirstRegistered = 0xC000;

    /// <summary>The message <see cref="Listen"/> has Windows send on each change to the clipboard.</summary>
    public const uint UpdateMessage = PInvoke.WM_CLIPBOARDUPDATE;

    /// <summary>Has <paramref name="window"/> sent <see cref="UpdateMessage"/> on each change to the clipboard; false if Windows refused.</summary>
    public static bool Listen(nint window) => PInvoke.AddClipboardFormatListener((HWND)window);

    /// <summary>Stops <see cref="Listen"/>.</summary>
    public static void StopListening(nint window) => PInvoke.RemoveClipboardFormatListener((HWND)window);

    /// <summary>A number that changes each time anything is put on the clipboard, to tell one copy from the next.</summary>
    public static uint SequenceNumber => PInvoke.GetClipboardSequenceNumber();

    /// <summary>
    /// What is on the clipboard now, read with <paramref name="owner"/>'s window:
    /// its formats' names, what they make it, and only the bytes that needs;
    /// nothing at all of a copy that is Ferrolight's own or that a password
    /// manager marked. Null when the clipboard could not be opened.
    /// </summary>
    public static ClipboardSnapshot? Read(nint owner)
    {
        if (!Clipboard.Open(owner))
        {
            return null;
        }
        try
        {
            var formats = new Dictionary<string, uint>();
            for (var format = PInvoke.EnumClipboardFormats(0); format != 0; format = PInvoke.EnumClipboardFormats(format))
            {
                formats.TryAdd(NameOf(format), format);
            }
            uint? canInclude = formats.TryGetValue(CanIncludeInHistory, out var mark) && Bytes(mark) is { Length: >= 4 } value
                ? BitConverter.ToUInt32(value)
                : null;
            var reading = ClipboardReading.Read(formats.Keys, canInclude);
            return reading switch
            {
                CopyReading.Text => ClipboardSnapshot.Only(reading) with { Text = UnicodeTextOrEmpty() },
                CopyReading.RichText => ClipboardSnapshot.Only(reading) with
                {
                    Text = UnicodeTextOrEmpty(),
                    Html = formats.TryGetValue(Html, out var html) ? UpToNul(Bytes(html)) : null,
                    Rtf = formats.TryGetValue(Rtf, out var rtf) ? UpToNul(Bytes(rtf)) : null,
                },
                CopyReading.Files => ClipboardSnapshot.Only(reading) with { Paths = DroppedFiles() },
                CopyReading.Png => ClipboardSnapshot.Only(reading) with { Png = Bytes(formats[Png]) },
                CopyReading.Dib => ClipboardSnapshot.Only(reading) with { Dib = Bytes(formats.TryGetValue(Dib, out var dib) ? dib : formats[DibV5]) },
                _ => ClipboardSnapshot.Only(reading),
            };
        }
        finally
        {
            PInvoke.CloseClipboard();
        }
    }

    /// <summary>
    /// Puts <paramref name="content"/> on the clipboard to paste it, in place of
    /// what was there, for <paramref name="owner"/>'s window: marked as
    /// Ferrolight's own, so it is not recorded again, and as
    /// <see cref="ClipboardWriting.Marks"/> says; with each form it has, and
    /// <paramref name="dib"/>, the image as a packed DIB, for apps that take no PNG.
    /// </summary>
    public static CopyOutcome Write(nint owner, PasteContent content, byte[]? dib)
    {
        if (!Clipboard.Open(owner))
        {
            return CopyOutcome.HeldByAnotherApp;
        }
        try
        {
            if (!PInvoke.EmptyClipboard())
            {
                return CopyOutcome.NotEmptied;
            }
            List<(uint Format, byte[] Data)> forms = [.. ClipboardWriting.Marks(content).Select(mark => (Registered(mark.Format), mark.Data))];
            if (content.Text is string text)
            {
                forms.Add((CfUnicodeText, Encoding.Unicode.GetBytes(text + "\0")));
            }
            if (content.Html is byte[] html)
            {
                forms.Add((Registered(Html), [.. html, 0]));
            }
            if (content.Rtf is byte[] rtf)
            {
                forms.Add((Registered(Rtf), [.. rtf, 0]));
            }
            if (content.Png is byte[] png)
            {
                forms.Add((Registered(Png), png));
            }
            if (dib is not null)
            {
                forms.Add((CfDib, dib));
            }
            if (content.Files.Count > 0)
            {
                forms.Add((CfHdrop, ClipboardWriting.DropFiles(content.Files)));
            }
            foreach (var (format, data) in forms)
            {
                if (Set(format, data) is CopyOutcome outcome and not CopyOutcome.Copied)
                {
                    return outcome;
                }
            }
            return CopyOutcome.Copied;
        }
        finally
        {
            PInvoke.CloseClipboard();
        }
    }

    /// <summary>The names of the formats on the clipboard now, as <see cref="ClipboardReading"/> takes them; empty when it could not be opened. For the self-check.</summary>
    public static IReadOnlyList<string> FormatNames(nint owner)
    {
        if (!Clipboard.Open(owner))
        {
            return [];
        }
        try
        {
            List<string> names = [];
            for (var format = PInvoke.EnumClipboardFormats(0); format != 0; format = PInvoke.EnumClipboardFormats(format))
            {
                names.Add(NameOf(format));
            }
            return names;
        }
        finally
        {
            PInvoke.CloseClipboard();
        }
    }

    /// <summary>
    /// Puts <paramref name="forms"/> on the clipboard as another app would, each
    /// by its format's name and with its bytes as given: for the tests and the
    /// self-check, to copy as a password manager or a browser does.
    /// </summary>
    public static CopyOutcome PutAsAnotherApp(nint owner, IReadOnlyList<(string Format, byte[] Data)> forms)
    {
        if (!Clipboard.Open(owner))
        {
            return CopyOutcome.HeldByAnotherApp;
        }
        try
        {
            if (!PInvoke.EmptyClipboard())
            {
                return CopyOutcome.NotEmptied;
            }
            foreach (var (name, data) in forms)
            {
                var format = name switch
                {
                    UnicodeText => CfUnicodeText,
                    Hdrop => CfHdrop,
                    Dib => CfDib,
                    _ => Registered(name),
                };
                if (Set(format, data) is CopyOutcome outcome and not CopyOutcome.Copied)
                {
                    return outcome;
                }
            }
            return CopyOutcome.Copied;
        }
        finally
        {
            PInvoke.CloseClipboard();
        }
    }

    /// <summary>A format's name: its constant's for a standard one ("CF_UNICODETEXT"), the registered name for any other.</summary>
    private static string NameOf(uint format)
    {
        switch (format)
        {
            case CfUnicodeText: return UnicodeText;
            case CfHdrop: return Hdrop;
            case CfDib: return Dib;
            case CfDibV5: return DibV5;
        }
        if (format < FirstRegistered)
        {
            return $"CF_{format}";
        }
        Span<char> name = stackalloc char[256];
        fixed (char* start = name)
        {
            var length = PInvoke.GetClipboardFormatName(format, start, name.Length);
            return length > 0 ? new string(name[..length]) : $"CF_{format}";
        }
    }

    /// <summary>The number Windows gives the format registered as <paramref name="name"/>, registering it if no app has.</summary>
    private static uint Registered(string name)
    {
        fixed (char* text = name)
        {
            return PInvoke.RegisterClipboardFormat(text);
        }
    }

    /// <summary>The bytes of <paramref name="format"/> on the open clipboard, as much as its memory holds; null if it could not be read.</summary>
    private static byte[]? Bytes(uint format)
    {
        var data = PInvoke.GetClipboardData(format);
        if (data.IsNull)
        {
            return null;
        }
        var memory = (HGLOBAL)data.Value;
        var start = (byte*)PInvoke.GlobalLock(memory);
        if (start == null)
        {
            return null;
        }
        try
        {
            return new ReadOnlySpan<byte>(start, checked((int)PInvoke.GlobalSize(memory))).ToArray();
        }
        finally
        {
            PInvoke.GlobalUnlock(memory);
        }
    }

    /// <summary>The plain text on the open clipboard, up to its first NUL; empty if it could not be read.</summary>
    private static string UnicodeTextOrEmpty() =>
        Bytes(CfUnicodeText) is byte[] bytes ? Clipboard.TextIn(Encoding.Unicode.GetString(bytes).AsSpan()) : "";

    /// <summary><paramref name="bytes"/> up to their first NUL, as the HTML and RTF forms end; null stays null.</summary>
    private static byte[]? UpToNul(byte[]? bytes)
    {
        if (bytes is null)
        {
            return null;
        }
        var end = Array.IndexOf(bytes, (byte)0);
        return end < 0 ? bytes : bytes[..end];
    }

    /// <summary>The full paths of the files and folders on the open clipboard.</summary>
    private static List<string> DroppedFiles()
    {
        List<string> paths = [];
        var data = PInvoke.GetClipboardData(CfHdrop);
        if (data.IsNull)
        {
            return paths;
        }
        var drop = (HDROP)data.Value;
        var count = PInvoke.DragQueryFile(drop, uint.MaxValue, null, 0);
        for (uint i = 0; i < count; i++)
        {
            var length = PInvoke.DragQueryFile(drop, i, null, 0);
            var path = new char[length + 1];
            fixed (char* start = path)
            {
                var copied = PInvoke.DragQueryFile(drop, i, start, (uint)path.Length);
                if (copied > 0)
                {
                    paths.Add(new string(path, 0, (int)copied));
                }
            }
        }
        return paths;
    }

    /// <summary>Puts <paramref name="data"/> on the open clipboard as <paramref name="format"/>.</summary>
    private static CopyOutcome Set(uint format, ReadOnlySpan<byte> data)
    {
        var memory = PInvoke.GlobalAlloc(GLOBAL_ALLOC_FLAGS.GMEM_MOVEABLE, (nuint)Math.Max(data.Length, 1));
        if (memory.IsNull)
        {
            return CopyOutcome.OutOfMemory;
        }
        var target = (byte*)PInvoke.GlobalLock(memory);
        if (target == null)
        {
            PInvoke.GlobalFree(memory);
            return CopyOutcome.OutOfMemory;
        }
        data.CopyTo(new Span<byte>(target, data.Length));
        PInvoke.GlobalUnlock(memory);
        // Once set, the memory is the clipboard's.
        if (PInvoke.SetClipboardData(format, (HANDLE)memory.Value).IsNull)
        {
            PInvoke.GlobalFree(memory);
            return CopyOutcome.NotTaken;
        }
        return CopyOutcome.Copied;
    }
}
