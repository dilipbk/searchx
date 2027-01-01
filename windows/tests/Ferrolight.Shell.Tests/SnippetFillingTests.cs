using System.Globalization;
using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>What a Snippet's date and time are filled in with, as Windows is set to write them.</summary>
public sealed class SnippetFillingTests
{
    private static readonly DateTimeOffset Now = new(2027, 1, 1, 15, 5, 0, TimeSpan.FromHours(5.75));

    private static CultureInfo Writing(string longDate, string shortDate = "dd/MM/yyyy", string time = "HH:mm")
    {
        var culture = (CultureInfo)CultureInfo.InvariantCulture.Clone();
        (culture.DateTimeFormat.LongDatePattern, culture.DateTimeFormat.ShortDatePattern, culture.DateTimeFormat.ShortTimePattern) = (longDate, shortDate, time);
        return culture;
    }

    [Theory]
    [InlineData("dddd, d MMMM yyyy", "1 Jan 2027")]
    [InlineData("dd MMMM yyyy", "1 Jan 2027")]
    [InlineData("dddd, MMMM d, yyyy", "Jan 1, 2027")]
    [InlineData("dddd, d. MMMM yyyy", "1. Jan 2027")]
    [InlineData("dddd, d 'de' MMMM 'de' yyyy", "1 de Jan de 2027")]
    [InlineData("yyyy. MMMM d., dddd", "2027. Jan 1.")]
    [InlineData("yyyy'年'M'月'd'日'", "2027年1月1日")]
    [InlineData("yyyy'年'M'月'd'日'(dddd)", "2027年1月1日")]
    public void The_date_is_the_persons_own_with_a_short_month_and_no_day_of_the_week(string longDate, string written) =>
        Assert.Equal(written, SnippetFilling.At(Now, Writing(longDate)).Date);

    [Fact]
    public void A_long_date_that_is_not_a_whole_date_gives_the_short_one() =>
        Assert.Equal("01/01/2027", SnippetFilling.At(Now, Writing("dddd, MMMM d")).Date);

    [Fact]
    public void The_time_is_the_short_one_and_the_iso_date_the_same_everywhere()
    {
        Assert.Equal(new Filling("1 Jan 2027", "3:05 PM", "2027-01-01", "copied"),
            SnippetFilling.At(Now, Writing("d MMMM yyyy", time: "h:mm tt"), "copied"));
        Assert.Equal("3:05 PM", SnippetFilling.At(Now, Writing("d MMMM yyyy", time: "h:mm\u202Ftt")).Time);
    }
}
