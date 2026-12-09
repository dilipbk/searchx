using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>An answer copied with Enter, on the real clipboard: plain text, any text.</summary>
[Collection(ClipboardCollection.Name)]
public class ClipboardTests
{
    [Fact]
    public void Text_copied_is_read_back_as_it_was()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "The clipboard needs Windows.");
        // The clipboard is owned by a window; the app makes one message window, and so does this test.
        Wait.OnSta(() =>
        {
            using var window = new MessageWindow((_, _, _) => false);
            foreach (var text in new[] { "138", "14,699.13 NPR", "日本語 · ünïcode 👍", "" })
            {
                Assert.Equal(CopyOutcome.Copied, Clipboard.CopyText(window.Handle, text));

                Assert.Equal(text, Clipboard.ReadText(window.Handle));
            }
        });
    }

    [Fact]
    public void Text_read_from_the_clipboard_ends_at_its_first_NUL()
    {
        Assert.Equal("138", Clipboard.TextIn("138\0\0".AsSpan()));
        Assert.Equal("138", Clipboard.TextIn("138\0what was there before".AsSpan()));
        Assert.Equal("", Clipboard.TextIn("\0".AsSpan()));
    }

    [Fact]
    public void Text_with_no_NUL_ends_where_its_memory_does()
    {
        // Another app may put text there without its NUL; nothing past its memory is read.
        Assert.Equal("138", Clipboard.TextIn("138".AsSpan()));
        Assert.Equal("", Clipboard.TextIn([]));
    }
}
