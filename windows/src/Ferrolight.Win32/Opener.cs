using System.Runtime.InteropServices;
using Windows.Win32;
using Windows.Win32.UI.Shell;

namespace Ferrolight.Win32;

/// <summary>Opens a Result's locator the way Windows opens it when clicked: a Settings page by its ms-settings: address, the web search by its URL.</summary>
public static unsafe class Opener
{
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
