using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>Text measured as the field draws it, its spaces at the end counted, so an answer drawn after "120 + 15 " clears the caret.</summary>
public class MeasuredTextTests
{
    [Fact]
    public void Spaces_at_the_end_are_measured_as_spaces_that_cannot_be_dropped()
    {
        Assert.Equal("120 + 15 ", MeasuredText.KeepingTrailingSpaces("120 + 15 "));
        Assert.Equal("  ", MeasuredText.KeepingTrailingSpaces("  "));
    }

    [Fact]
    public void Spaces_inside_are_left_as_they_are()
    {
        Assert.Equal("120 + 15%", MeasuredText.KeepingTrailingSpaces("120 + 15%"));
        Assert.Equal(" leading", MeasuredText.KeepingTrailingSpaces(" leading"));
        Assert.Equal("", MeasuredText.KeepingTrailingSpaces(""));
    }

    [Fact]
    public void Only_the_text_measured_changes_not_its_length()
    {
        const string query = "a b   ";
        Assert.Equal(query.Length, MeasuredText.KeepingTrailingSpaces(query).Length);
    }
}
