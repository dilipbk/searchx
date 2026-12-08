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
    /// As Explorer does, a file is opened with its own folder as the working
    /// folder, so a script or a program that reads files beside it finds them,
    /// and nothing is written into Ferrolight's folder (#76).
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
        return Open(path, verb: null, WorkingFolder(path));
    }

    /// <summary>
    /// The folder a file at <paramref name="path"/> is opened in: the folder it is
    /// in. A folder, a drive's root included, has none, as in Explorer.
    /// </summary>
    private static string? WorkingFolder(string path) =>
        Directory.Exists(path) ? null : Path.GetDirectoryName(path);

    /// <summary>Opens <paramref name="locator"/> with the "open" verb. Returns 0 once Windows took it, or the Win32 error.</summary>
    public static int Open(string locator) => Open(locator, "open", workingFolder: null);

    /// <summary>
    /// Opens <paramref name="locator"/> with <paramref name="verb"/>, or its default
    /// action when null, in <paramref name="workingFolder"/>, or Ferrolight's own when null.
    /// </summary>
    private static int Open(string locator, string? verb, string? workingFolder)
    {
        fixed (char* verbText = verb)
        fixed (char* file = locator)
        fixed (char* folder = workingFolder)
        {
            var info = new SHELLEXECUTEINFOW
            {
                cbSize = (uint)sizeof(SHELLEXECUTEINFOW),
                lpVerb = verbText,
                lpFile = file,
                lpDirectory = folder,
                nShow = 1, // SW_SHOWNORMAL
            };
            return PInvoke.ShellExecuteEx(ref info) ? 0 : Marshal.GetLastPInvokeError();
        }
    }
}
