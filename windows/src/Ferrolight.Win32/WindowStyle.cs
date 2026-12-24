using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>The window style of the panel and of the line that says something was copied: a tool window, which Windows leaves out of the taskbar and Alt+Tab.</summary>
public static class WindowStyle
{
    /// <summary>Makes the window a tool window; unless it <paramref name="takesKeyboard"/>, a click on it leaves the app in front in front.</summary>
    public static void MakeToolWindow(nint hwnd, bool takesKeyboard = true)
    {
        var style = (WINDOW_EX_STYLE)PInvoke.GetWindowLong((HWND)hwnd, WINDOW_LONG_PTR_INDEX.GWL_EXSTYLE);
        style = (style | WINDOW_EX_STYLE.WS_EX_TOOLWINDOW) & ~WINDOW_EX_STYLE.WS_EX_APPWINDOW;
        style |= takesKeyboard ? 0 : WINDOW_EX_STYLE.WS_EX_NOACTIVATE;
        PInvoke.SetWindowLong((HWND)hwnd, WINDOW_LONG_PTR_INDEX.GWL_EXSTYLE, (int)style);
    }

    /// <summary>Puts the window in front with the keyboard, as Windows allows the app that received the hotkey.</summary>
    public static bool BringToFront(nint hwnd) => PInvoke.SetForegroundWindow((HWND)hwnd);

    /// <summary>
    /// Where the window's client area is on screen, in physical pixels: the panel
    /// as it is seen. A Windows 11 window's outer size also counts its invisible
    /// resize borders, so the panel is placed and checked by this instead.
    /// </summary>
    public static PixelRect ClientArea(nint hwnd)
    {
        PInvoke.GetClientRect((HWND)hwnd, out var client);
        var origin = new System.Drawing.Point(0, 0);
        PInvoke.ClientToScreen((HWND)hwnd, ref origin);
        return new PixelRect(origin.X, origin.Y, client.right - client.left, client.bottom - client.top);
    }

    /// <summary>
    /// Whether the window is the one seen at the centre of <paramref name="area"/>:
    /// false when another window, such as the Start menu, covers it there.
    /// </summary>
    public static bool IsSeenAt(nint hwnd, PixelRect area)
    {
        var centre = new System.Drawing.Point(area.X + area.Width / 2, area.Y + area.Height / 2);
        var seen = PInvoke.GetAncestor(PInvoke.WindowFromPoint(centre), GET_ANCESTOR_FLAGS.GA_ROOT);
        return seen == (HWND)hwnd;
    }

    public static bool IsToolWindow(nint hwnd) =>
        ((WINDOW_EX_STYLE)PInvoke.GetWindowLong((HWND)hwnd, WINDOW_LONG_PTR_INDEX.GWL_EXSTYLE)).HasFlag(WINDOW_EX_STYLE.WS_EX_TOOLWINDOW);

    /// <summary>Whether the window is the one in front, the one the keyboard types into.</summary>
    public static bool IsInFront(nint hwnd) => PInvoke.GetForegroundWindow() == (HWND)hwnd;

    /// <summary>Whether the window is shown; unlike WinUI's own, it can be asked from any thread.</summary>
    public static bool IsVisible(nint hwnd) => PInvoke.IsWindowVisible((HWND)hwnd);
}
