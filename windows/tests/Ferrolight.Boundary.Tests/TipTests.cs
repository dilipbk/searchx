using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>The Tips through the wrapper. Their order and what is left out are specified in Rust; these prove they cross intact, worded for Windows.</summary>
public sealed class TipTests : IDisposable
{
    private readonly TempFolder _folder = new("tips");

    public void Dispose() => _folder.Dispose();

    [Fact]
    public void The_tips_come_in_turn_with_their_text_and_sign_in_windows_words()
    {
        using var core = new Core();

        var tips = Enumerable.Range(0, 16).Select(_ => core.NextTip()).ToList();

        Assert.Equal(
            new Tip("Narrow with /", "Type / to see what you can search alone, then press Tab. Typing clip, app or file works too.", TipSign.Slash),
            tips[0]);
        // Clipboard history is off until chosen.
        Assert.Equal(
            new[]
            {
                TipSign.Slash, TipSign.Keyword, TipSign.EqualsSign, TipSign.Percent, TipSign.Coin, TipSign.Clock,
                TipSign.Initials, TipSign.Menu, TipSign.Hotkey, TipSign.Number, TipSign.Snippet, TipSign.Window, TipSign.None, TipSign.Star, TipSign.Tab, TipSign.Eye,
            },
            tips.Select(tip => tip.Sign));
        Assert.Equal("Ctrl+K lists what else you can do: reveal in File Explorer, copy the path, open with another app.", tips[7].Text);
        Assert.Equal("Ctrl+K gives a Result a Keyword, such as ps for Photoshop, or a hotkey that opens it from any app.", tips[8].Text);
        Assert.Equal("Text you type often", tips[10].Title);
        Assert.Equal("Back to a window", tips[11].Title);
        Assert.Equal("Your PC on command", tips[12].Title);
        Assert.Equal("Alt+P hides or shows the Preview, for a narrower Panel.", tips[15].Text);
        Assert.Equal(TipSign.Slash, core.NextTip().Sign);
    }

    [Fact]
    public void The_clipboard_tip_comes_once_clipboard_history_is_on()
    {
        using var core = new Core();
        Assert.True(core.SetDataDirectory(_folder.Path));
        Assert.Equal(SetSettingOutcome.Saved, core.SetSetting("clipboard.keep_history", true));
        Assert.Equal(SetSettingOutcome.Saved, core.SetSetting("privacy.download_exchange_rates", false));

        var tips = Enumerable.Range(0, 16).Select(_ => core.NextTip()).ToList();

        Assert.DoesNotContain(tips, tip => tip.Sign == TipSign.Coin);
        var clipboard = Assert.Single(tips, tip => tip.Sign == TipSign.Clipboard);
        Assert.EndsWith("Alt+Enter keeps formatting.", clipboard.Text);
    }

    [Fact]
    public void Every_sign_has_the_header_value()
    {
        Assert.Equal(0u, (uint)TipSign.None);
        Assert.Equal(15u, (uint)TipSign.Snippet);
        Assert.Equal(16u, (uint)TipSign.Window);
    }
}
