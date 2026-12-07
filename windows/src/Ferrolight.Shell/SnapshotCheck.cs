namespace Ferrolight.Shell;

/// <summary>
/// Whether a rendered screen state is worth keeping: an image that came out
/// blank, or smaller than what it shows, means the rendering failed, so the
/// snapshot run fails rather than leave a picture that only looks like a check.
/// The same test as the Mac's: more than 16 colours inside a 24-pixel inset.
/// A menu, too short for that inset, is looked at inside a thinner one. A
/// picture of the real window is also compared with the same place with the
/// window hidden, so an edge the window leaves undrawn is found.
/// </summary>
public static class SnapshotCheck
{
    /// <summary>How far in from each edge of the panel colours are counted, so a border alone does not pass.</summary>
    public const int Inset = 24;

    /// <summary>
    /// The same for a notification-area menu: past its 1-pixel border, but not
    /// past its items, whose text is about 9 pixels from the top and bottom at 100%.
    /// </summary>
    public const int MenuInset = 4;

    /// <summary>The fewest colours a drawn panel has; fewer means it is blank.</summary>
    public const int MinimumColours = 17;

    /// <summary>
    /// What is wrong with <paramref name="image"/>, which should be at least
    /// <paramref name="minimumWidth"/> by <paramref name="minimumHeight"/> and
    /// drawn inside <paramref name="inset"/>, or null when it is fine.
    /// </summary>
    public static string? Problem(BgraImage image, int minimumWidth, int minimumHeight, int inset = Inset)
    {
        var (bgra, width, height) = (image.Pixels, image.Width, image.Height);
        if (width < minimumWidth || height < minimumHeight)
        {
            return $"is {width}×{height}, smaller than the {minimumWidth}×{minimumHeight} expected";
        }
        var colours = new HashSet<int>();
        for (var y = inset; y < height - inset; y++)
        {
            for (var x = inset; x < width - inset; x++)
            {
                var at = (y * width + x) * 4;
                colours.Add(bgra[at] | bgra[at + 1] << 8 | bgra[at + 2] << 16);
                if (colours.Count >= MinimumColours)
                {
                    return null;
                }
            }
        }
        return $"is blank: {colours.Count} colours inside a {inset}-pixel inset";
    }

    /// <summary>
    /// The share of an edge's pixels that must match what is behind the window
    /// for the edge to show it: not all, as something behind may change between
    /// the two pictures.
    /// </summary>
    public const double SeeThroughShare = 0.9;

    /// <summary>
    /// Which edges of <paramref name="seen"/>, a picture of the window on screen,
    /// show what is behind it: the same place pictured with the window hidden,
    /// <paramref name="behind"/>. Null when the window draws all four.
    /// </summary>
    /// <exception cref="ArgumentException">The pictures are not the same size.</exception>
    public static string? SeeThrough(BgraImage seen, BgraImage behind)
    {
        if (seen.Width != behind.Width || seen.Height != behind.Height)
        {
            throw new ArgumentException($"A {seen.Width}×{seen.Height} picture cannot be compared with a {behind.Width}×{behind.Height} one.", nameof(behind));
        }
        var (width, height) = (seen.Width, seen.Height);
        var edges = new (string Name, IEnumerable<(int X, int Y)> Pixels)[]
        {
            ("top", Enumerable.Range(0, width).Select(x => (x, 0))),
            ("bottom", Enumerable.Range(0, width).Select(x => (x, height - 1))),
            ("left", Enumerable.Range(0, height).Select(y => (0, y))),
            ("right", Enumerable.Range(0, height).Select(y => (width - 1, y))),
        };
        var shown = edges
            .Where(edge =>
            {
                var pixels = edge.Pixels.ToList();
                return pixels.Count(p => Same(seen, behind, p.X, p.Y)) >= SeeThroughShare * pixels.Count;
            })
            .Select(edge => edge.Name)
            .ToList();
        return shown.Count switch
        {
            0 => null,
            1 => $"shows what is behind it along its {shown[0]} edge",
            _ => $"shows what is behind it along its {string.Join(", ", shown[..^1])} and {shown[^1]} edges",
        };
    }

    /// <summary>Whether the two pictures have the same colour at (x, y).</summary>
    private static bool Same(BgraImage a, BgraImage b, int x, int y)
    {
        var at = (y * a.Width + x) * 4;
        return a.Pixels[at] == b.Pixels[at] && a.Pixels[at + 1] == b.Pixels[at + 1] && a.Pixels[at + 2] == b.Pixels[at + 2];
    }
}
