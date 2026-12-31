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
        Assert.Equal("PNG File · 2560 × 1440 · 1.50 KB",
            PreviewText.Details(read with { Pixels = (2560, 1440) }, File("Trip photo.png"), British, TimeZoneInfo.Utc)[0]);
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

    private static readonly ClipboardEntry FromNotepad = new(7, Modified, "Notepad", ContentKind.Files, false);

    private static Result Entry(ClipboardEntry entry) => new("its name", "", Kind.Clipboard, Tier.None, Entry: entry);

    [Fact]
    public void A_quicklink_shows_the_whole_address_it_opens()
    {
        var google = new Result("Google", "https://www.google.com/search?q=rust%20tauri", Kind.Quicklink, Tier.None, Note: "google.com", Words: "rust tauri");

        Assert.Equal("Google  rust tauri", PreviewText.Name(google));
        Assert.Equal([google.Locator],
            PreviewText.Lines(new PreviewShown(google, PreviewContent.Icon), CultureInfo.InvariantCulture, TimeZoneInfo.Utc, DateTimeOffset.UnixEpoch));
    }

    [Fact]
    public void A_clipboard_entry_says_where_and_when_it_was_copied_and_whether_its_file_is_gone()
    {
        var gone = new PreviewRead(new Preview(PreviewShows.Icon, "", null, null, IsGone: true), "Text Document");
        var now = Modified.AddMinutes(1);

        Assert.Equal(["File no longer there", "Copied from Notepad · 1 min ago"],
            PreviewText.Lines(new PreviewShown(Entry(FromNotepad), PreviewContent.Icon, Details: gone), British, TimeZoneInfo.Utc, now));
        Assert.Equal(["Copied 1 min ago"],
            PreviewText.Lines(new PreviewShown(Entry(FromNotepad with { SourceApp = "" }), PreviewContent.Text), British, TimeZoneInfo.Utc, now));
        // A file found by a search is not said to be gone: it only has no details.
        Assert.DoesNotContain("File no longer there",
            PreviewText.Lines(new PreviewShown(File("a.txt"), PreviewContent.Icon, Details: gone), British, TimeZoneInfo.Utc, now));
    }

    [Theory]
    [InlineData(EntryType.Text, "héllo", "Text · 5 characters")]
    [InlineData(EntryType.Email, "a", "Email · 1 character")]
    [InlineData(EntryType.Code, "a\r\nb", "Code · 3 characters")]
    [InlineData(EntryType.Link, "👩‍👩‍👧", "Link · 1 character")]
    public void A_copied_text_is_named_with_its_length_as_a_person_counts_it(EntryType type, string text, string heading) =>
        Assert.Equal(heading, PreviewText.Heading(new Copied(ContentKind.Text) { Text = text }, type, British));

    [Fact]
    public void The_parts_of_code_in_a_piece_are_cut_to_it()
    {
        CodePart[] code = [new(CodeKind.Comment, 0, 10), new(CodeKind.String, 12, 6), new(CodeKind.Number, 20, 1)];

        Assert.Equal(code, PreviewText.Parts(code, 0, 30));
        Assert.Equal([new(CodeKind.Comment, 0, 6), new(CodeKind.String, 8, 2)], PreviewText.Parts(code, 4, 10));
        Assert.Empty(PreviewText.Parts(code, 10, 2));
        Assert.Equal([new(CodeKind.Number, 0, 1)], PreviewText.Parts(code, 20, 5));
        Assert.Empty(PreviewText.Parts(code, 21, 5));
        Assert.Empty(PreviewText.Parts([], 0, 5));
    }

    [Fact]
    public void A_long_text_is_laid_out_in_pieces_that_end_with_a_line_or_a_word()
    {
        static List<string> Pieces(string text)
        {
            var pieces = new List<string>();
            var next = 0;
            do
            {
                (var piece, next) = PreviewText.Piece(text, next);
                pieces.Add(piece);
            }
            while (next < text.Length);
            return pieces;
        }
        var lines = string.Join("\r\n", Enumerable.Repeat("a line", 2_000));
        var words = string.Concat(Enumerable.Repeat("word ", 2_000));
        var solid = string.Concat(Enumerable.Repeat("😀", 5_001));

        Assert.True(Pieces(lines).Count > 1);
        Assert.Equal(lines, string.Join("\r\n", Pieces(lines)));
        Assert.Equal(words, string.Concat(Pieces(words)));
        Assert.All(Pieces(words), piece => Assert.EndsWith("word ", piece));
        Assert.Equal(solid, string.Concat(Pieces(solid)));
        Assert.All(Pieces("x" + solid), piece => Assert.False(char.IsLowSurrogate(piece[0])));
        Assert.Equal("next", Pieces(new string('x', PreviewText.MostOfAPiece) + "\r\nnext")[^1]);
        Assert.Equal("next", Pieces(new string('x', PreviewText.MostOfAPiece - 1) + "\r\nnext")[^1]);
        Assert.Equal([""], Pieces(""));
    }

    [Theory]
    [InlineData(1200, 800, 616)]
    [InlineData(800, 1200, 528)]
    [InlineData(40, 30, 40)]
    public void A_copied_image_fits_the_room_and_is_never_enlarged(int width, int height, int side) =>
        Assert.Equal(side, ClipboardImages.LongestSideIn((616, 528), width, height));
}
