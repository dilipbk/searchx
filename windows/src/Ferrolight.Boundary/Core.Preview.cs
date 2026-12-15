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
/// bytes, null for a folder; and when it last changed, null when not known.
/// </summary>
public sealed record Preview(PreviewShows Shows, string Text, ulong? Size, DateTimeOffset? Modified);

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
                read.has_modified && read.modified >= s_firstDate && read.modified <= s_lastDate ? DateTimeOffset.FromUnixTimeSeconds(read.modified) : null);
        }
        finally
        {
            Native.ferrolight_preview_free(preview);
        }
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
