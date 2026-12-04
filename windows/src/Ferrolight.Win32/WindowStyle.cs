using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>The panel's window style: a tool window, which Windows leaves out of the taskbar and Alt+Tab.</summary>
public static class WindowStyle
{
    public static void MakeToolWindow(nint hwnd)
    {
        var style = (WINDOW_EX_STYLE)PInvoke.GetWindowLong((HWND)hwnd, WINDOW_LONG_PTR_INDEX.GWL_EXSTYLE);
        style = (style | WINDOW_EX_STYLE.WS_EX_TOOLWINDOW) & ~WINDOW_EX_STYLE.WS_EX_APPWINDOW;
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

    public static bool IsToolWindow(nint hwnd) =>
        ((WINDOW_EX_STYLE)PInvoke.GetWindowLong((HWND)hwnd, WINDOW_LONG_PTR_INDEX.GWL_EXSTYLE)).HasFlag(WINDOW_EX_STYLE.WS_EX_TOOLWINDOW);

    public static bool IsTopmost(nint hwnd) =>
        ((WINDOW_EX_STYLE)PInvoke.GetWindowLong((HWND)hwnd, WINDOW_LONG_PTR_INDEX.GWL_EXSTYLE)).HasFlag(WINDOW_EX_STYLE.WS_EX_TOPMOST);
}
