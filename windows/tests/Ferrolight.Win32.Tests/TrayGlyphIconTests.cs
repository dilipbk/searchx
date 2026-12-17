using Ferrolight.Shell;
using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// The tray glyph as Windows makes an icon of it (#156): carried inside the app,
/// one colour on transparency, and the icon in the notification area swapped
/// for the other one only when the taskbar's theme changed.
/// </summary>
public class TrayGlyphIconTests
{
    [Theory]
    [InlineData(TaskbarTheme.Light, 0x00)]
    [InlineData(TaskbarTheme.Dark, 0xFF)]
    public void Each_glyph_is_one_colour_on_transparency_at_every_size_the_notification_area_draws(TaskbarTheme theme, byte colour)
    {
        foreach (var size in new[] { 16, 20, 24, 28, 32, 40, 48 })
        {
            var picture = TrayIcon.GlyphPicture(theme, size);
            Assert.NotNull(picture);
            Assert.Equal((size, size), (picture.Width, picture.Height));
            var (drawn, opaque) = (0, 0);
            for (var at = 0; at < picture.Bgra.Length; at += 4)
            {
                var alpha = picture.Bgra[at + 3];
                if (alpha == 0)
                {
                    continue;
                }
                drawn++;
                opaque += alpha == 255 ? 1 : 0;
                // Premultiplied: each channel is the colour times alpha.
                for (var channel = 0; channel < 3; channel++)
                {
                    Assert.InRange(picture.Bgra[at + channel], colour * alpha / 255 - 2, colour * alpha / 255 + 2);
                }
            }
            // The F covers between a sixth and a half of its box, and its strokes are solid.
            Assert.InRange(drawn, size * size / 6, size * size / 2);
            Assert.True(opaque > size, $"{theme} at {size}: {opaque} solid pixels");
            Assert.Equal(0, picture.Bgra[3]);
        }
    }

    [Fact]
    public void The_light_and_dark_glyphs_are_the_same_shape()
    {
        var light = TrayIcon.GlyphPicture(TaskbarTheme.Light, 32)!;
        var dark = TrayIcon.GlyphPicture(TaskbarTheme.Dark, 32)!;
        for (var at = 3; at < light.Bgra.Length; at += 4)
        {
            Assert.InRange(light.Bgra[at] - dark.Bgra[at], -2, 2);
        }
    }

    [Fact]
    public void The_icon_shows_the_glyph_for_the_taskbar_as_Windows_is_set_and_keeps_it_while_nothing_changes()
    {
        using var window = new MessageWindow((_, _, _) => false);
        using var tray = new TrayIcon(window.Handle);
        tray.Add();
        Assert.Equal(TrayIcon.TaskbarNow(), tray.Theme);
        Assert.False(tray.FollowTaskbar());
        Assert.Equal(TrayIcon.TaskbarNow(), tray.Theme);
    }

    [Fact]
    public void Out_of_a_contrast_theme_the_taskbar_is_read_from_Windows_own_mode_not_the_apps()
    {
        Assert.SkipWhen(TrayIcon.ContrastThemeOn(), "Windows is in a contrast theme");
        Assert.Equal(CommandRunner.SystemUsesLightTheme() ?? true ? TaskbarTheme.Light : TaskbarTheme.Dark, TrayIcon.TaskbarNow());
    }
}
