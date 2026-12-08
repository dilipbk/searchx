using System.Runtime.InteropServices;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.UI.Shell;

namespace Ferrolight.Win32;

/// <summary>
/// Opens a Result's locator the way Windows opens it when clicked: an app
/// through Start's app list, a file or folder as a double-click in Explorer
/// does, a Settings page by its ms-settings: address, the web search by its URL.
/// </summary>
public static unsafe class Opener
{
    /// <summary>What <see cref="OpenPath"/> returns, without asking Windows, for a path that is no longer there: ERROR_FILE_NOT_FOUND.</summary>
    public const int Gone = 2;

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

    /// <summary>
    /// Opens the file or folder at <paramref name="path"/> with its default action,
    /// as a double-click in Explorer does: a file in its app, a folder in Explorer.
    /// What opens it is started by Windows, so while Ferrolight still has the
    /// foreground it lets any process take it. A path that is no longer there is
    /// not handed to Windows, which would show an error box: it returns
    /// <see cref="Gone"/>, as the Mac only logs it. Checking reads the path's
    /// attributes and opens nothing, so a cloud file is not downloaded by it.
    /// Returns 0 once Windows took it, or the Win32 error.
    /// </summary>
    public static int OpenPath(string path)
    {
        if (!Path.Exists(path))
        {
            return Gone;
        }
        PInvoke.AllowSetForegroundWindow(PInvoke.ASFW_ANY);
        return Open(path, verb: null);
    }

    /// <summary>Opens <paramref name="locator"/> with the "open" verb. Returns 0 once Windows took it, or the Win32 error.</summary>
    public static int Open(string locator) => Open(locator, "open");

    /// <summary>Opens <paramref name="locator"/> with <paramref name="verb"/>, or its default action when null.</summary>
    private static int Open(string locator, string? verb)
    {
        fixed (char* verbText = verb)
        fixed (char* file = locator)
        {
            var info = new SHELLEXECUTEINFOW
            {
                cbSize = (uint)sizeof(SHELLEXECUTEINFOW),
                lpVerb = verbText,
                lpFile = file,
                nShow = 1, // SW_SHOWNORMAL
            };
            return PInvoke.ShellExecuteEx(ref info) ? 0 : Marshal.GetLastPInvokeError();
        }
    }
}
