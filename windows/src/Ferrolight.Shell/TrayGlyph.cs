namespace Ferrolight.Shell;

/// <summary>Whether the taskbar is light or dark, which decides the tray glyph's colour.</summary>
public enum TaskbarTheme
{
    Light,
    Dark,
}

/// <summary>
/// Ferrolight's glyph in the notification area (ADR 0010, issue #156): the F and
/// its parallelogram in one colour, dark on a light taskbar and white on a dark
/// one, drawn by brand/tools/draw.py and carried inside the app.
/// </summary>
public static class TrayGlyph
{
    /// <summary>
    /// The taskbar's theme. Windows' own mode colours it (Settings, Personalization,
    /// Colors, "Choose your default Windows mode", which is
    /// <paramref name="systemUsesLightTheme"/>; unset, Windows 11 is light), not the
    /// apps' mode. A contrast theme colours it with the theme's background,
    /// <paramref name="background"/> as GetSysColor gives it (0x00BBGGRR).
    /// </summary>
    public static TaskbarTheme For(bool? systemUsesLightTheme, bool highContrast, uint background)
    {
        if (!highContrast)
        {
            return systemUsesLightTheme ?? true ? TaskbarTheme.Light : TaskbarTheme.Dark;
        }
        // Relative luminance, near enough for telling a light background from a dark one.
        var (r, g, b) = (background & 0xFF, (background >> 8) & 0xFF, (background >> 16) & 0xFF);
        return 0.2126 * r + 0.7152 * g + 0.0722 * b > 127.5 ? TaskbarTheme.Light : TaskbarTheme.Dark;
    }

    /// <summary>The name the glyph for <paramref name="theme"/> is carried under: its file's name in brand/glyph.</summary>
    public static string ResourceName(TaskbarTheme theme) => theme == TaskbarTheme.Light ? "tray-glyph-light.ico" : "tray-glyph-dark.ico";
}
