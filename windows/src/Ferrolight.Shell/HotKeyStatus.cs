namespace Ferrolight.Shell;

/// <summary>Whether the hotkey could be registered with Windows (ADR 0008: registered, never hooked).</summary>
public enum HotKeyState
{
    Registered,
    TakenByAnotherApp,
    Failed,
}

/// <summary>What registering the hotkey came to, and what the notification-area menu says about it.</summary>
public readonly record struct HotKeyStatus(HotKeyState State, int Error)
{
    /// <summary>The keys, as the menu names them.</summary>
    public const string Keys = "Alt+Space";

    /// <summary>RegisterHotKey's error when another app already holds the keys: ERROR_HOTKEY_ALREADY_REGISTERED.</summary>
    public const int AlreadyRegistered = 1409;

    public static HotKeyStatus Registered => new(HotKeyState.Registered, 0);

    /// <summary>The status for RegisterHotKey's failure with Win32 error <paramref name="error"/>.</summary>
    public static HotKeyStatus FromError(int error) =>
        new(error == AlreadyRegistered ? HotKeyState.TakenByAnotherApp : HotKeyState.Failed, error);

    /// <summary>The menu's line about the hotkey.</summary>
    public string MenuText => State switch
    {
        HotKeyState.Registered => $"Hotkey: {Keys}",
        HotKeyState.TakenByAnotherApp => $"{Keys} is used by another app",
        _ => $"{Keys} could not be set up (error {Error})",
    };
}
