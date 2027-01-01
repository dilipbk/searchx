using System.Buffers.Binary;
using System.Text;
using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>
/// What is put on the clipboard to paste an entry: its <see cref="Text"/>
/// (rich text's plain form, or files' paths, one a line), rich text's
/// <see cref="Html"/> and <see cref="Rtf"/> forms, an image's
/// <see cref="Png"/> bytes, from which a bitmap is offered too, and copied
/// <see cref="Files"/>. What is not put is null or empty. One
/// <see cref="KeptOut"/> is marked for every clipboard history to leave alone.
/// </summary>
public sealed record PasteContent(string? Text, byte[]? Html, byte[]? Rtf, byte[]? Png, IReadOnlyList<string> Files, bool KeptOut = false)
{
    /// <summary>Whether there is nothing to put, as for an image in a format Windows apps do not take.</summary>
    public bool IsEmpty => Text is null && Html is null && Rtf is null && Png is null && Files.Count == 0;
}

/// <summary>Decides what is put on the clipboard to paste an entry, as the Mac's ClipboardPaster.</summary>
public static class ClipboardWriting
{
    /// <summary>
    /// What pasting <paramref name="entry"/> puts on the clipboard: its text;
    /// for rich text, its plain form, and its HTML and RTF forms only with
    /// <paramref name="keepFormatting"/> (Alt+Enter); an image kept as PNG, which
    /// is how Windows keeps every image, as PNG; files as files, with their
    /// paths as text for an app that takes only text.
    /// </summary>
    public static PasteContent ForPaste(Copied entry, bool keepFormatting) => entry.Content switch
    {
        ContentKind.Text => new(entry.Text, null, null, null, []),
        ContentKind.RichText => keepFormatting
            ? new(entry.Text, entry.Html, entry.Rtf, null, [])
            : new(entry.Text, null, null, null, []),
        ContentKind.Image when entry.ImageFormat == ImageFormat.Png && entry.Image is not null => new(null, null, null, entry.Image, []),
        ContentKind.Files when entry.Paths.Count > 0 => new(string.Join("\r\n", entry.Paths), null, null, null, entry.Paths),
        _ => new(null, null, null, null, []),
    };

    /// <summary>What pasting a Snippet puts on the clipboard: its text, marked for clipboard histories to leave alone (ADR 0021).</summary>
    public static PasteContent ForSnippet(string text) => new(WindowsLines(text), null, null, null, [], KeptOut: true);

    /// <summary><paramref name="text"/> with each of its line ends as Windows apps write one.</summary>
    public static string WindowsLines(string text) => text.Replace("\r\n", "\n").Replace('\r', '\n').Replace("\n", "\r\n");

    /// <summary>
    /// The marks put beside <paramref name="content"/>, each a format's name and its
    /// bytes: that it is Ferrolight's own, and for one kept out of clipboard histories,
    /// those that other apps, Windows' own history and its copy to other devices look for.
    /// </summary>
    public static IReadOnlyList<(string Format, byte[] Data)> Marks(PasteContent content) => content.KeptOut
        ?
        [
            (ClipboardFormatNames.Own, [0]),
            (ClipboardFormatNames.ExcludeFromMonitoring, [0]),
            (ClipboardFormatNames.CanIncludeInHistory, [0, 0, 0, 0]),
            (ClipboardFormatNames.CanUploadToCloud, [0, 0, 0, 0]),
        ]
        : [(ClipboardFormatNames.Own, [0])];

    /// <summary>
    /// <paramref name="paths"/> as CF_HDROP holds them: a DROPFILES header saying
    /// the paths are wide and start after it, then each path ending with a NUL,
    /// and one more NUL after the last.
    /// </summary>
    public static byte[] DropFiles(IReadOnlyList<string> paths)
    {
        const int HeaderSize = 20;
        var list = string.Concat(paths.Select(path => path + "\0")) + "\0";
        var bytes = new byte[HeaderSize + Encoding.Unicode.GetByteCount(list)];
        BinaryPrimitives.WriteUInt32LittleEndian(bytes, HeaderSize);
        // fWide: the paths are UTF-16.
        BinaryPrimitives.WriteUInt32LittleEndian(bytes.AsSpan(16), 1);
        Encoding.Unicode.GetBytes(list, bytes.AsSpan(HeaderSize));
        return bytes;
    }
}
