using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>The Preview through the wrapper. What each file shows is specified in Rust; these prove it crosses intact.</summary>
public sealed class PreviewTests : IDisposable
{
    private readonly TempFolder _folder = new("preview");

    public void Dispose() => _folder.Dispose();

    [Fact]
    public void A_colour_crosses_in_each_notation() => Assert.Equal(
        ["#F5A52480", "rgb(245 165 36 / 50%)", "hsl(37 91% 55% / 50%)", "oklch(78.2% 0.158 72.3 / 50%)"],
        Enum.GetValues<ColourNotation>().Select(notation => Core.WriteColour(0xF5A52480, notation)));

    [Fact]
    public void The_parts_of_code_cross_where_a_NET_string_has_them()
    {
        const string Text = "/* 😀 */ var a = \"b\" + 1";
        CodePart[] parts = [new(CodeKind.Comment, 0, 8), new(CodeKind.Keyword, 9, 3), new(CodeKind.String, 17, 3), new(CodeKind.Number, 23, 1)];

        Assert.Equal(parts, Core.ReadCode(Text, @"C:\me\a.cs"));
        Assert.Equal(parts, Core.ReadCode(Text, null));
        Assert.Empty(Core.ReadCode(Text, "a.txt"));
        Assert.Empty(Core.ReadCode(Text, ""));
        Assert.Empty(Core.ReadCode("", null));
    }

    [Fact]
    public void Text_a_picture_and_an_icon_cross_with_their_details()
    {
        File.WriteAllText(_folder.At("a.md"), "# Café 東京");
        File.WriteAllText(_folder.At("a.png"), "x");

        var text = Core.ReadPreview(_folder.At("a.md"));

        Assert.Equal((PreviewShows.Text, "# Café 東京", 14UL), (text.Shows, text.Text, text.Size));
        Assert.InRange(text.Modified!.Value, DateTimeOffset.UtcNow.AddMinutes(-1), DateTimeOffset.UtcNow.AddMinutes(1));
        Assert.Equal(PreviewShows.Picture, Core.ReadPreview(_folder.At("a.png")).Shows);
        var here = Core.ReadPreview(_folder.Path);
        Assert.Equal((PreviewShows.Icon, null), (here.Shows, here.Size));
        Assert.Equal(new Preview(PreviewShows.Icon, "", null, null, IsGone: true), Core.ReadPreview(_folder.At("gone")));
    }

    [Fact]
    public void Whether_it_is_on_is_kept_for_the_next_start()
    {
        using (var core = new Core())
        {
            Assert.True(core.SetDataDirectory(_folder.Path));
            Assert.False(core.ShowsPreview);
            core.ShowsPreview = true;
            Assert.True(core.ShowsPreview);
        }

        using var started = new Core();
        Assert.True(started.SetDataDirectory(_folder.Path));
        Assert.True(started.ShowsPreview);
    }
}
