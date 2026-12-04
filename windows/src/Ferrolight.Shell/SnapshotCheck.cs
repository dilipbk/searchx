namespace Ferrolight.Shell;

/// <summary>
/// Whether a rendered screen state is worth keeping: an image that came out
/// blank, or smaller than the panel, means the rendering failed, so the
/// snapshot run fails rather than leave a picture that only looks like a check.
/// The same test as the Mac's: more than 16 colours inside a 24-pixel inset.
/// </summary>
public static class SnapshotCheck
{
    /// <summary>How far in from each edge colours are counted, so a border alone does not pass.</summary>
    public const int Inset = 24;

    /// <summary>The fewest colours a drawn panel has; fewer means it is blank.</summary>
    public const int MinimumColours = 17;

    /// <summary>
    /// What is wrong with the <paramref name="width"/> by <paramref name="height"/>
    /// image in <paramref name="bgra"/> (four bytes a pixel, row by row), or null
    /// when it is fine.
    /// </summary>
    public static string? Problem(ReadOnlySpan<byte> bgra, int width, int height, int minimumWidth, int minimumHeight)
    {
        if (bgra.Length != width * height * 4)
        {
            throw new ArgumentException($"{bgra.Length} bytes is not a {width}×{height} BGRA image.", nameof(bgra));
        }
        if (width < minimumWidth || height < minimumHeight)
        {
            return $"is {width}×{height}, smaller than the panel's {minimumWidth}×{minimumHeight}";
        }
        var colours = new HashSet<int>();
        for (var y = Inset; y < height - Inset; y++)
        {
            for (var x = Inset; x < width - Inset; x++)
            {
                var at = (y * width + x) * 4;
                colours.Add(bgra[at] | bgra[at + 1] << 8 | bgra[at + 2] << 16);
                if (colours.Count >= MinimumColours)
                {
                    return null;
                }
            }
        }
        return $"is blank: {colours.Count} colours inside a {Inset}-pixel inset";
    }
}
