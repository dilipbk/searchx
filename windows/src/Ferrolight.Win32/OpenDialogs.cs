using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Graphics.Dwm;

namespace Ferrolight.Win32;

/// <summary>
/// The app's own dialog while it is open, such as <see cref="ConfirmBox"/>'s
/// question, for the snapshot mode's picture of it and for the self-check to
/// answer it: the dialog holds the thread that opened it in its own loop, so
/// these are called from another thread.
/// </summary>
public static unsafe class OpenDialogs
{
    /// <summary>The window class Windows draws every dialog in.</summary>
    private const string DialogClass = "#32770";

    /// <summary>TDM_CLICK_BUTTON: a task dialog's button, chosen as if clicked.</summary>
    private const uint ClickButton = PInvoke.WM_USER + 102;

    /// <summary>This app's open dialog, its window and where it is on screen, or null when none is open.</summary>
    public static OpenDialog? Find()
    {
        var processId = (uint)Environment.ProcessId;
        var window = HWND.Null;
        while (true)
        {
            window = PInvoke.FindWindowEx(HWND.Null, window, DialogClass, null);
            if (window.IsNull)
            {
                return null;
            }
            PInvoke.GetWindowThreadProcessId(window, out var owner);
            if (owner == processId && PInvoke.IsWindowVisible(window) && Seen(window) is { } rect)
            {
                return new OpenDialog(window, new PixelRect(rect.left, rect.top, rect.right - rect.left, rect.bottom - rect.top));
            }
        }
    }

    /// <summary>
    /// The dialog the thread <paramref name="thread"/> of this app has open,
    /// shown yet or not, whatever is in front: a question that thread asks,
    /// found by whose it is rather than by where the keyboard is, so the
    /// self-check can close it even when another window has taken the front.
    /// Zero when it has none.
    /// </summary>
    public static nint FindOn(uint thread)
    {
        var processId = (uint)Environment.ProcessId;
        var window = HWND.Null;
        while (true)
        {
            window = PInvoke.FindWindowEx(HWND.Null, window, DialogClass, null);
            if (window.IsNull)
            {
                return nint.Zero;
            }
            if (PInvoke.GetWindowThreadProcessId(window, out var owner) == thread && owner == processId)
            {
                return window;
            }
        }
    }

    /// <summary>
    /// Where the window is as seen: its frame as Windows draws it, without the
    /// invisible borders around it that its window rectangle counts.
    /// </summary>
    private static RECT? Seen(HWND window)
    {
        RECT frame;
        if (PInvoke.DwmGetWindowAttribute(window, DWMWINDOWATTRIBUTE.DWMWA_EXTENDED_FRAME_BOUNDS, &frame, (uint)sizeof(RECT)).Succeeded)
        {
            return frame;
        }
        return PInvoke.GetWindowRect(window, out var rect) ? rect : null;
    }

    /// <summary>Whether the dialog <paramref name="dialog"/> is still open.</summary>
    public static bool IsOpen(nint dialog) => PInvoke.IsWindow((HWND)dialog);

    /// <summary>Chooses the task dialog's button <paramref name="button"/>, as a click on it would.</summary>
    public static void Press(nint dialog, int button) => PInvoke.PostMessage((HWND)dialog, ClickButton, (nuint)button, default);

    /// <summary>Closes the dialog as its close button would, which a task dialog that can be cancelled takes as Cancel.</summary>
    public static void Close(nint dialog) => PInvoke.PostMessage((HWND)dialog, PInvoke.WM_CLOSE, default, default);
}

/// <summary>An open dialog: its window, and where it is on screen.</summary>
public readonly record struct OpenDialog(nint Handle, PixelRect Area);
