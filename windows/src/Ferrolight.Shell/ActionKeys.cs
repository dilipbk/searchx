namespace Ferrolight.Shell;

/// <summary>
/// The keys of Commands and secondary actions, read from Windows' virtual-key
/// codes (which WinUI's VirtualKey values are) and the modifiers held, so they
/// are tested on any machine: Ctrl+K opens the list of actions, Ctrl+Enter
/// reveals in File Explorer, Ctrl+Shift+C copies the path, Ctrl+Shift+Enter runs
/// as administrator, Ctrl+W closes an open window, Alt+P shows or hides the Preview, Alt+Down and Alt+Up
/// scroll a text in it, and Ctrl and a digit opens that row. The digit is read by
/// its key, not by what it types, so Ctrl+1 is the same key on every layout, as
/// on the Mac: Windows gives the top row's keys VK_1 to VK_9 on AZERTY too.
/// </summary>
public static class ActionKeys
{
    private const int Enter = 0x0D, Up = 0x26, Down = 0x28, K = 0x4B, C = 0x43, P = 0x50, W = 0x57, Digit1 = 0x31, Digit9 = 0x39, NumPad1 = 0x61, NumPad9 = 0x69;

    /// <summary>The row, 1 to 9, Ctrl and the digit key <paramref name="key"/> opens; null for any other key or modifiers.</summary>
    public static int? RowNumber(int key, Modifiers held) => held != Modifiers.Control ? null : key switch
    {
        >= Digit1 and <= Digit9 => key - Digit1 + 1,
        >= NumPad1 and <= NumPad9 => key - NumPad1 + 1,
        _ => null,
    };

    /// <summary>Whether the key is Ctrl+K, which opens the list of what can be done with the selected Result, or closes it.</summary>
    public static bool OpensList(int key, Modifiers held) => key == K && held == Modifiers.Control;

    /// <summary>
    /// Whether the key is Alt+P, which shows the Preview or hides it, whatever is
    /// selected: File Explorer's key for its preview pane, as Ctrl+Y is Redo there (ADR 0012).
    /// </summary>
    public static bool TogglesPreview(int key, Modifiers held) => key == P && held == Modifiers.Alt;

    /// <summary>
    /// Whether the key scrolls a text in the Preview down (Alt+Down: true)
    /// or up (Alt+Up: false); null for any other key. The arrows alone move the
    /// selection (ADR 0016).
    /// </summary>
    public static bool? ScrollsPreview(int key, Modifiers held) => (key, held) switch
    {
        (Down, Modifiers.Alt) => true,
        (Up, Modifiers.Alt) => false,
        _ => null,
    };

    /// <summary>The action the key does at once with the selected Result; null for any other key.</summary>
    public static ResultAction? ActionFor(int key, Modifiers held) => (key, held) switch
    {
        (Enter, Modifiers.Control) => ResultAction.RevealInExplorer,
        (Enter, Modifiers.Control | Modifiers.Shift) => ResultAction.RunAsAdministrator,
        (C, Modifiers.Control | Modifiers.Shift) => ResultAction.CopyPath,
        (W, Modifiers.Control) => ResultAction.CloseWindow,
        _ => null,
    };

    /// <summary>Whether the rows show their shortcuts with <paramref name="held"/>: Ctrl alone, as Ctrl and a digit opens a row.</summary>
    public static bool ShowsRowShortcuts(Modifiers held) => held == Modifiers.Control;
}
