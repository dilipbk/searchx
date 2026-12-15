using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>The Preview through the wrapper. What each file shows is specified in Rust; these prove it crosses intact.</summary>
public sealed class PreviewTests : IDisposable
{
    private readonly TempFolder _folder = new("preview");

    public void Dispose() => _folder.Dispose();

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
        Assert.Equal(new Preview(PreviewShows.Icon, "", null, null), Core.ReadPreview(_folder.At("gone")));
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
