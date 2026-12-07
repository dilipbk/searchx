using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;

namespace Ferrolight.Win32;

/// <summary>
/// The app's own menu while it is open, for the snapshot mode's pictures of the
/// notification-area menu: found on screen, then closed as Esc would close it.
/// </summary>
public static unsafe class OpenMenus
{
    /// <summary>The window class Windows draws every menu in.</summary>
    private const string MenuClass = "#32768";

    /// <summary>Where this app's open menu is on screen, or null when none is open.</summary>
    public static PixelRect? Find()
    {
        var processId = (uint)Environment.ProcessId;
        var window = HWND.Null;
        while (true)
        {
            window = PInvoke.FindWindowEx(HWND.Null, window, MenuClass, null);
            if (window.IsNull)
            {
                return null;
            }
            PInvoke.GetWindowThreadProcessId(window, out var owner);
            if (owner == processId && PInvoke.IsWindowVisible(window) && PInvoke.GetWindowRect(window, out var rect))
            {
                return new PixelRect(rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top);
            }
        }
    }

    /// <summary>Closes the menu that window <paramref name="owner"/> opened. It may be called from any thread.</summary>
    public static void Close(nint owner) => PInvoke.SendMessage((HWND)owner, PInvoke.WM_CANCELMODE, default, default);
}
