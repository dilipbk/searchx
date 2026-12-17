using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>
/// Ferrolight's own icons (ADR 0010, issue #156), drawn by brand/tools/draw.py:
/// the app icon, which Ferrolight.exe carries as Explorer reads it and its
/// windows show, and the .ico files carried inside the app, such as the tray glyph.
/// </summary>
public static unsafe class AppIcon
{
    // The window icons made, by size, kept for the app's life: a window is given the same handles each time.
    private static readonly Dictionary<int, HICON> s_fromExe = [];

    /// <summary>
    /// Gives <paramref name="hwnd"/> Ferrolight's icon from Ferrolight.exe: the
    /// small one for its title bar and the large one for the taskbar and Alt+Tab,
    /// at the scale of the monitor the window is on. False if either could not be made.
    /// </summary>
    public static bool SetOn(nint hwnd)
    {
        var dpi = PInvoke.GetDpiForWindow((HWND)hwnd);
        dpi = dpi == 0 ? 96 : dpi;
        var small = FromExe(PInvoke.GetSystemMetricsForDpi(SYSTEM_METRICS_INDEX.SM_CXSMICON, dpi));
        var big = FromExe(PInvoke.GetSystemMetricsForDpi(SYSTEM_METRICS_INDEX.SM_CXICON, dpi));
        if (small.IsNull || big.IsNull)
        {
            return false;
        }
        PInvoke.SendMessage((HWND)hwnd, PInvoke.WM_SETICON, PInvoke.ICON_SMALL, (nint)small.Value);
        PInvoke.SendMessage((HWND)hwnd, PInvoke.WM_SETICON, PInvoke.ICON_BIG, (nint)big.Value);
        return true;
    }

    /// <summary>Whether <paramref name="hwnd"/> shows Ferrolight's icon, small and large, as <see cref="SetOn"/> gave it.</summary>
    public static bool IsSetOn(nint hwnd)
    {
        var small = (nint)PInvoke.SendMessage((HWND)hwnd, PInvoke.WM_GETICON, PInvoke.ICON_SMALL, 0).Value;
        var big = (nint)PInvoke.SendMessage((HWND)hwnd, PInvoke.WM_GETICON, PInvoke.ICON_BIG, 0).Value;
        return small != 0 && big != 0 && s_fromExe.Values.Any(icon => (nint)icon.Value == small) && s_fromExe.Values.Any(icon => (nint)icon.Value == big);
    }

    /// <summary>
    /// The icon the program at <paramref name="path"/> carries, at <paramref name="size"/>
    /// pixels, as Explorer reads it from the file; null if it carries none.
    /// </summary>
    public static IconImage? FromFile(string path, int size)
    {
        var icon = Extract(path, size);
        if (icon.IsNull)
        {
            return null;
        }
        try
        {
            return Icons.Drawn(icon, size);
        }
        finally
        {
            PInvoke.DestroyIcon(icon);
        }
    }

    private static HICON FromExe(int size)
    {
        if (!s_fromExe.TryGetValue(size, out var icon) && Environment.ProcessPath is string exe)
        {
            icon = Extract(exe, size);
            if (!icon.IsNull)
            {
                s_fromExe[size] = icon;
            }
        }
        return icon;
    }

    private static HICON Extract(string path, int size)
    {
        HICON icon = default;
        HRESULT result;
        fixed (char* file = path)
        {
            // The low word is the large icon's size, the only one asked for.
            result = PInvoke.SHDefExtractIcon(new PCWSTR(file), 0, 0, &icon, null, (uint)size);
        }
        // S_FALSE: the file carries no icon.
        return result.Value == 0 ? icon : HICON.Null;
    }

    /// <summary>The .ico file carried inside the app under <paramref name="name"/>.</summary>
    /// <exception cref="InvalidOperationException">The app carries none of that name.</exception>
    internal static byte[] Carried(string name)
    {
        using var stream = typeof(AppIcon).Assembly.GetManifestResourceStream(name)
            ?? throw new InvalidOperationException($"Ferrolight carries no {name}.");
        var bytes = new byte[stream.Length];
        stream.ReadExactly(bytes);
        return bytes;
    }

    /// <summary>
    /// An icon <paramref name="size"/> pixels square from the picture in
    /// <paramref name="ico"/> nearest that size; null if Windows refused it.
    /// The caller destroys it.
    /// </summary>
    internal static HICON FromIco(byte[] ico, int size)
    {
        var entry = IconDirectory.Nearest(IconDirectory.Read(ico), size);
        // 0x00030000: the version of icon resources since Windows 3.0, which a bitmap or a PNG picture is read as.
        const uint Version = 0x00030000;
        fixed (byte* picture = IconDirectory.Image(ico, entry))
        {
            return PInvoke.CreateIconFromResourceEx(picture, (uint)entry.Length, true, Version, size, size, IMAGE_FLAGS.LR_DEFAULTCOLOR);
        }
    }
}
