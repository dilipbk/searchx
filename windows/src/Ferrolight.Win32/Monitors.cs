using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Graphics.Gdi;
using Windows.Win32.UI.HiDpi;

namespace Ferrolight.Win32;

/// <summary>The monitors the panel can open on.</summary>
public static class Monitors
{
    /// <summary>
    /// The work area (the monitor less the taskbar) of the monitor the pointer is
    /// on, in physical pixels, and its scale (1.0 at 96 DPI).
    /// </summary>
    public static (PixelRect WorkArea, double Scale) UnderPointer()
    {
        PInvoke.GetCursorPos(out var pointer);
        var monitor = PInvoke.MonitorFromPoint(pointer, MONITOR_FROM_FLAGS.MONITOR_DEFAULTTONEAREST);
        var info = new MONITORINFO { cbSize = (uint)System.Runtime.CompilerServices.Unsafe.SizeOf<MONITORINFO>() };
        PInvoke.GetMonitorInfo(monitor, ref info);
        var work = info.rcWork;
        var scale = PInvoke.GetDpiForMonitor(monitor, MONITOR_DPI_TYPE.MDT_EFFECTIVE_DPI, out var dpi, out _).Succeeded ? dpi / 96.0 : 1.0;
        return (new PixelRect(work.left, work.top, work.right - work.left, work.bottom - work.top), scale);
    }
}
