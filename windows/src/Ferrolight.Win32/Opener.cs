using System.Runtime.InteropServices;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.UI.Shell;

namespace Ferrolight.Win32;

/// <summary>
/// Opens a Result's locator the way Windows opens it when clicked: an app
/// through Start's app list, a Settings page by its ms-settings: address, the
/// web search by its URL.
/// </summary>
public static unsafe class Opener
{
    /// <summary>
    /// Opens the app whose AppUserModelID is <paramref name="aumid"/>, as Start does:
    /// a desktop app through its shortcut, with its arguments and working folder,
    /// and a Store app by its app ID. Windows starts a Store app from another
    /// process, not from this one, so while Ferrolight still has the foreground it
    /// lets any process take it, and the app comes to the front. Returns 0 once
    /// Windows took it, or the Win32 error.
    /// </summary>
    public static int OpenApp(string aumid)
    {
        PInvoke.AllowSetForegroundWindow(PInvoke.ASFW_ANY);
        return Open(AppLocator.OpenAddress(aumid));
    }

    /// <summary>Opens <paramref name="locator"/>. Returns 0 once Windows took it, or the Win32 error.</summary>
    public static int Open(string locator)
    {
        fixed (char* verb = "open")
        fixed (char* file = locator)
        {
            var info = new SHELLEXECUTEINFOW
            {
                cbSize = (uint)sizeof(SHELLEXECUTEINFOW),
                lpVerb = verb,
                lpFile = file,
                nShow = 1, // SW_SHOWNORMAL
            };
            return PInvoke.ShellExecuteEx(ref info) ? 0 : Marshal.GetLastPInvokeError();
        }
    }
}
