using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>Tells the person why Ferrolight cannot start, in a message box, since it has no window yet to say it in.</summary>
public static class ErrorBox
{
    public static void Show(string text) =>
        PInvoke.MessageBox(HWND.Null, text, "Ferrolight", MESSAGEBOX_STYLE.MB_OK | MESSAGEBOX_STYLE.MB_ICONERROR | MESSAGEBOX_STYLE.MB_SETFOREGROUND);
}
