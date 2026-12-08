using Windows.Win32;
using Windows.Win32.Foundation;

namespace Ferrolight.Win32;

/// <summary>Other apps' top-level windows, for the self-check: found by class and title, and closed.</summary>
public static unsafe class TopWindows
{
    /// <summary>
    /// A visible top-level window of class <paramref name="className"/> whose title is
    /// <paramref name="title"/> or starts with it and " - ", as Explorer's does; 0 if none is open.
    /// </summary>
    public static nint Find(string className, string title) =>
        Visible(className).FirstOrDefault(window =>
            Title(window) is var text && (text == title || text.StartsWith(title + " - ", StringComparison.Ordinal)));

    /// <summary>The titles of the visible top-level windows of class <paramref name="className"/>.</summary>
    public static IEnumerable<string> Titles(string className) => Visible(className).Select(Title);

    /// <summary>The title of window <paramref name="window"/>.</summary>
    public static string Title(nint window)
    {
        Span<char> text = stackalloc char[512];
        fixed (char* start = text)
        {
            var length = PInvoke.GetWindowText((HWND)window, start, text.Length);
            return new string(text[..Math.Max(length, 0)]);
        }
    }

    private static List<nint> Visible(string className)
    {
        var found = new List<nint>();
        var window = HWND.Null;
        while (!(window = PInvoke.FindWindowEx(HWND.Null, window, className, null)).IsNull)
        {
            if (PInvoke.IsWindowVisible(window))
            {
                found.Add(window);
            }
        }
        return found;
    }

    /// <summary>Asks window <paramref name="window"/> to close, as its close button does.</summary>
    public static void Close(nint window) => PInvoke.PostMessage((HWND)window, PInvoke.WM_CLOSE, default, default);
}
