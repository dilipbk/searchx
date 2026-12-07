using Windows.Win32;

namespace Ferrolight.Win32;

/// <summary>
/// Where the app tells of something that went wrong without stopping it, as
/// the Mac app writes to its log. The app has no console, so each line goes to
/// a debugger's output (DebugView shows it without one), and to standard error
/// for when that is redirected.
/// </summary>
public static class Log
{
    public static void Error(string message)
    {
        var line = $"Ferrolight: {message}";
        PInvoke.OutputDebugString(line + Environment.NewLine);
        Console.Error.WriteLine(line);
    }
}
