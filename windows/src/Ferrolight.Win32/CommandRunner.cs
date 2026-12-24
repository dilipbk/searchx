using System.Runtime.InteropServices;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Security;
using Windows.Win32.System.Registry;
using Windows.Win32.System.Shutdown;
using Windows.Win32.UI.Shell;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>
/// Runs Commands on this PC, as the Mac's CommandRunner. It decides nothing (ADR
/// 0004): it is handed a Command the person chose, and has Windows perform it.
/// A Command that cannot be performed is logged, and the panel says so.
/// </summary>
public static unsafe class CommandRunner
{
    /// <summary>Where Windows keeps whether apps and Windows itself use the light theme.</summary>
    private const string PersonalizeKey = @"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

    /// <summary>Performs <paramref name="command"/>. False, with why logged, if Windows did not.</summary>
    public static bool Run(SystemCommand command)
    {
        var done = command switch
        {
            SystemCommand.Lock => (bool)PInvoke.LockWorkStation(),
            // Sleep, not hibernate, as Start's Sleep; Windows may refuse on a PC that cannot sleep.
            SystemCommand.Sleep => (bool)PInvoke.SetSuspendState(false, false, false),
            SystemCommand.Restart => EndSession(EXIT_WINDOWS_FLAGS.EWX_REBOOT),
            SystemCommand.ShutDown => EndSession(EXIT_WINDOWS_FLAGS.EWX_POWEROFF),
            // An empty bin may report a failure, though there is nothing to empty.
            SystemCommand.EmptyRecycleBin => EmptyRecycleBin() >= 0 || RecycleBinItems() == 0,
            SystemCommand.ToggleDarkMode => ToggleDarkMode(),
            _ => false,
        };
        if (!done)
        {
            Log.Error($"Ferrolight could not {command.Name().ToLowerInvariant()} (error {Marshal.GetLastPInvokeError()}).");
        }
        return done;
    }

    /// <summary>
    /// Restarts or shuts down, as Start does: without forcing, so each app is
    /// asked first and one with unsaved work can hold it up. Needs the shutdown
    /// privilege, which every account that may shut down holds but has to turn on.
    /// </summary>
    private static bool EndSession(EXIT_WINDOWS_FLAGS how) =>
        SetShutdownPrivilege(true)
        && PInvoke.ExitWindowsEx(how, SHUTDOWN_REASON.SHTDN_REASON_MAJOR_OTHER | SHUTDOWN_REASON.SHTDN_REASON_MINOR_OTHER | SHUTDOWN_REASON.SHTDN_REASON_FLAG_PLANNED);

    /// <summary>
    /// Turns this process's shutdown privilege on or off. True once it is as asked:
    /// Windows says so only by the last error, which is ERROR_NOT_ALL_ASSIGNED when
    /// the account does not hold it. Changes nothing else, so CI can check restart
    /// and shut down would be allowed without doing either.
    /// </summary>
    public static bool SetShutdownPrivilege(bool enabled)
    {
        HANDLE token;
        if (!PInvoke.OpenProcessToken(PInvoke.GetCurrentProcess(), TOKEN_ACCESS_MASK.TOKEN_ADJUST_PRIVILEGES | TOKEN_ACCESS_MASK.TOKEN_QUERY, &token))
        {
            return false;
        }
        try
        {
            LUID luid;
            fixed (char* name = PInvoke.SE_SHUTDOWN_NAME)
            {
                if (!PInvoke.LookupPrivilegeValue(null, name, &luid))
                {
                    return false;
                }
            }
            var privileges = new TOKEN_PRIVILEGES { PrivilegeCount = 1 };
            privileges.Privileges.e0 = new LUID_AND_ATTRIBUTES
            {
                Luid = luid,
                Attributes = enabled ? TOKEN_PRIVILEGES_ATTRIBUTES.SE_PRIVILEGE_ENABLED : 0,
            };
            return PInvoke.AdjustTokenPrivileges(token, false, &privileges, 0, null, null)
                && Marshal.GetLastPInvokeError() != (int)WIN32_ERROR.ERROR_NOT_ALL_ASSIGNED;
        }
        finally
        {
            PInvoke.CloseHandle(token);
        }
    }

    /// <summary>
    /// Empties the Recycle Bin on every drive, with no question, progress or sound
    /// from Windows: Ferrolight has asked already. Returns the HRESULT; an empty
    /// bin may report a failure, which leaves it as empty as it was.
    /// </summary>
    public static int EmptyRecycleBin() =>
        PInvoke.SHEmptyRecycleBin(default, (string?)null, PInvoke.SHERB_NOCONFIRMATION | PInvoke.SHERB_NOPROGRESSUI | PInvoke.SHERB_NOSOUND).Value;

    /// <summary>How many items the Recycle Bin holds on every drive; null if Windows cannot say.</summary>
    public static long? RecycleBinItems()
    {
        var info = new SHQUERYRBINFO { cbSize = (uint)sizeof(SHQUERYRBINFO) };
        return PInvoke.SHQueryRecycleBin((string?)null, ref info).Succeeded ? info.i64NumItems : null;
    }

    /// <summary>Whether apps use the light theme, as Settings sets it; null when Windows says nothing (light, its default).</summary>
    public static bool? AppsUseLightTheme() => ReadDword("AppsUseLightTheme") is uint value ? value != 0 : null;

    /// <summary>Whether Windows itself (the taskbar, Start) uses the light theme; null when Windows says nothing.</summary>
    public static bool? SystemUsesLightTheme() => ReadDword("SystemUsesLightTheme") is uint value ? value != 0 : null;

    /// <summary>
    /// Toggles dark mode: apps and Windows both take the opposite of the apps'
    /// theme now (<see cref="DarkMode.NextLight"/>), as Settings writes it, then
    /// every window is told the colours changed, as Settings tells them.
    /// </summary>
    public static bool ToggleDarkMode() => SetLightTheme(DarkMode.NextLight(AppsUseLightTheme() ?? true));

    /// <summary>Has apps and Windows use the light theme, or the dark one, and tells every window.</summary>
    public static bool SetLightTheme(bool light)
    {
        var written = WriteDword("AppsUseLightTheme", light ? 1u : 0u) && WriteDword("SystemUsesLightTheme", light ? 1u : 0u);
        if (written)
        {
            // Every top window is asked in turn, each given a second; off this thread, so a hung one holds up nothing.
            _ = Task.Run(() =>
            {
                fixed (char* area = "ImmersiveColorSet")
                {
                    PInvoke.SendMessageTimeout(new HWND((nint)0xFFFF), PInvoke.WM_SETTINGCHANGE, 0, (nint)area,
                        SEND_MESSAGE_TIMEOUT_FLAGS.SMTO_ABORTIFHUNG, 1000, null);
                }
            });
        }
        return written;
    }

    /// <summary>Whether Windows says this PC can sleep: the S3 sleep state or Modern Standby. For the self-check's report.</summary>
    public static string SleepStates()
    {
        if (!PInvoke.GetPwrCapabilities(out var capabilities))
        {
            return "unknown";
        }
        return $"S3 {(capabilities.SystemS3 ? "yes" : "no")}, Modern Standby {(capabilities.AoAc ? "yes" : "no")}";
    }

    private static uint? ReadDword(string name)
    {
        uint value;
        var size = (uint)sizeof(uint);
        fixed (char* key = PersonalizeKey)
        fixed (char* valueName = name)
        {
            return PInvoke.RegGetValue(HKEY.HKEY_CURRENT_USER, key, valueName, REG_ROUTINE_FLAGS.RRF_RT_REG_DWORD, null, &value, &size) == WIN32_ERROR.NO_ERROR
                ? value
                : null;
        }
    }

    private static bool WriteDword(string name, uint value)
    {
        fixed (char* key = PersonalizeKey)
        fixed (char* valueName = name)
        {
            return PInvoke.RegSetKeyValue(HKEY.HKEY_CURRENT_USER, key, valueName, (uint)REG_VALUE_TYPE.REG_DWORD, &value, sizeof(uint)) == WIN32_ERROR.NO_ERROR;
        }
    }

    /// <summary>
    /// Sends the file at <paramref name="path"/> to the Recycle Bin, as Explorer's
    /// Delete does, showing nothing. For the self-check, so emptying the bin has
    /// something to empty. True once it is gone from its folder.
    /// </summary>
    public static bool Recycle(string path)
    {
        fixed (char* from = path + "\0\0")
        {
            var operation = new SHFILEOPSTRUCTW
            {
                wFunc = 3, // FO_DELETE
                pFrom = from,
                fFlags = 0x0040 | 0x0010 | 0x0004 | 0x0400, // FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_SILENT, FOF_NOERRORUI
            };
            return PInvoke.SHFileOperation(ref operation) == 0 && !File.Exists(path);
        }
    }
}
