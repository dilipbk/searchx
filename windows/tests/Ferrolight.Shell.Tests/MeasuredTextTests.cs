using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>Text measured as the field draws it, its spaces at the end counted, so an answer drawn after "120 + 15 " clears the caret.</summary>
public class MeasuredTextTests
{
    /// <summary>A measure like WinUI's: ten wide a character, the spaces at the end of the line not counted, no-break ones included.</summary>
    private static double LikeWinUi(string text) => 10 * text.TrimEnd(' ', ' ').Length;

    [Fact]
    public void Spaces_at_the_end_are_counted()
    {
        Assert.Equal(90, MeasuredText.Width("120 + 15 ", LikeWinUi));
    }

    [Fact]
    public void Text_of_spaces_alone_is_as_wide_as_its_spaces()
    {
        Assert.Equal(20, MeasuredText.Width("  ", LikeWinUi));
    }

    [Fact]
    public void Text_without_spaces_at_its_end_is_measured_as_it_is()
    {
        Assert.Equal(90, MeasuredText.Width("120 + 15%", LikeWinUi));
        Assert.Equal(0, MeasuredText.Width("", LikeWinUi));
    }
}
