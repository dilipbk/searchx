using Windows.Win32;
using Windows.Win32.UI.Input.KeyboardAndMouse;
using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>What keys type on keyboards where Ctrl+Alt is AltGr, which a hotkey on them stops (ADR 0020).</summary>
public sealed unsafe class TypedTextTests
{
    private const string German = "00000407", Polish = "00000415", UnitedStates = "00000409";

    [Theory]
    [InlineData(German, "Ctrl+Alt+Q", "@")]
    [InlineData(German, "Ctrl+Alt+E", "€")]
    [InlineData(German, "Ctrl+Alt+P", null)]
    [InlineData(German, "Win+Ctrl+Alt+Q", null)]
    [InlineData(German, "Alt+Q", null)]
    [InlineData(German, "Ctrl+Shift+Q", null)]
    [InlineData(Polish, "Ctrl+Alt+Z", "ż")]
    [InlineData(Polish, "Ctrl+Alt+Shift+Z", "Ż")]
    [InlineData(Polish, "Ctrl+Alt+F5", null)]
    [InlineData(UnitedStates, "Ctrl+Alt+Q", null)]
    [InlineData(UnitedStates, "Ctrl+Alt+Space", null)]
    public void Keys_that_type_a_character_are_told_from_those_that_do_not(string layout, string keys, string? typed)
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Keyboard layouts need Windows.");
        var loaded = Load(layout, out var isNew);
        try
        {
            Assert.Equal(typed, TypedText.By(keys, (nint)loaded.Value));
        }
        finally
        {
            if (isNew)
            {
                PInvoke.UnloadKeyboardLayout(loaded);
            }
        }
    }

    /// <summary>Loads the layout <paramref name="name"/> without changing the one in use; <paramref name="isNew"/> says that the person did not have it, so it is unloaded again.</summary>
    private static HKL Load(string name, out bool isNew)
    {
        var before = new HKL[PInvoke.GetKeyboardLayoutList(0, null)];
        fixed (HKL* list = before)
        {
            PInvoke.GetKeyboardLayoutList(before.Length, list);
        }
        fixed (char* text = name)
        {
            var loaded = PInvoke.LoadKeyboardLayout(text, ACTIVATE_KEYBOARD_LAYOUT_FLAGS.KLF_NOTELLSHELL);
            Assert.NotEqual(default, loaded);
            isNew = !before.Contains(loaded);
            return loaded;
        }
    }
}
