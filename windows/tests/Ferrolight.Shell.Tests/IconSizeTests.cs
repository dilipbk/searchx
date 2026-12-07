using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>The pixel size an app's icon is fetched at for the panel's monitor.</summary>
public class IconSizeTests
{
    [Theory]
    [InlineData(1.0, 24)]
    [InlineData(1.25, 30)]
    [InlineData(1.5, 36)]
    [InlineData(1.75, 42)]
    [InlineData(2.0, 48)]
    [InlineData(0.5, 24)]
    public void Icons_are_24_points_at_the_monitors_scale(double scale, int pixels)
    {
        Assert.Equal(pixels, IconSize.For(scale));
    }
}
