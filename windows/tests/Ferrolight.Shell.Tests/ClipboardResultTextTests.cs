using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>The line under a clipboard entry and what Narrator reads for it, in the Mac's words.</summary>
public sealed class ClipboardResultTextTests
{
    private static readonly DateTimeOffset Now = new(2026, 12, 9, 12, 0, 0, TimeSpan.Zero);

    private static Result Entry(string app = "Notepad", TimeSpan? ago = null, bool pinned = false, ContentKind content = ContentKind.Text) =>
        new("hello", "", Kind.Clipboard, Tier.None, Entry: new ClipboardEntry(7, Now - (ago ?? TimeSpan.FromMinutes(5)), app, content, pinned));

    [Fact]
    public void An_entry_says_its_app_and_how_long_ago_it_was_copied()
    {
        Assert.Equal("Notepad · 5 min ago", ResultText.Subtitle(Entry(), Now));
    }

    [Fact]
    public void A_pinned_entry_says_so_first()
    {
        Assert.Equal("Pinned · Notepad · 5 min ago", ResultText.Subtitle(Entry(pinned: true), Now));
    }

    [Fact]
    public void An_entry_from_an_app_not_known_says_only_when()
    {
        Assert.Equal("5 min ago", ResultText.Subtitle(Entry(app: ""), Now));
    }

    [Fact]
    public void A_notice_shows_its_hint()
    {
        var notice = new Result("Clipboard history is off", "", Kind.Clipboard, Tier.None, Note: "Turn it on", IsChoosable: false);
        Assert.Equal("Turn it on", ResultText.Subtitle(notice, Now));
    }

    [Theory]
    [InlineData(0, "just now")]
    [InlineData(59, "just now")]
    [InlineData(60, "1 min ago")]
    [InlineData(59 * 60, "59 min ago")]
    [InlineData(60 * 60, "1 hour ago")]
    [InlineData(2 * 60 * 60, "2 hours ago")]
    [InlineData(23 * 60 * 60 + 59 * 60, "23 hours ago")]
    [InlineData(24 * 60 * 60, "yesterday")]
    [InlineData(47 * 60 * 60, "yesterday")]
    [InlineData(48 * 60 * 60, "2 days ago")]
    [InlineData(-30, "just now")]
    public void How_long_ago_is_said_as_on_the_Mac(int secondsAgo, string words)
    {
        Assert.Equal(words, ResultText.TimeAgo(Now.AddSeconds(-secondsAgo), Now));
    }

    [Fact]
    public void Narrator_reads_the_entry_with_its_line_and_what_its_keys_do()
    {
        var spoken = ResultText.Spoken(Entry(), 0, 3, Now);

        Assert.Equal("hello, Notepad · 5 min ago, Clipboard, 1 of 3, Ctrl+P pins it, Ctrl+Delete deletes it", spoken);
    }

    [Fact]
    public void Narrator_reads_a_pinned_entry_offering_to_unpin_it()
    {
        Assert.EndsWith("Ctrl+P unpins it, Ctrl+Delete deletes it", ResultText.Spoken(Entry(pinned: true), 0, 1, Now));
    }

    [Fact]
    public void Narrator_reads_rich_text_offering_Alt_Enter()
    {
        Assert.Contains("Alt+Enter pastes it with its formatting", ResultText.Spoken(Entry(content: ContentKind.RichText), 0, 1, Now));
    }
}
