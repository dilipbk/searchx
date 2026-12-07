using Windows.Win32;

namespace Ferrolight.Win32;

/// <summary>Which app has the foreground.</summary>
public static class Foreground
{
    /// <summary>The ID of the process whose window has the foreground; 0 if none has.</summary>
    public static int ProcessId
    {
        get
        {
            PInvoke.GetWindowThreadProcessId(PInvoke.GetForegroundWindow(), out var id);
            return (int)id;
        }
    }
}
