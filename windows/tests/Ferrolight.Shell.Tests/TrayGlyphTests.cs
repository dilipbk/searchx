using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// Which tray glyph the notification area shows (ADR 0010, issue #156): the dark
/// one on a light taskbar and the white one on a dark taskbar, as Windows' own
/// mode sets it, or, in a contrast theme, as its background is light or dark.
/// </summary>
public class TrayGlyphTests
{
    // COLORREFs, 0x00BBGGRR, as GetSysColor gives them.
    private const uint Black = 0x000000;
    private const uint White = 0xFFFFFF;
    private const uint DesertBackground = 0xEFFAFF; // #FFFAEF
    private const uint AquaticBackground = 0x202020;

    [Fact]
    public void Windows_light_mode_shows_the_dark_glyph_and_its_dark_mode_the_white_one()
    {
        Assert.Equal(TaskbarTheme.Light, TrayGlyph.For(systemUsesLightTheme: true, highContrast: false, Black));
        Assert.Equal(TaskbarTheme.Dark, TrayGlyph.For(systemUsesLightTheme: false, highContrast: false, White));
    }

    [Fact]
    public void Apps_mode_does_not_count_only_Windows_own_which_colours_the_taskbar()
    {
        // The value read is SystemUsesLightTheme; with it unset, Windows 11 is light.
        Assert.Equal(TaskbarTheme.Light, TrayGlyph.For(systemUsesLightTheme: null, highContrast: false, Black));
    }

    [Fact]
    public void A_contrast_theme_colours_the_taskbar_with_its_background_whatever_the_mode()
    {
        Assert.Equal(TaskbarTheme.Light, TrayGlyph.For(systemUsesLightTheme: false, highContrast: true, DesertBackground));
        Assert.Equal(TaskbarTheme.Dark, TrayGlyph.For(systemUsesLightTheme: true, highContrast: true, AquaticBackground));
        Assert.Equal(TaskbarTheme.Dark, TrayGlyph.For(systemUsesLightTheme: true, highContrast: true, Black));
        Assert.Equal(TaskbarTheme.Light, TrayGlyph.For(systemUsesLightTheme: false, highContrast: true, White));
    }

    [Fact]
    public void Each_theme_has_its_glyph_drawn_by_draw_py()
    {
        Assert.Equal("tray-glyph-light.ico", TrayGlyph.ResourceName(TaskbarTheme.Light));
        Assert.Equal("tray-glyph-dark.ico", TrayGlyph.ResourceName(TaskbarTheme.Dark));
        foreach (var theme in new[] { TaskbarTheme.Light, TaskbarTheme.Dark })
        {
            var entries = IconDirectory.Read(File.ReadAllBytes(IconDirectoryTests.Brand("glyph", TrayGlyph.ResourceName(theme))));
            Assert.Equal([16, 20, 24, 32, 40, 48], entries.Select(entry => entry.Width));
        }
    }
}
