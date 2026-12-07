using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>An icon's pixels made ready to show: BGRA with premultiplied alpha.</summary>
public class IconPixelsTests
{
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

    [Fact]
    public void An_icon_drawn_on_black_and_on_white_gives_its_alpha_and_premultiplied_colour()
    {
        // An opaque red pixel, a half-transparent white one, and a clear one.
        byte[] onBlack = [0, 0, 255, 255, 128, 128, 128, 255, 0, 0, 0, 255];
        byte[] onWhite = [0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255];

        var pixels = IconPixels.FromBlackAndWhite(onBlack, onWhite);

        Assert.Equal([0, 0, 255, 255, 128, 128, 128, 128, 0, 0, 0, 0], pixels);
    }

    [Fact]
    public void A_colour_brighter_on_black_than_on_white_is_read_as_opaque()
    {
        // Rounding in the drawing can leave white a little darker than black.
        byte[] onBlack = [10, 20, 30, 255];
        byte[] onWhite = [8, 19, 30, 255];

        Assert.Equal([10, 20, 30, 255], IconPixels.FromBlackAndWhite(onBlack, onWhite));
    }
}
