using System.Text;
using Ferrolight.Boundary.Interop;

namespace Ferrolight.Boundary;

/// <summary>What a Preview shows: a FERROLIGHT_PREVIEW_ code.</summary>
public enum PreviewShows : uint
{
    /// <summary>Its icon. Windows must not be asked for a picture, as that could download the file or reach another computer.</summary>
    Icon = Native.FERROLIGHT_PREVIEW_ICON,

    /// <summary>The first lines of the file, as written.</summary>
    Text = Native.FERROLIGHT_PREVIEW_TEXT,

    /// <summary>The picture Windows makes of it, or its icon if it has none.</summary>
    Picture = Native.FERROLIGHT_PREVIEW_PICTURE,
}

/// <summary>
/// What the Preview of one app, file or folder shows beside the Results, as the
/// core decided (ADR 0012): its text, empty unless it shows text; its size in
/// bytes, null for a folder; when it last changed, null when not known; and
/// whether it is no longer there, false when that is not known.
/// </summary>
public sealed record Preview(PreviewShows Shows, string Text, ulong? Size, DateTimeOffset? Modified, bool IsGone = false);

/// <summary>What a part of a text drawn in one of the colours of code is: a FERROLIGHT_CODE_ code.</summary>
public enum CodeKind : uint
{
    /// <summary>A comment.</summary>
    Comment = Native.FERROLIGHT_CODE_COMMENT,
    /// <summary>A string, with its quotes.</summary>
    String = Native.FERROLIGHT_CODE_STRING,
    /// <summary>A number.</summary>
    Number = Native.FERROLIGHT_CODE_NUMBER,
    /// <summary>A word of the language, or the name of a tag.</summary>
    Keyword = Native.FERROLIGHT_CODE_KEYWORD,
}

/// <summary>A part of a text drawn in one of the colours of code (ADR 0018): what it is, and where, in UTF-16 units as .NET counts them.</summary>
public readonly record struct CodePart(CodeKind Kind, int Start, int Length);

/// <summary>A way of writing a copied colour, in the order the Preview lists them: a FERROLIGHT_NOTATION_ code.</summary>
public enum ColourNotation : uint
{
    /// <summary>"#F5A524".</summary>
    Hex = Native.FERROLIGHT_NOTATION_HEX,
    /// <summary>"rgb(245 165 36)".</summary>
    Rgb = Native.FERROLIGHT_NOTATION_RGB,
    /// <summary>"hsl(37 91% 55%)".</summary>
    Hsl = Native.FERROLIGHT_NOTATION_HSL,
    /// <summary>"oklch(78.2% 0.158 72.3)".</summary>
    Oklch = Native.FERROLIGHT_NOTATION_OKLCH,
}

/// <summary>The Preview: what it shows of a path, and whether it is on.</summary>
public sealed unsafe partial class Core
{
    // A file can be dated past the year 9999, where .NET's dates end.
    private static readonly long s_firstDate = DateTimeOffset.MinValue.ToUnixTimeSeconds();
    private static readonly long s_lastDate = DateTimeOffset.MaxValue.ToUnixTimeSeconds();

    /// <summary>
    /// What the Preview of the app, file or folder at <paramref name="path"/>
    /// shows. Reads the disk, so it belongs off the UI thread; safe on any.
    /// </summary>
    /// <exception cref="InvalidOperationException">The loaded core speaks another boundary version, or could not read it.</exception>
    public static Preview ReadPreview(string path)
    {
        CheckAbiVersion();
        var pathBytes = Encoding.UTF8.GetBytes(path);
        FerrolightPreview* preview;
        fixed (byte* pathStart = pathBytes)
        {
            preview = Native.ferrolight_read_preview(pathStart, (nuint)pathBytes.Length);
        }
        if (preview == null)
        {
            throw new InvalidOperationException("The core could not read the Preview.");
        }
        try
        {
            FerrolightPreviewContents read;
            if (!Native.ferrolight_preview_contents(preview, &read))
            {
                throw new InvalidOperationException("The core gave no contents for the Preview.");
            }
            return new Preview((PreviewShows)read.shows, Utf8.Read(read.text, read.text_len), read.has_size ? read.size : null,
                read.has_modified && read.modified >= s_firstDate && read.modified <= s_lastDate ? DateTimeOffset.FromUnixTimeSeconds(read.modified) : null, read.is_gone);
        }
        finally
        {
            Native.ferrolight_preview_free(preview);
        }
    }

    /// <summary>
    /// The parts of <paramref name="text"/> drawn in the colours of code, in order.
    /// <paramref name="path"/> is the file's it was read from, which has none unless
    /// it is code; null for code that was copied. A long text can take milliseconds,
    /// so it belongs off the UI thread; safe on any.
    /// </summary>
    /// <exception cref="InvalidOperationException">The loaded core speaks another boundary version.</exception>
    public static IReadOnlyList<CodePart> ReadCode(string text, string? path)
    {
        CheckAbiVersion();
        var textBytes = Encoding.UTF8.GetBytes(text);
        // The byte after it keeps an empty name from reading as none.
        var pathBytes = path is null ? null : Encoding.UTF8.GetBytes(path + '\0');
        FerrolightCode* code;
        fixed (byte* textStart = textBytes, pathStart = pathBytes)
        {
            code = Native.ferrolight_read_code(textStart, (nuint)textBytes.Length, pathStart, (nuint)(pathBytes is null ? 0 : pathBytes.Length - 1));
        }
        try
        {
            nuint count;
            var read = Native.ferrolight_code_parts(code, &count);
            var parts = new CodePart[(int)count];
            for (var i = 0; i < parts.Length; i++)
            {
                parts[i] = new CodePart((CodeKind)read[i].kind, (int)read[i].start, (int)read[i].length);
            }
            return parts;
        }
        finally
        {
            Native.ferrolight_code_free(code);
        }
    }

    /// <summary><paramref name="colour"/> (0xRRGGBBAA), as the core writes it in <paramref name="notation"/>.</summary>
    /// <exception cref="InvalidOperationException">The loaded core speaks another boundary version.</exception>
    public static string WriteColour(uint colour, ColourNotation notation)
    {
        CheckAbiVersion();
        const int Longest = 40;
        var written = stackalloc byte[Longest];
        var length = Native.ferrolight_write_colour(colour, (uint)notation, written, Longest);
        return Utf8.Read(written, length);
    }

    /// <summary>
    /// Whether the Preview is on, as it was last left; off at first. Setting it
    /// saves it, writing a small file; if that cannot be written, it holds until
    /// the app quits.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public bool ShowsPreview
    {
        get
        {
            using var core = Hold();
            return Native.ferrolight_core_show_preview(core.Pointer);
        }
        set
        {
            using var core = Hold();
            Native.ferrolight_core_set_show_preview(core.Pointer, value);
        }
    }
}
