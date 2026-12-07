using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// A picture of the real window, compared with the same place on screen once
/// the window is hidden: an edge that shows what is behind the window is one
/// the window does not draw.
/// </summary>
public class SeeThroughTests
{
    private const int Width = 200;
    private const int Height = 100;

    /// <summary>What is on screen behind the window: different at every pixel, as a desktop with windows on it is.</summary>
    private static readonly BgraImage Behind = Image((x, y) => ((byte)x, (byte)y, (byte)(x ^ y)));

    private static BgraImage Image(Func<int, int, (byte B, byte G, byte R)> colour)
    {
        var pixels = new byte[Width * Height * 4];
        for (var y = 0; y < Height; y++)
        {
            for (var x = 0; x < Width; x++)
            {
                var (b, g, r) = colour(x, y);
                var at = (y * Width + x) * 4;
                (pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]) = (b, g, r, 255);
            }
        }
        return new BgraImage(pixels, Width, Height);
    }

    /// <summary>Whether (x, y) lies in one of a window's rounded corners, which show what is behind it.</summary>
    private static bool InACorner(int x, int y)
    {
        const int radius = 8;
        var dx = Math.Max(0, Math.Max(radius - x, x - (Width - 1 - radius)));
        var dy = Math.Max(0, Math.Max(radius - y, y - (Height - 1 - radius)));
        return dx * dx + dy * dy > radius * radius;
    }

    /// <summary>The window, drawn in grey, except where <paramref name="seeThrough"/> says what is behind it shows.</summary>
    private static BgraImage Window(Func<int, int, bool> seeThrough) =>
        Image((x, y) => InACorner(x, y) || seeThrough(x, y) ? Pixel(Behind, x, y) : ((byte)40, (byte)40, (byte)40));

    private static (byte, byte, byte) Pixel(BgraImage image, int x, int y)
    {
        var at = (y * image.Width + x) * 4;
        return (image.Pixels[at], image.Pixels[at + 1], image.Pixels[at + 2]);
    }

    [Fact]
    public void A_window_drawn_to_its_edges_hides_what_is_behind_it()
    {
        Assert.Null(SnapshotCheck.SeeThrough(Window((_, _) => false), Behind));
    }

    [Fact]
    public void A_top_row_that_shows_what_is_behind_is_found()
    {
        Assert.Equal("shows what is behind it along its top edge", SnapshotCheck.SeeThrough(Window((_, y) => y == 0), Behind));
    }

    [Fact]
    public void Every_edge_that_shows_what_is_behind_is_named()
    {
        Assert.Equal("shows what is behind it along its top and right edges",
            SnapshotCheck.SeeThrough(Window((x, y) => y == 0 || x == Width - 1), Behind));
        Assert.Equal("shows what is behind it along its top, bottom, left and right edges",
            SnapshotCheck.SeeThrough(Window((x, y) => y == 0 || y == Height - 1 || x == 0 || x == Width - 1), Behind));
    }

    [Fact]
    public void What_changed_behind_between_the_two_pictures_does_not_hide_a_see_through_edge()
    {
        // A cursor blinked in a window behind, between the picture of the window and the one without it.
        var seen = Window((x, y) => y == 0 && x is < 100 or >= 106);
        Assert.Equal("shows what is behind it along its top edge", SnapshotCheck.SeeThrough(seen, Behind));
    }

    [Fact]
    public void The_two_pictures_must_be_of_the_same_place()
    {
        Assert.Throws<ArgumentException>(() => SnapshotCheck.SeeThrough(Behind, new BgraImage(new byte[4 * 10 * 10], 10, 10)));
    }
}
