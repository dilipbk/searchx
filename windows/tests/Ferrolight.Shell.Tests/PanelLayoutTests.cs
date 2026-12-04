using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>Where the panel goes and how tall it is: the Mac's sizes, in device-independent pixels.</summary>
public class PanelLayoutTests
{
    [Fact]
    public void With_nothing_listed_the_panel_is_just_the_field() =>
        Assert.Equal(56, PanelLayout.Height(resultCount: 0));

    [Fact]
    public void Each_result_adds_a_row_up_to_eight()
    {
        Assert.Equal(56 + 1 + 44 + 12, PanelLayout.Height(1));
        Assert.Equal(56 + 1 + 8 * 44 + 12, PanelLayout.Height(8));
        Assert.Equal(PanelLayout.Height(8), PanelLayout.Height(50));
    }

    [Fact]
    public void The_panel_is_centred_with_its_top_a_fifth_of_the_way_down()
    {
        var workArea = new PixelRect(0, 0, 1920, 1040);
        var rect = PanelLayout.Place(workArea, scale: 1.0, resultCount: 0);
        Assert.Equal(new PixelRect((1920 - 680) / 2, 208, 680, 56), rect);
    }

    [Fact]
    public void On_a_scaled_monitor_the_sizes_are_scaled_to_physical_pixels()
    {
        var workArea = new PixelRect(0, 0, 3840, 2100);
        var rect = PanelLayout.Place(workArea, scale: 1.5, resultCount: 8);
        Assert.Equal(1020, rect.Width);
        Assert.Equal((int)Math.Round(PanelLayout.Height(8) * 1.5), rect.Height);
        Assert.Equal((3840 - 1020) / 2, rect.X);
        Assert.Equal(420, rect.Y);
    }

    [Fact]
    public void On_a_second_monitor_the_panel_stays_inside_it()
    {
        // A monitor to the left of the main one, with its taskbar at the top.
        var workArea = new PixelRect(-2560, 48, 2560, 1392);
        var rect = PanelLayout.Place(workArea, scale: 1.0, resultCount: 3);
        Assert.Equal(-2560 + (2560 - 680) / 2, rect.X);
        Assert.Equal(48 + (int)Math.Round(1392 * 0.2), rect.Y);
    }

    [Fact]
    public void A_monitor_narrower_than_the_panel_still_shows_all_of_its_width()
    {
        var workArea = new PixelRect(100, 0, 600, 800);
        var rect = PanelLayout.Place(workArea, scale: 1.0, resultCount: 0);
        Assert.Equal(600, rect.Width);
        Assert.Equal(100, rect.X);
    }
}
