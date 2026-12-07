using Windows.Win32;
using Windows.Win32.Foundation;

namespace Ferrolight.Win32;

/// <summary>Other apps' top-level windows, for the self-check: found by class and title, and closed.</summary>
public static unsafe class TopWindows
{
    /// <summary>A visible top-level window of class <paramref name="className"/> titled <paramref name="title"/>, or 0 if none is open.</summary>
    public static nint Find(string className, string title)
    {
        var window = HWND.Null;
        Span<char> text = stackalloc char[512];
        while (true)
        {
            window = PInvoke.FindWindowEx(HWND.Null, window, className, null);
            if (window.IsNull)
            {
                return 0;
            }
            fixed (char* start = text)
            {
                var length = PInvoke.GetWindowText(window, start, text.Length);
                if (PInvoke.IsWindowVisible(window) && text[..length].SequenceEqual(title))
                {
                    return window;
                }
            }
        }
    }

    /// <summary>Asks window <paramref name="window"/> to close, as its close button does.</summary>
    public static void Close(nint window) => PInvoke.PostMessage((HWND)window, PInvoke.WM_CLOSE, default, default);
}
