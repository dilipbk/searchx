using System.Runtime.InteropServices;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Security;
using Windows.Win32.System.Threading;

namespace Ferrolight.Win32;

/// <summary>
/// The app in front: its window, the program it runs, and whether Windows lets
/// Ferrolight type into it. A clipboard entry records the app it was copied
/// from by the window in front as it was copied, as the Mac records the app in
/// front; pasting returns to the window that was in front before the panel.
/// </summary>
public static unsafe class ForegroundApp
{
    // A Store app's window is one of the Application Frame Host's, around the app's own core window.
    private const string FrameHost = "ApplicationFrameHost.exe";
    private const string CoreWindowClass = "Windows.UI.Core.CoreWindow";

    /// <summary>The window in front now; 0 if none is.</summary>
    public static nint Window => PInvoke.GetForegroundWindow();

    /// <summary>Whether <paramref name="window"/> is still a window.</summary>
    public static bool Exists(nint window) => window != 0 && PInvoke.IsWindow((HWND)window);

    /// <summary>
    /// The full path of the program whose window <paramref name="window"/> is,
    /// for a Store app the app's own rather than its frame's; null if it could
    /// not be read.
    /// </summary>
    public static string? ProgramPath(nint window)
    {
        if (window == 0 || ProcessPath(ProcessOf(window)) is not string path)
        {
            return null;
        }
        if (Path.GetFileName(path).Equals(FrameHost, StringComparison.OrdinalIgnoreCase))
        {
            fixed (char* className = CoreWindowClass)
            {
                var core = PInvoke.FindWindowEx((HWND)window, HWND.Null, className, (PCWSTR)null);
                if (!core.IsNull && ProcessPath(ProcessOf(core)) is string app)
                {
                    return app;
                }
            }
        }
        return path;
    }

    /// <summary>
    /// Whether Windows lets Ferrolight type into <paramref name="window"/>: not
    /// into an app of a higher integrity level, as one run as administrator is
    /// when Ferrolight is not, nor one whose level cannot be read.
    /// </summary>
    public static bool CanTypeInto(nint window) =>
        OwnIntegrityLevel is uint own && Integrity.CanTypeInto(own, IntegrityLevel(ProcessOf(window)));

    /// <summary>Ferrolight's own integrity level, such as 0x2000 for medium; null if it could not be read.</summary>
    public static uint? OwnIntegrityLevel => LevelOfProcess(PInvoke.GetCurrentProcess());

    /// <summary>Asks Windows to bring <paramref name="window"/> to the front; allowed while Ferrolight had the last input, as on pressing Enter in its panel.</summary>
    public static bool BringToFront(nint window) => PInvoke.SetForegroundWindow((HWND)window);

    private static uint ProcessOf(nint window)
    {
        uint id;
        PInvoke.GetWindowThreadProcessId((HWND)window, &id);
        return id;
    }

    /// <summary>The AppUserModelID the process of <paramref name="window"/> runs under, as a Store app's does; null when it has none, or it could not be read.</summary>
    public static string? ProcessAumid(nint window) => ReadProcess(ProcessOf(window), static process =>
    {
        // The length is given only for a process that has one.
        uint length = 0;
        if (PInvoke.GetApplicationUserModelId(process, &length, null) != WIN32_ERROR.ERROR_INSUFFICIENT_BUFFER)
        {
            return null;
        }
        var id = new char[length];
        fixed (char* start = id)
        {
            return PInvoke.GetApplicationUserModelId(process, &length, start) == WIN32_ERROR.ERROR_SUCCESS ? new string(start) : null;
        }
    });

    private static string? ProcessPath(uint processId) => ReadProcess(processId, static process =>
    {
        Span<char> path = stackalloc char[1024];
        var length = (uint)path.Length;
        fixed (char* start = path)
        {
            return PInvoke.QueryFullProcessImageName(process, PROCESS_NAME_FORMAT.PROCESS_NAME_WIN32, start, &length)
                ? new string(path[..(int)length])
                : null;
        }
    });

    private delegate T? ProcessCall<T>(HANDLE process);

    /// <summary>What <paramref name="read"/> says of the process numbered <paramref name="processId"/>; null when it cannot be opened.</summary>
    private static T? ReadProcess<T>(uint processId, ProcessCall<T> read)
    {
        if (processId == 0)
        {
            return default;
        }
        var process = PInvoke.OpenProcess(PROCESS_ACCESS_RIGHTS.PROCESS_QUERY_LIMITED_INFORMATION, false, processId);
        if (process.IsNull)
        {
            return default;
        }
        try
        {
            return read(process);
        }
        finally
        {
            PInvoke.CloseHandle(process);
        }
    }

    private static uint? IntegrityLevel(uint processId) => ReadProcess(processId, LevelOfProcess);

    /// <summary>The mandatory integrity level of <paramref name="process"/>'s token; null if it could not be read, as for most apps run as administrator.</summary>
    private static uint? LevelOfProcess(HANDLE process)
    {
        HANDLE token;
        if (!PInvoke.OpenProcessToken(process, TOKEN_ACCESS_MASK.TOKEN_QUERY, &token))
        {
            return null;
        }
        try
        {
            uint length;
            PInvoke.GetTokenInformation(token, TOKEN_INFORMATION_CLASS.TokenIntegrityLevel, null, 0, &length);
            if (length == 0)
            {
                return null;
            }
            var buffer = new byte[length];
            fixed (byte* start = buffer)
            {
                if (!PInvoke.GetTokenInformation(token, TOKEN_INFORMATION_CLASS.TokenIntegrityLevel, start, length, &length))
                {
                    return null;
                }
                var sid = ((TOKEN_MANDATORY_LABEL*)start)->Label.Sid;
                var count = *PInvoke.GetSidSubAuthorityCount(sid);
                return count == 0 ? null : *PInvoke.GetSidSubAuthority(sid, (uint)(count - 1));
            }
        }
        finally
        {
            PInvoke.CloseHandle(token);
        }
    }
}

/// <summary>Pastes what is on the clipboard into the app in front, as a person would with Ctrl+V.</summary>
public static class Paster
{
    private const int VkControl = 0x11;

    /// <summary>How long the keys of a hotkey are waited for: a person lets go within a moment.</summary>
    private static readonly TimeSpan LetsGoWithin = TimeSpan.FromSeconds(1);

    /// <summary>
    /// Waits up to <paramref name="timeout"/> for <paramref name="window"/> to be
    /// in front, then a moment more for it to take the keyboard, and sends
    /// Ctrl+V, letting go of Alt first if it is still held from Alt+Enter. After a
    /// hotkey (<paramref name="afterHotKey"/>) its modifiers are waited for first, as
    /// with them let go for the person its key would go on typing into the app; those
    /// held for longer are let go all the same. False, sending nothing, if the window
    /// did not come to the front. Waits, so call it off the interface's thread.
    /// </summary>
    public static bool PasteInto(nint window, TimeSpan timeout, bool afterHotKey = false)
    {
        var until = DateTime.UtcNow + timeout;
        while (ForegroundApp.Window != window)
        {
            if (DateTime.UtcNow > until)
            {
                return false;
            }
            Thread.Sleep(10);
        }
        Thread.Sleep(50);
        for (var waits = DateTime.UtcNow + LetsGoWithin;
            afterHotKey && DateTime.UtcNow < waits && (IsHeld(VkControl) || PasteKeys.Held(IsHeld).Count > 0);)
        {
            Thread.Sleep(10);
        }
        // Another app came in front while they were waited for.
        if (afterHotKey && ForegroundApp.Window != window)
        {
            return false;
        }
        Keyboard.Send(PasteKeys.Strokes(PasteKeys.Held(IsHeld)));
        return true;
    }

    /// <summary>Whether the key <paramref name="virtualKey"/> is held down now.</summary>
    private static bool IsHeld(int virtualKey) => PInvoke.GetAsyncKeyState(virtualKey) < 0;
}
