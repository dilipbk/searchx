using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// A click on the notification-area icon shows the hidden panel, unless that
/// same click hid it: pressing on the taskbar takes the keyboard from the panel,
/// which hides it, before the icon hears the click.
/// </summary>
public class IconClickTests
{
    private static readonly DateTimeOffset Now = new(2026, 12, 7, 12, 0, 0, TimeSpan.Zero);

    [Fact]
    public void A_click_shows_the_panel_when_nothing_hid_it_by_clicking_away()
    {
        Assert.True(IconClick.ShowsPanel(hiddenByClickingAwayAt: null, Now));
    }

    [Fact]
    public void The_click_that_took_the_panel_away_does_not_show_it_again()
    {
        Assert.False(IconClick.ShowsPanel(Now - TimeSpan.FromMilliseconds(120), Now));
    }

    [Fact]
    public void A_later_click_shows_the_panel_again()
    {
        Assert.True(IconClick.ShowsPanel(Now - IconClick.SameClickWithin - TimeSpan.FromMilliseconds(1), Now));
        Assert.Equal(TimeSpan.FromMilliseconds(500), IconClick.SameClickWithin);
    }
}
