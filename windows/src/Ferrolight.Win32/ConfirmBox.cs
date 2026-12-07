using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>Asks the person before something that cannot be undone, in Windows' own message box.</summary>
public static class ConfirmBox
{
    /// <summary>
    /// Asks <paramref name="question"/>, with <paramref name="explanation"/> under it,
    /// above OK and Cancel, Cancel chosen until the person moves to OK. True for OK.
    /// </summary>
    public static bool Ask(nint owner, string question, string explanation) =>
        PInvoke.MessageBox((HWND)owner, $"{question}\n\n{explanation}", "Ferrolight",
            MESSAGEBOX_STYLE.MB_OKCANCEL | MESSAGEBOX_STYLE.MB_ICONWARNING | MESSAGEBOX_STYLE.MB_DEFBUTTON2 | MESSAGEBOX_STYLE.MB_SETFOREGROUND)
        == MESSAGEBOX_RESULT.IDOK;
}
