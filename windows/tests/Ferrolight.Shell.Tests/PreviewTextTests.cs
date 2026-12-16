using System.Globalization;
using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>The words of the Preview: its name, the details under it, what Narrator reads, and how much text is drawn (ADR 0012).</summary>
public sealed class PreviewTextTests
{
    /// <summary>Dates as in Britain; the tests run with only the invariant culture, so it is made from that.</summary>
    private static readonly CultureInfo British = Culture(dates: "dd/MM/yyyy", decimalMark: ".", groups: ",");

    private static CultureInfo Culture(string dates, string decimalMark, string groups)
    {
        var culture = (CultureInfo)CultureInfo.InvariantCulture.Clone();
        culture.DateTimeFormat.ShortDatePattern = dates;
        culture.DateTimeFormat.ShortTimePattern = "HH:mm";
        culture.NumberFormat.NumberDecimalSeparator = decimalMark;
        culture.NumberFormat.NumberGroupSeparator = groups;
        return culture;
    }
    private static readonly DateTimeOffset Modified = new(2026, 12, 13, 9, 41, 0, TimeSpan.Zero);

    private static Result File(string name) => new(name, $@"C:\Users\me\{name}", Kind.File, Tier.ExactName);

    [Theory]
    [InlineData(0UL, "0 bytes")]
    [InlineData(1UL, "1 byte")]
    [InlineData(1023UL, "1,023 bytes")]
    [InlineData(1024UL, "1.00 KB")]
    [InlineData(1536UL, "1.50 KB")]
    [InlineData(2047UL, "1.99 KB")]
    [InlineData(20_480UL, "20.0 KB")]
    [InlineData(1_047_552UL, "1,023 KB")]
    [InlineData(184_300_000UL, "175 MB")]
    [InlineData(5_368_709_120UL, "5.00 GB")]
    public void A_size_is_written_in_three_figures_in_kilobytes_of_1024_bytes_as_windows_writes_it(ulong bytes, string written) =>
        Assert.Equal(written, PreviewText.Size(bytes, CultureInfo.InvariantCulture));

    [Fact]
    public void A_size_uses_the_person_s_decimal_mark() =>
        Assert.Equal("1,50 KB", PreviewText.Size(1536, Culture(dates: "dd.MM.yyyy", decimalMark: ",", groups: ".")));

    [Fact]
    public void A_file_s_details_are_its_type_and_size_then_when_it_last_changed()
    {
        var read = new PreviewRead(new Preview(PreviewShows.Picture, "", 1536, Modified), "PNG File");

        Assert.Equal(["PNG File · 1.50 KB", "Modified 13/12/2026 09:41"],
            PreviewText.Details(read, File("Trip photo.png"), British, TimeZoneInfo.Utc));
    }

    [Fact]
    public void A_folder_has_no_size_and_what_is_not_known_is_left_out()
    {
        var folder = new Result("Trip", @"C:\Users\me\Trip", Kind.Folder, Tier.ExactName);

        Assert.Equal(["File folder", "Modified 13/12/2026 09:41"],
            PreviewText.Details(new PreviewRead(new Preview(PreviewShows.Icon, "", null, Modified), "File folder"), folder, British, TimeZoneInfo.Utc));
        Assert.Equal(["1.50 KB"],
            PreviewText.Details(new PreviewRead(new Preview(PreviewShows.Icon, "", 1536, null), null), File("x"), British, TimeZoneInfo.Utc));
    }

    [Fact]
    public void An_app_is_an_application()
    {
        var app = new Result("Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", Kind.App, Tier.ExactName);

        Assert.Equal(["Application"], PreviewText.Details(PreviewText.AppRead, app, British, TimeZoneInfo.Utc));
    }

    [Fact]
    public void The_date_is_shown_in_the_person_s_time_zone()
    {
        var nepal = TimeZoneInfo.CreateCustomTimeZone("Nepal", TimeSpan.FromMinutes(345), "Nepal", "Nepal");
        var read = new PreviewRead(new Preview(PreviewShows.Text, "", null, Modified), null);

        Assert.Equal(["Modified 13/12/2026 15:26"], PreviewText.Details(read, File("plan.md"), British, nepal));
    }

    [Fact]
    public void The_name_is_the_row_s_with_its_lead()
    {
        Assert.Equal("Trip plan.md", PreviewText.Name(File("Trip plan.md")));
        Assert.Equal("Search the web for trip", PreviewText.Name(new Result("trip", "trip", Kind.WebSearch, Tier.None, Lead: "Search the web for")));
    }

    [Fact]
    public void Narrator_reads_one_element_preview_of_the_name_and_the_details()
    {
        Assert.Equal("Preview of Trip photo.png, PNG File, 1.50 KB, Modified 13/12/2026 09:41",
            PreviewText.Spoken("Trip photo.png", ["PNG File · 1.50 KB", "Modified 13/12/2026 09:41"]));
        Assert.Equal("Preview of Restart", PreviewText.Spoken("Restart", []));
    }

    [Fact]
    public void At_most_forty_lines_are_drawn()
    {
        var text = string.Concat(Enumerable.Range(1, 60).Select(i => $"line {i}\n"));

        var start = PreviewText.Start(text);

        Assert.Equal(40, start.Split('\n').Length);
        Assert.EndsWith("line 40", start);
    }

    [Fact]
    public void At_most_two_thousand_characters_are_drawn()
    {
        var text = new string('a', 5000);

        Assert.Equal(2000, PreviewText.Start(text).Length);
        Assert.Equal("short\r\ntext", PreviewText.Start("short\r\ntext"));
    }

    [Fact]
    public void Windows_line_ends_count_as_one_line_each()
    {
        var text = string.Concat(Enumerable.Range(1, 50).Select(i => $"{i}\r\n"));

        Assert.EndsWith("\r\n40", PreviewText.Start(text));
    }

    [Fact]
    public void A_character_made_of_two_halves_is_never_cut_in_two()
    {
        var text = new string('a', 1999) + "😀" + "more";

        Assert.Equal(1999, PreviewText.Start(text).Length);
    }
}
