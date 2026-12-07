using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>A rendered screen state is refused when it is blank or too small, as on the Mac.</summary>
public class SnapshotCheckTests
{
    /// <summary>A BGRA image of <paramref name="width"/> by <paramref name="height"/>, every pixel from <paramref name="colour"/>.</summary>
    private static BgraImage Image(int width, int height, Func<int, int, (byte B, byte G, byte R)> colour)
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
        return new BgraImage(pixels, width, height);
    }

    [Fact]
    public void A_drawn_panel_passes()
    {
        var image = Image(700, 120, (x, y) => ((byte)(x % 64), (byte)(y % 64), (byte)128));
        Assert.Null(SnapshotCheck.Problem(image, minimumWidth: 680, minimumHeight: 56));
    }

    [Fact]
    public void A_blank_image_fails()
    {
        var image = Image(700, 120, (_, _) => ((byte)32, (byte)32, (byte)32));
        Assert.Contains("blank", SnapshotCheck.Problem(image, 680, 56));
    }

    [Fact]
    public void A_few_colours_only_at_the_edges_still_fail()
    {
        // A border drawn round an empty middle: what is inside the inset is one colour.
        var image = Image(700, 120, (x, y) => x < 8 || y < 8 || x > 691 || y > 111 ? ((byte)x, (byte)y, (byte)0) : ((byte)20, (byte)20, (byte)20));
        Assert.NotNull(SnapshotCheck.Problem(image, 680, 56));
    }

    /// <summary>
    /// A notification-area menu as Windows draws it at 100%: a 1-pixel border,
    /// white inside, a separator across the middle, and, when <paramref name="drawn"/>,
    /// two lines of grey text that lie nearer the edges than the panel's inset.
    /// </summary>
    private static BgraImage Menu(bool drawn) => Image(196, 59, (x, y) =>
        x == 0 || y == 0 || x == 195 || y == 58 ? ((byte)229, (byte)229, (byte)229)
        : y == 29 ? ((byte)215, (byte)215, (byte)215)
        : drawn && x is >= 30 and < 160 && y is >= 9 and <= 20 or >= 40 and <= 51 ? ((byte)(x % 48), (byte)(x % 48), (byte)(x % 48))
        : ((byte)255, (byte)255, (byte)255));

    [Fact]
    public void A_drawn_menu_passes_inside_a_menus_inset()
    {
        // Inside the panel's inset a menu this short has only its background and separator.
        Assert.Contains("blank", SnapshotCheck.Problem(Menu(drawn: true), 120, 40));
        Assert.Null(SnapshotCheck.Problem(Menu(drawn: true), 120, 40, SnapshotCheck.MenuInset));
    }

    [Fact]
    public void A_menu_with_no_items_drawn_fails_inside_a_menus_inset()
    {
        Assert.Contains("blank", SnapshotCheck.Problem(Menu(drawn: false), 120, 40, SnapshotCheck.MenuInset));
    }

    [Fact]
    public void An_image_smaller_than_the_panel_fails()
    {
        var image = Image(300, 40, (x, y) => ((byte)x, (byte)y, (byte)7));
        Assert.Contains("300×40", SnapshotCheck.Problem(image, 680, 56));
    }

    [Fact]
    public void The_pixels_must_be_the_size_given()
    {
        Assert.Throws<ArgumentException>(() => new BgraImage(new byte[10], 700, 120));
    }
}
