using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>An answer copied with Enter, on the real clipboard: plain text, any text.</summary>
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
                Assert.True(Clipboard.CopyText(window.Handle, text), $"\"{text}\" was not copied");

                Assert.Equal(text, Clipboard.ReadText(window.Handle));
            }
        });
    }

    [Fact]
    public void The_region_is_two_letters_a_number_or_nothing()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "The region needs Windows.");

        Assert.Matches("^([A-Z]{2}|[0-9]{3})?$", Region.Code());
    }
}
