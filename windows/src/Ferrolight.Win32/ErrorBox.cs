using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>
/// Tells the person, in a message box, what went wrong where Ferrolight has no
/// window to say it in: why it cannot start, before it has one, or why a choice
/// from its menu did not take effect, once the menu has closed.
/// </summary>
public static class ErrorBox
{
    public static void Show(string text) =>
        PInvoke.MessageBox(HWND.Null, text, "Ferrolight", MESSAGEBOX_STYLE.MB_OK | MESSAGEBOX_STYLE.MB_ICONERROR | MESSAGEBOX_STYLE.MB_SETFOREGROUND);
}
