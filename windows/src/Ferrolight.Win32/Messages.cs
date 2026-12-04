using Windows.Win32;

namespace Ferrolight.Win32;

/// <summary>The window messages the app handles, by name.</summary>
public static class Messages
{
    /// <summary>A registered hotkey was pressed.</summary>
    public const uint HotKey = PInvoke.WM_HOTKEY;

    /// <summary>The notification-area icon's callback message: the first one Windows leaves to apps.</summary>
    public const uint TrayIcon = PInvoke.WM_APP + 1;

    /// <summary>Sent to every top-level window when Explorer starts, so icons are added again.</summary>
    public static uint TaskbarCreated { get; } = PInvoke.RegisterWindowMessage("TaskbarCreated");
}
