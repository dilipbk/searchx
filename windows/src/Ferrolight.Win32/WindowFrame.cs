using System.Text;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Graphics.Dwm;
using Windows.Win32.UI.Controls;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>
/// The panel window's frame as Windows has it: its styles, its rectangles and
/// the windows inside it, for the snapshot mode's report, and two changes to
/// it that are tried there.
/// </summary>
public static unsafe class WindowFrame
{
    /// <summary>The window's styles and rectangles, and those of the windows inside it, relative to its client area.</summary>
    public static string Describe(nint hwnd)
    {
        var window = (HWND)hwnd;
        var style = (uint)PInvoke.GetWindowLong(window, WINDOW_LONG_PTR_INDEX.GWL_STYLE);
        var extended = (uint)PInvoke.GetWindowLong(window, WINDOW_LONG_PTR_INDEX.GWL_EXSTYLE);
        var client = WindowStyle.ClientArea(hwnd);
        PInvoke.GetWindowRect(window, out var outer);
        RECT frame;
        var known = PInvoke.DwmGetWindowAttribute(window, DWMWINDOWATTRIBUTE.DWMWA_EXTENDED_FRAME_BOUNDS, &frame, (uint)sizeof(RECT)).Succeeded;
        var text = new StringBuilder(
            $"style {style:X8}, extended {extended:X8}; client {Show(client)}; window {Show(outer, client)}; frame {(known ? Show(frame, client) : "unknown")}");
        Children(window, client, text, depth: 1);
        return text.ToString();
    }

    /// <summary>Takes back the window's frame from its client area, as if nothing had extended it there.</summary>
    public static bool UnextendFrame(nint hwnd)
    {
        var none = new MARGINS();
        return PInvoke.DwmExtendFrameIntoClientArea((HWND)hwnd, &none).Succeeded;
    }

    /// <summary>Asks Windows 11 for rounded corners, which it gives a window with no frame only when asked.</summary>
    public static bool RoundCorners(nint hwnd)
    {
        var round = DWM_WINDOW_CORNER_PREFERENCE.DWMWCP_ROUND;
        return PInvoke.DwmSetWindowAttribute((HWND)hwnd, DWMWINDOWATTRIBUTE.DWMWA_WINDOW_CORNER_PREFERENCE, &round, sizeof(DWM_WINDOW_CORNER_PREFERENCE)).Succeeded;
    }

    private static void Children(HWND parent, PixelRect client, StringBuilder text, int depth)
    {
        var child = HWND.Null;
        while (!(child = PInvoke.FindWindowEx(parent, child, null, null)).IsNull)
        {
            PInvoke.GetWindowRect(child, out var rect);
            text.Append($"; {new string('>', depth)} {ClassOf(child)} {Show(rect, client)}{(PInvoke.IsWindowVisible(child) ? "" : " (hidden)")}");
            if (depth < 3)
            {
                Children(child, client, text, depth + 1);
            }
        }
    }

    private static string ClassOf(HWND window)
    {
        var name = stackalloc char[256];
        var length = PInvoke.GetClassName(window, name, 256);
        return length > 0 ? new string(name, 0, length) : "a window";
    }

    private static string Show(PixelRect rect) => $"{rect.X},{rect.Y} {rect.Width}×{rect.Height}";

    /// <summary>A rectangle on screen, as its offset from the client area's top left and its size.</summary>
    private static string Show(RECT rect, PixelRect client) =>
        $"{rect.left - client.X:+0;-0;0},{rect.top - client.Y:+0;-0;0} {rect.right - rect.left}×{rect.bottom - rect.top}";
}
