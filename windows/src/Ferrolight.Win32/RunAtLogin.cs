using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.System.Registry;

namespace Ferrolight.Win32;

/// <summary>
/// Start at login (general.start_at_login) through the per-user Run key, as
/// ADR 0007 decides for an unpackaged app: the value named Ferrolight is the
/// program's path, quoted, written or taken away as Shell's StartAtLogin says.
/// Windows' Startup apps page can still turn it off without touching it.
/// </summary>
public static unsafe class RunAtLogin
{
    /// <summary>The per-user Run key, under HKEY_CURRENT_USER.</summary>
    public const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";

    /// <summary>Ferrolight's value under <paramref name="key"/> (the Run key, or another for tests); null when there is none.</summary>
    public static string? Read(string key = RunKey)
    {
        uint size = 0;
        fixed (char* subKey = key)
        fixed (char* name = StartAtLogin.ValueName)
        {
            if (PInvoke.RegGetValue(HKEY.HKEY_CURRENT_USER, subKey, name, REG_ROUTINE_FLAGS.RRF_RT_REG_SZ, null, null, &size) != WIN32_ERROR.NO_ERROR || size == 0)
            {
                return null;
            }
            var buffer = new char[size / sizeof(char)];
            fixed (char* text = buffer)
            {
                if (PInvoke.RegGetValue(HKEY.HKEY_CURRENT_USER, subKey, name, REG_ROUTINE_FLAGS.RRF_RT_REG_SZ, null, text, &size) != WIN32_ERROR.NO_ERROR)
                {
                    return null;
                }
            }
            return new string(buffer).TrimEnd('\0');
        }
    }

    /// <summary>
    /// Makes Ferrolight start at login, or not, as <paramref name="wanted"/>, for the
    /// program at <paramref name="exePath"/>: the value is written when missing or
    /// naming another path, as after the folder was moved, and taken away when not
    /// wanted. False if the registry refused.
    /// </summary>
    public static bool Apply(bool wanted, string exePath, string key = RunKey)
    {
        fixed (char* subKey = key)
        fixed (char* name = StartAtLogin.ValueName)
        {
            switch (StartAtLogin.Step(wanted, Read(key), exePath))
            {
                case StartAtLoginStep.Write:
                    var command = StartAtLogin.Command(exePath) + "\0";
                    fixed (char* data = command)
                    {
                        return PInvoke.RegSetKeyValue(HKEY.HKEY_CURRENT_USER, subKey, name, (uint)REG_VALUE_TYPE.REG_SZ, data, (uint)(command.Length * sizeof(char))) == WIN32_ERROR.NO_ERROR;
                    }
                case StartAtLoginStep.Remove:
                    return PInvoke.RegDeleteKeyValue(HKEY.HKEY_CURRENT_USER, subKey, name) is WIN32_ERROR.NO_ERROR or WIN32_ERROR.ERROR_FILE_NOT_FOUND;
                default:
                    return true;
            }
        }
    }

    /// <summary>Removes <paramref name="key"/> under HKEY_CURRENT_USER with everything in it; for the tests' own keys only.</summary>
    public static void DeleteKey(string key)
    {
        fixed (char* subKey = key)
        {
            PInvoke.RegDeleteTree(HKEY.HKEY_CURRENT_USER, subKey);
        }
    }
}
