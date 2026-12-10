using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>How the self-check's key trail (#121) names the keys it sends.</summary>
public class KeyboardTests
{
    [Theory]
    [InlineData(0x12, "Alt")]
    [InlineData(0x11, "Control")]
    [InlineData(0x10, "Shift")]
    [InlineData(0x0D, "Enter")]
    [InlineData(0x08, "Backspace")]
    [InlineData(0x1B, "Escape")]
    [InlineData(0x28, "Down")]
    [InlineData(0x2E, "Delete")]
    [InlineData(0x33, "3")]
    [InlineData(0x4B, "K")]
    public void Keys_are_named_as_on_the_keyboard(int virtualKey, string name)
    {
        Assert.Equal(name, Keyboard.KeyName(virtualKey));
    }

    [Theory]
    [InlineData(0x07, "key 0x07")]
    [InlineData(0xFF, "key 0xFF")]
    public void A_key_with_no_name_is_given_its_code(int virtualKey, string name)
    {
        Assert.Equal(name, Keyboard.KeyName(virtualKey));
    }
}
