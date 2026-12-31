using System.Runtime.InteropServices;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.UI.Shell;

namespace Ferrolight.Win32;

/// <summary>
/// Opens a Result's locator the way Windows opens it when clicked: an app
/// through Start's app list, a file or folder as a double-click in Explorer
/// does, a Settings page by its ms-settings: address, the web search by its URL,
/// a Quicklink by its address.
/// </summary>
public static unsafe class Opener
{
    /// <summary>
    /// What <see cref="OpenPath"/> returns, without asking Windows, for a path that
    /// is no longer there; never an error Windows itself returns (#90).
    /// </summary>
    public const int Gone = OpenFailure.Gone;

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

    /// <summary>
    /// Opens the text file at <paramref name="path"/>, such as settings.toml, in the
    /// app Windows opens its type with, or in Notepad when Windows has none for it.
    /// Returns 0 once Windows took it, or the Win32 error.
    /// </summary>
    public static int OpenTextFile(string path)
    {
        if (!Path.Exists(path))
        {
            return Gone;
        }
        PInvoke.AllowSetForegroundWindow(PInvoke.ASFW_ANY);
        var opened = Open(path, verb: null, WorkingFolder(path));
        // ERROR_NO_ASSOCIATION, or the shell's older SE_ERR_NOASSOC: no app for .toml.
        return opened is 1155 or 31
            ? Open(Path.Combine(Environment.SystemDirectory, "notepad.exe"), "open", WorkingFolder(path), $"\"{path}\"")
            : opened;
    }

    /// <summary>Opens <paramref name="locator"/> with the "open" verb. Returns 0 once Windows took it, or the Win32 error.</summary>
    public static int Open(string locator) => Open(locator, "open", workingFolder: null);

    /// <summary>
    /// Opens a Quicklink's <paramref name="address"/>, as the core gives it, in the
    /// app Windows opens its scheme with (ADR 0019). One no app opens is not handed
    /// to Windows, which would offer to look for one in the Store: it returns
    /// <see cref="OpenFailure.NoApp"/>, and nor does Windows show an error of its
    /// own, as the row says what failed. Returns 0 once Windows took it, or the Win32 error.
    /// </summary>
    public static int OpenAddress(string address)
    {
        if (!HasApp(address))
        {
            return OpenFailure.NoApp;
        }
        PInvoke.AllowSetForegroundWindow(PInvoke.ASFW_ANY);
        return Open(address, "open", workingFolder: null, quietly: true);
    }

    /// <summary>
    /// Whether an app opens addresses with <paramref name="address"/>'s scheme: Windows
    /// has a name for it. The name, rather than the program, as an app from the
    /// Store has no program of its own there.
    /// </summary>
    public static bool HasApp(string address) =>
        Associated(address[..Math.Max(0, address.IndexOf(':'))], ASSOCSTR.ASSOCSTR_FRIENDLYAPPNAME, "open", ASSOCF.ASSOCF_IS_PROTOCOL) is not null;

    /// <summary>
    /// Runs <paramref name="launch"/>'s program as administrator, with the "runas"
    /// verb, as Explorer's "Run as administrator" does: Windows asks the person to
    /// allow it (User Account Control) and starts it. A program that is no longer
    /// there is not handed to Windows: it returns <see cref="Gone"/>. Returns 0 once
    /// Windows took it, or the Win32 error, ERROR_CANCELLED when the person said no.
    /// </summary>
    public static int RunAsAdministrator(ElevatedLaunch launch)
    {
        if (!Path.Exists(launch.File))
        {
            return Gone;
        }
        PInvoke.AllowSetForegroundWindow(PInvoke.ASFW_ANY);
        return Open(launch.File, "runas", launch.Folder, launch.Arguments.Length > 0 ? launch.Arguments : null);
    }

    /// <summary>
    /// The command Windows registers to run a PowerShell script, with "%1" for the
    /// script: its "Run with PowerShell" (the .ps1 type's verb "0"), or where that is
    /// missing, as on Windows Server, its "Windows.PowerShell.Run"; null when there
    /// is neither. Read from Windows each time, so Ferrolight runs scripts the way
    /// Windows itself does, execution policy and all.
    /// </summary>
    public static string? PowerShellCommand() => Command(".ps1", "0") ?? Command(".ps1", "Windows.PowerShell.Run");

    /// <summary>The command Windows runs for <paramref name="extension"/>'s <paramref name="verb"/>; null when the type has no such verb.</summary>
    public static string? Command(string extension, string verb) => Associated(extension, ASSOCSTR.ASSOCSTR_COMMAND, verb);

    /// <summary>
    /// The command Windows runs for <paramref name="extension"/>'s "runas" verb,
    /// Explorer's "Run as administrator"; null when the type has none. For CI, to
    /// show each type Ferrolight runs as administrator is one Windows can elevate.
    /// </summary>
    public static string? RunAsCommand(string extension) => Associated(extension, ASSOCSTR.ASSOCSTR_COMMAND, "runas");

    /// <summary>The program Windows opens files of type <paramref name="extension"/> with by default; null when none.</summary>
    public static string? DefaultProgram(string extension) => Associated(extension, ASSOCSTR.ASSOCSTR_EXECUTABLE, "open");

    /// <summary>What Windows associates with <paramref name="extension"/> and <paramref name="verb"/> (a command, or a program); null when nothing is. A scheme is asked for with <paramref name="kind"/>.</summary>
    internal static string? Associated(string extension, ASSOCSTR what, string verb, ASSOCF kind = 0)
    {
        var how = ASSOCF.ASSOCF_INIT_IGNOREUNKNOWN | kind;
        uint length = 0;
        fixed (char* type = extension)
        fixed (char* verbText = verb)
        {
            // S_FALSE, with the length needed, when no buffer is given.
            if (PInvoke.AssocQueryString(how, what, type, verbText, default, &length).Failed || length == 0)
            {
                return null;
            }
            var buffer = new char[length];
            fixed (char* text = buffer)
            {
                if (PInvoke.AssocQueryString(how, what, type, verbText, text, &length).Failed)
                {
                    return null;
                }
            }
            var read = new string(buffer, 0, (int)Math.Max(0, length - 1));
            return read.Length > 0 ? read : null;
        }
    }

    /// <summary>
    /// Opens <paramref name="locator"/> with <paramref name="verb"/>, or its default
    /// action when null, in <paramref name="workingFolder"/>, or Ferrolight's own when null,
    /// with <paramref name="arguments"/> when given. Windows shows what went wrong
    /// itself, unless <paramref name="quietly"/>.
    /// </summary>
    private static int Open(string locator, string? verb, string? workingFolder, string? arguments = null, bool quietly = false)
    {
        fixed (char* verbText = verb)
        fixed (char* file = locator)
        fixed (char* folder = workingFolder)
        fixed (char* parameters = arguments)
        {
            var info = new SHELLEXECUTEINFOW
            {
                cbSize = (uint)sizeof(SHELLEXECUTEINFOW),
                fMask = quietly ? PInvoke.SEE_MASK_FLAG_NO_UI : 0,
                lpVerb = verbText,
                lpFile = file,
                lpParameters = parameters,
                lpDirectory = folder,
                nShow = 1, // SW_SHOWNORMAL
            };
            return PInvoke.ShellExecuteEx(ref info) ? 0 : Marshal.GetLastPInvokeError();
        }
    }
}
