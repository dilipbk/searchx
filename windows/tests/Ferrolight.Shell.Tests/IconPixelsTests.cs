using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>An icon's pixels made ready to show: top-down BGRA with premultiplied alpha.</summary>
public class IconPixelsTests
{
    [Fact]
    public void Rows_stored_bottom_up_are_turned_top_down()
    {
        // Two rows of one pixel: the bottom row first, as a bottom-up bitmap stores it.
        byte[] bottomUp = [1, 1, 1, 255, 2, 2, 2, 255];
        Assert.Equal([2, 2, 2, 255, 1, 1, 1, 255], IconPixels.TopDown(bottomUp, 1, 2, bottomUp: true));
        Assert.Equal(bottomUp, IconPixels.TopDown(bottomUp, 1, 2, bottomUp: false));
    }

    [Fact]
    public void An_icon_with_no_alpha_at_all_is_made_opaque()
    {
        byte[] pixels = [10, 20, 30, 0, 40, 50, 60, 0];
        IconPixels.Normalise(pixels);
        Assert.Equal([10, 20, 30, 255, 40, 50, 60, 255], pixels);
    }

    [Fact]
    public void Straight_alpha_is_premultiplied()
    {
        // Half-transparent white has colour above its alpha: straight alpha.
        byte[] pixels = [255, 255, 255, 128, 0, 0, 0, 0];
        IconPixels.Normalise(pixels);
        Assert.Equal([128, 128, 128, 128, 0, 0, 0, 0], pixels);
    }

    [Fact]
    public void Premultiplied_alpha_is_left_alone()
    {
        byte[] pixels = [100, 50, 128, 128, 0, 0, 0, 0, 255, 255, 255, 255];
        IconPixels.Normalise(pixels);
        Assert.Equal([100, 50, 128, 128, 0, 0, 0, 0, 255, 255, 255, 255], pixels);
    }

    [Fact]
    public void A_blank_picture_is_told_apart_from_an_icon()
    {
        Assert.True(IconPixels.IsBlank(new byte[16]));
        Assert.False(IconPixels.IsBlank([0, 0, 0, 0, 9, 9, 9, 255]));
    }
}
