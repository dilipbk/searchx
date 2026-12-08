using Windows.Win32;

namespace Ferrolight.Win32;

/// <summary>The window messages the app handles, by name.</summary>
public static class Messages
{
    /// <summary>A registered hotkey was pressed.</summary>
    public const uint HotKey = PInvoke.WM_HOTKEY;

    /// <summary>The notification-area icon's callback message: the first one Windows leaves to apps.</summary>
    public const uint TrayIcon = PInvoke.WM_APP + 1;

    /// <summary>Posted by a second Ferrolight, started while this one runs, to have this one show its panel instead.</summary>
    public const uint ShowPanel = PInvoke.WM_APP + 2;

    /// <summary>Sent to every top-level window when a setting of Windows changed, naming which in lParam (see <see cref="Region.ChangedBy"/>).</summary>
    public const uint SettingChange = PInvoke.WM_SETTINGCHANGE;

    /// <summary>Sent to every top-level window when Explorer starts, so icons are added again.</summary>
    public static uint TaskbarCreated { get; } = PInvoke.RegisterWindowMessage("TaskbarCreated");
}
