namespace Ferrolight.Shell;

/// <summary>Whether the hotkey could be registered with Windows (ADR 0008: registered, never hooked).</summary>
public enum HotKeyState
{
    Registered,
    TakenByAnotherApp,
    Failed,
}

/// <summary>What registering the hotkey <see cref="Keys"/> came to, and what the notification-area menu says about it.</summary>
public readonly record struct HotKeyStatus(HotKeyState State, int Error, string Keys)
{
    /// <summary>The hotkey before one is chosen, as the core writes it on Windows.</summary>
    public const string DefaultKeys = "Alt+Space";

    /// <summary>RegisterHotKey's error when another app already holds the keys: ERROR_HOTKEY_ALREADY_REGISTERED.</summary>
    public const int AlreadyRegistered = 1409;

    /// <summary>The status once <paramref name="keys"/> were registered.</summary>
    public static HotKeyStatus RegisteredAs(string keys) => new(HotKeyState.Registered, 0, keys);

    /// <summary>The status for RegisterHotKey's failure to register <paramref name="keys"/> with Win32 error <paramref name="error"/>.</summary>
    public static HotKeyStatus FromError(int error, string keys) =>
        new(error == AlreadyRegistered ? HotKeyState.TakenByAnotherApp : HotKeyState.Failed, error, keys);

    /// <summary>The status for keys that cannot be read as a hotkey, which the core never writes; error 0.</summary>
    public static HotKeyStatus Unreadable(string keys) => new(HotKeyState.Failed, 0, keys);

    /// <summary>The menu's line about the hotkey.</summary>
    public string MenuText => MenuLine("Hotkey");

    /// <summary>The menu's line about the clipboard history's hotkey.</summary>
    public string ClipboardMenuText => MenuLine("Clipboard hotkey");

    /// <summary>The menu's line about the open windows' hotkey.</summary>
    public string WindowsMenuText => MenuLine("Open windows hotkey");

    private string MenuLine(string name) => State switch
    {
        HotKeyState.Registered => $"{name}: {Keys}",
        HotKeyState.TakenByAnotherApp => $"{Keys} is used by another app",
        _ when Error == 0 => $"{Keys} cannot be used as the hotkey",
        _ => $"{Keys} could not be set up (error {Error})",
    };
}
