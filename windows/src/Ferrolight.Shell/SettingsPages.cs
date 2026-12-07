using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>
/// The Windows Settings pages Ferrolight finds, handed to the core as Items of
/// Kind Settings: each one's name as Windows 11 shows it (in US English for
/// now), and the <c>ms-settings:</c> address that opens it.
///
/// The addresses are Microsoft's, from "Launch Windows Settings"
/// (https://learn.microsoft.com/windows/apps/develop/launch/launch-settings),
/// leaving out pages Windows 11 removed or that exist only with particular
/// hardware or enterprise setups. Windows has no list of its own pages to read,
/// so this one is kept by hand.
/// </summary>
public static class SettingsPages
{
    public static IReadOnlyList<Item> Items { get; } =
    [
        // System
        Page("Display", "display"),
        Page("Night light", "nightlight"),
        Page("Sound", "sound"),
        Page("Volume mixer", "apps-volume"),
        Page("Notifications", "notifications"),
        Page("Focus", "quiethours"),
        Page("Power & battery", "powersleep"),
        Page("Storage", "storagesense"),
        Page("Nearby sharing", "crossdevice"),
        Page("Multitasking", "multitasking"),
        Page("Clipboard", "clipboard"),
        Page("Remote Desktop", "remotedesktop"),
        Page("Projecting to this PC", "project"),
        Page("About", "about"),
        Page("Activation", "activation"),
        Page("Troubleshoot", "troubleshoot"),
        Page("Recovery", "recovery"),
        Page("For developers", "developers"),

        // Bluetooth & devices
        Page("Bluetooth & devices", "bluetooth"),
        Page("Printers & scanners", "printers"),
        Page("Mouse", "mousetouchpad"),
        Page("Touchpad", "devices-touchpad"),
        Page("Pen & Windows Ink", "pen"),
        Page("Typing", "typing"),
        Page("Cameras", "camera"),
        Page("AutoPlay", "autoplay"),
        Page("USB", "usb"),
        Page("Mobile devices", "mobile-devices"),

        // Network & internet
        Page("Network & internet", "network-status"),
        Page("Wi-Fi", "network-wifi"),
        Page("Ethernet", "network-ethernet"),
        Page("VPN", "network-vpn"),
        Page("Mobile hotspot", "network-mobilehotspot"),
        Page("Airplane mode", "network-airplanemode"),
        Page("Proxy", "network-proxy"),
        Page("Advanced network settings", "network-advancedsettings"),

        // Personalization
        Page("Personalization", "personalization"),
        Page("Background", "personalization-background"),
        Page("Colors", "colors"),
        Page("Themes", "themes"),
        Page("Lock screen", "lockscreen"),
        Page("Start", "personalization-start"),
        Page("Taskbar", "taskbar"),
        Page("Fonts", "fonts"),
        Page("Touch keyboard", "personalization-touchkeyboard"),

        // Apps
        Page("Installed apps", "appsfeatures"),
        Page("Default apps", "defaultapps"),
        Page("Startup", "startupapps"),
        Page("Optional features", "optionalfeatures"),
        Page("Apps for websites", "appsforwebsites"),
        Page("Video playback", "videoplayback"),

        // Accounts
        Page("Your info", "yourinfo"),
        Page("Email & accounts", "emailandaccounts"),
        Page("Sign-in options", "signinoptions"),
        Page("Family", "family-group"),
        Page("Other users", "otherusers"),
        Page("Access work or school", "workplace"),

        // Time & language
        Page("Date & time", "dateandtime"),
        Page("Language & region", "regionlanguage"),
        Page("Speech", "speech"),

        // Gaming
        Page("Game Bar", "gaming-gamebar"),
        Page("Captures", "gaming-gamedvr"),
        Page("Game Mode", "gaming-gamemode"),

        // Accessibility
        Page("Text size", "easeofaccess-display"),
        Page("Visual effects", "easeofaccess-visualeffects"),
        Page("Mouse pointer and touch", "easeofaccess-mousepointer"),
        Page("Text cursor", "easeofaccess-cursor"),
        Page("Magnifier", "easeofaccess-magnifier"),
        Page("Color filters", "easeofaccess-colorfilter"),
        Page("Contrast themes", "easeofaccess-highcontrast"),
        Page("Narrator", "easeofaccess-narrator"),
        Page("Captions", "easeofaccess-closedcaptioning"),
        Page("Accessibility keyboard", "easeofaccess-keyboard"),

        // Privacy & security
        Page("Privacy & security", "privacy"),
        Page("Windows Security", "windowsdefender"),
        Page("Find my device", "findmydevice"),
        Page("Location", "privacy-location"),
        Page("Camera permissions", "privacy-webcam"),
        Page("Microphone permissions", "privacy-microphone"),
        Page("Diagnostics & feedback", "privacy-feedback"),

        // Windows Update
        Page("Windows Update", "windowsupdate"),
        Page("Update history", "windowsupdate-history"),
        Page("Delivery Optimization", "delivery-optimization"),
    ];

    private static Item Page(string name, string page) => new(name, "ms-settings:" + page);
}
