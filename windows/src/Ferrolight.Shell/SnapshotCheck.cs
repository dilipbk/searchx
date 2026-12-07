namespace Ferrolight.Shell;

/// <summary>
/// Whether a rendered screen state is worth keeping: an image that came out
/// blank, or smaller than what it shows, means the rendering failed, so the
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
    /// What is wrong with <paramref name="image"/>, which should be at least
    /// <paramref name="minimumWidth"/> by <paramref name="minimumHeight"/>, or
    /// null when it is fine.
    /// </summary>
    public static string? Problem(BgraImage image, int minimumWidth, int minimumHeight)
    {
        var (bgra, width, height) = (image.Pixels, image.Width, image.Height);
        if (width < minimumWidth || height < minimumHeight)
        {
            return $"is {width}×{height}, smaller than the {minimumWidth}×{minimumHeight} expected";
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
