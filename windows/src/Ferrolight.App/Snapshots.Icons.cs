using Ferrolight.Shell;
using Ferrolight.Win32;

namespace Ferrolight.App;

/// <summary>
/// Pictures of Ferrolight's icons (#156): the app icon as Explorer reads it from
/// Ferrolight.exe, at 16, 24, 32, 48 and 256 pixels, and the tray glyph the
/// notification area is given for a light and a dark taskbar, and, in a contrast
/// theme, for the theme's own. Each is drawn at its size and again four times as
/// large, nearest pixel, for the small ones to be looked at.
/// </summary>
internal static partial class Snapshots
{
    /// <summary>Windows 11's taskbar, light and dark, near enough: the colours the icons are shown on.</summary>
    private const uint LightTaskbar = 0xF3F3F3;
    private const uint DarkTaskbar = 0x202020;

    private const int Magnified = 4;
    private const int Margin = 16;

    private static async Task PictureIconsAsync(string folder, PanelTheme theme, CheckReport report)
    {
        var minimum = (Width: 200, Height: 100);
        if (theme == PanelTheme.Light)
        {
            var exe = Environment.ProcessPath ?? "";
            int[] sizes = [16, 24, 32, 48, 256];
            var icons = sizes.Select(size => AppIcon.FromFile(exe, size)).OfType<IconImage>().ToList();
            if (report.Check(icons.Count == sizes.Length, $"Ferrolight.exe's icon was read from the file at {string.Join(", ", icons.Select(icon => icon.Width))} px"))
            {
                var sheet = Sheet([(LightTaskbar, icons), (DarkTaskbar, icons)]);
                await CheckAndSaveAsync(folder, "app-icon.png", sheet, 1, minimum, report);
            }
            foreach (var (taskbar, colour) in new[] { (TaskbarTheme.Light, LightTaskbar), (TaskbarTheme.Dark, DarkTaskbar) })
            {
                await SaveGlyphsAsync(folder, $"tray-glyph-{taskbar.ToString().ToLowerInvariant()}-taskbar.png", taskbar, colour, minimum, report);
            }
        }
        if (theme == PanelTheme.Contrast)
        {
            // The glyph the notification area is given now, on the contrast theme's background, which colours the taskbar.
            var taskbar = TrayIcon.TaskbarNow();
            var background = TrayIcon.ContrastBackground();
            report.Note($"in this contrast theme the taskbar is #{background & 0xFF:X2}{(background >> 8) & 0xFF:X2}{(background >> 16) & 0xFF:X2}, so the tray is given the glyph for a {taskbar.ToString().ToLowerInvariant()} taskbar");
            var rgb = (background & 0xFF) << 16 | (background & 0xFF00) | (background >> 16) & 0xFF;
            await SaveGlyphsAsync(folder, "tray-glyph-contrast-taskbar.png", taskbar, rgb, minimum, report);
        }
    }

    /// <summary>The tray glyph for <paramref name="taskbar"/> at every size the notification area draws, on <paramref name="colour"/> (0xRRGGBB).</summary>
    private static async Task SaveGlyphsAsync(string folder, string file, TaskbarTheme taskbar, uint colour, (int Width, int Height) minimum, CheckReport report)
    {
        int[] sizes = [16, 20, 24, 32, 40, 48];
        var glyphs = sizes.Select(size => TrayIcon.GlyphPicture(taskbar, size)).OfType<IconImage>().ToList();
        if (report.Check(glyphs.Count == sizes.Length, $"{file}: the glyph was made at {string.Join(", ", glyphs.Select(glyph => glyph.Width))} px"))
        {
            await CheckAndSaveAsync(folder, file, Sheet([(colour, glyphs)]), 1, minimum, report);
        }
    }

    /// <summary>
    /// One band for each colour (0xRRGGBB), its icons in a row at their own size,
    /// and below them those up to 48 pixels again, magnified.
    /// </summary>
    private static BgraImage Sheet(IReadOnlyList<(uint Colour, IReadOnlyList<IconImage> Icons)> bands)
    {
        static int RowWidth(IEnumerable<int> widths) => widths.Sum() + Margin * (widths.Count() + 1);
        var small = bands[0].Icons.Where(icon => icon.Width <= 48).ToList();
        var width = Math.Max(RowWidth(bands[0].Icons.Select(icon => icon.Width)), RowWidth(small.Select(icon => icon.Width * Magnified)));
        var bandHeight = Margin * 3 + bands[0].Icons.Max(icon => icon.Height) + small.Max(icon => icon.Height) * Magnified;
        var pixels = new byte[width * bandHeight * bands.Count * 4];
        for (var band = 0; band < bands.Count; band++)
        {
            var (colour, icons) = bands[band];
            var top = band * bandHeight;
            for (var y = top; y < top + bandHeight; y++)
            {
                for (var x = 0; x < width; x++)
                {
                    var at = (y * width + x) * 4;
                    (pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]) = ((byte)colour, (byte)(colour >> 8), (byte)(colour >> 16), 255);
                }
            }
            // Each at its size, on a line along their feet; then the small ones magnified, on another.
            var line = top + Margin + icons.Max(icon => icon.Height);
            var left = Margin;
            foreach (var icon in icons)
            {
                Draw(pixels, width, icon, left, line - icon.Height, 1);
                left += icon.Width + Margin;
            }
            line += Margin + icons.Where(icon => icon.Width <= 48).Max(icon => icon.Height) * Magnified;
            left = Margin;
            foreach (var icon in icons.Where(icon => icon.Width <= 48))
            {
                Draw(pixels, width, icon, left, line - icon.Height * Magnified, Magnified);
                left += icon.Width * Magnified + Margin;
            }
        }
        return new BgraImage(pixels, width, bandHeight * bands.Count);
    }

    /// <summary>Lays <paramref name="icon"/>, premultiplied, over the opaque picture at (<paramref name="left"/>, <paramref name="top"/>), each pixel <paramref name="scale"/> square.</summary>
    private static void Draw(byte[] pixels, int width, IconImage icon, int left, int top, int scale)
    {
        for (var y = 0; y < icon.Height * scale; y++)
        {
            for (var x = 0; x < icon.Width * scale; x++)
            {
                var from = ((y / scale) * icon.Width + x / scale) * 4;
                var to = ((top + y) * width + left + x) * 4;
                var alpha = icon.Bgra[from + 3];
                for (var channel = 0; channel < 3; channel++)
                {
                    pixels[to + channel] = (byte)Math.Min(255, icon.Bgra[from + channel] + pixels[to + channel] * (255 - alpha) / 255);
                }
            }
        }
    }
}
