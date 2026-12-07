using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.Controls;
using Windows.Win32.UI.WindowsAndMessaging;

namespace Ferrolight.Win32;

/// <summary>
/// Asks the person before something that cannot be undone, in Windows' own task
/// dialog: the question, what it means under it, a button saying what it does,
/// and Cancel. Cancel is chosen until the person moves to the other button, and
/// Esc or closing the dialog is Cancel too. It needs version 6 of the common
/// controls, which the app's manifest asks for.
/// </summary>
public static unsafe class ConfirmBox
{
    /// <summary>The id of the button that does what is asked, as <see cref="OpenDialogs.Press"/> takes it.</summary>
    public const int DoButton = 100;

    /// <summary>
    /// Asks <paramref name="question"/>, with <paramref name="explanation"/> under it,
    /// above the buttons <paramref name="doText"/> (with an access key, "&amp;Forget")
    /// and Cancel. True when the person chose <paramref name="doText"/>; false for
    /// Cancel, Esc, closing it, or if Windows could not show it, which is logged.
    /// </summary>
    public static bool Ask(nint owner, string question, string explanation, string doText)
    {
        fixed (char* title = "Ferrolight")
        fixed (char* main = question)
        fixed (char* content = explanation)
        fixed (char* doLabel = doText)
        {
            var button = new TASKDIALOG_BUTTON { nButtonID = DoButton, pszButtonText = doLabel };
            var config = new TASKDIALOGCONFIG
            {
                cbSize = (uint)sizeof(TASKDIALOGCONFIG),
                hwndParent = (HWND)owner,
                dwFlags = TASKDIALOG_FLAGS.TDF_ALLOW_DIALOG_CANCELLATION,
                dwCommonButtons = TASKDIALOG_COMMON_BUTTON_FLAGS.TDCBF_CANCEL_BUTTON,
                pszWindowTitle = title,
                pszMainInstruction = main,
                pszContent = content,
                cButtons = 1,
                pButtons = &button,
                nDefaultButton = (int)MESSAGEBOX_RESULT.IDCANCEL,
            };
            config.pszMainIcon = PInvoke.TD_WARNING_ICON;
            var shown = PInvoke.TaskDialogIndirect(config, out var chosen, out _, out _);
            if (shown.Failed)
            {
                Log.Error($"the question \"{question}\" could not be shown (0x{shown.Value:X8}), so nothing was done.");
                return false;
            }
            return chosen == DoButton;
        }
    }
}
