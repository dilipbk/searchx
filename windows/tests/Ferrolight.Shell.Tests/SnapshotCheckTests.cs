using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>A rendered screen state is refused when it is blank or too small, as on the Mac.</summary>
public class SnapshotCheckTests
{
    /// <summary>A BGRA image of <paramref name="width"/> by <paramref name="height"/>, every pixel from <paramref name="colour"/>.</summary>
    private static byte[] Image(int width, int height, Func<int, int, (byte B, byte G, byte R)> colour)
    {
        var pixels = new byte[width * height * 4];
        for (var y = 0; y < height; y++)
        {
            for (var x = 0; x < width; x++)
            {
                var (b, g, r) = colour(x, y);
                var at = (y * width + x) * 4;
                pixels[at] = b;
                pixels[at + 1] = g;
                pixels[at + 2] = r;
                pixels[at + 3] = 255;
            }
        }
        return pixels;
    }

    [Fact]
    public void A_drawn_panel_passes()
    {
        var pixels = Image(700, 120, (x, y) => ((byte)(x % 64), (byte)(y % 64), (byte)128));
        Assert.Null(SnapshotCheck.Problem(pixels, 700, 120, minimumWidth: 680, minimumHeight: 56));
    }

    [Fact]
    public void A_blank_image_fails()
    {
        var pixels = Image(700, 120, (_, _) => ((byte)32, (byte)32, (byte)32));
        Assert.Contains("blank", SnapshotCheck.Problem(pixels, 700, 120, 680, 56));
    }

    [Fact]
    public void A_few_colours_only_at_the_edges_still_fail()
    {
        // A border drawn round an empty middle: what is inside the inset is one colour.
        var pixels = Image(700, 120, (x, y) => x < 8 || y < 8 || x > 691 || y > 111 ? ((byte)x, (byte)y, (byte)0) : ((byte)20, (byte)20, (byte)20));
        Assert.NotNull(SnapshotCheck.Problem(pixels, 700, 120, 680, 56));
    }

    [Fact]
    public void An_image_smaller_than_the_panel_fails()
    {
        var pixels = Image(300, 40, (x, y) => ((byte)x, (byte)y, (byte)7));
        Assert.Contains("300×40", SnapshotCheck.Problem(pixels, 300, 40, 680, 56));
    }

    [Fact]
    public void The_pixels_must_be_the_size_given()
    {
        Assert.Throws<ArgumentException>(() => SnapshotCheck.Problem(new byte[10], 700, 120, 680, 56));
    }
}
