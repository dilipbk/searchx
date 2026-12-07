using System.Diagnostics;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>
/// Where Windows sends the keys now, described for the self-check's report:
/// when what it types does not arrive, this says whether another window was in
/// front and whose it was, which window had the keyboard, and whether a menu
/// was taking them.
/// </summary>
public static unsafe class KeyboardFocus
{
    public static string Describe(nint panel)
    {
        var front = PInvoke.GetForegroundWindow();
        if (front.IsNull)
        {
            return "no window is in front";
        }
        var thread = PInvoke.GetWindowThreadProcessId(front, out var processId);
        var info = new GUITHREADINFO { cbSize = (uint)sizeof(GUITHREADINFO) };
        var known = PInvoke.GetGUIThreadInfo(thread, ref info);
        const GUITHREADINFO_FLAGS menuModes = GUITHREADINFO_FLAGS.GUI_INMENUMODE | GUITHREADINFO_FLAGS.GUI_SYSTEMMENUMODE | GUITHREADINFO_FLAGS.GUI_POPUPMENUMODE;
        var inFront = front == (HWND)panel ? "the panel" : $"{ClassOf(front)} of {ProcessName(processId)}";
        return known
            ? $"in front: {inFront}; keyboard: {ClassOf(info.hwndFocus)}; menu mode: {((info.flags & menuModes) != 0 ? "on" : "off")}"
            : $"in front: {inFront}";
    }

    /// <summary>
    /// The process numbered <paramref name="id"/>, which owns a window: "this
    /// process" for Ferrolight's own, else its name and number. Windows gives 0
    /// for a window that has closed, so 0 is said to be a process that has ended.
    /// </summary>
    public static string ProcessName(uint id) => ProcessName(id, self: Environment.ProcessId);

    /// <summary>As <see cref="ProcessName(uint)"/>, with <paramref name="self"/> as Ferrolight's own process.</summary>
    public static string ProcessName(uint id, int self)
    {
        if (id == 0)
        {
            return "a process that has ended";
        }
        if (id == self)
        {
            return "this process";
        }
        try
        {
            using var process = Process.GetProcessById((int)id);
            return $"{process.ProcessName} ({id})";
        }
        catch (Exception exception) when (exception is ArgumentException or InvalidOperationException)
        {
            // It ended, or was never there.
            return $"process {id}";
        }
    }

    private static string ClassOf(HWND window)
    {
        if (window.IsNull)
        {
            return "no window";
        }
        var name = stackalloc char[256];
        var length = PInvoke.GetClassName(window, name, 256);
        return length > 0 ? new string(name, 0, length) : "a window";
    }
}
