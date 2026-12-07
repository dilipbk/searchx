namespace Ferrolight.Shell;

/// <summary>
/// What a click on the notification-area icon does while the panel is hidden.
/// Pressing on the taskbar takes the keyboard from the panel, which hides it as
/// any click away does, before the icon hears the click. So a click that comes
/// just after the panel was clicked away is the one that hid it, and leaves it
/// hidden: the icon toggles the panel, as the hotkey does.
/// </summary>
public static class IconClick
{
    /// <summary>How soon after the panel was clicked away a click on the icon is taken to be that same click.</summary>
    public static readonly TimeSpan SameClickWithin = TimeSpan.FromMilliseconds(500);

    /// <summary>
    /// Whether a click on the icon at <paramref name="now"/> shows the hidden
    /// panel, which was last hidden by clicking away at <paramref name="hiddenByClickingAwayAt"/>
    /// (null when it was hidden otherwise, or never shown).
    /// </summary>
    public static bool ShowsPanel(DateTimeOffset? hiddenByClickingAwayAt, DateTimeOffset now) =>
        hiddenByClickingAwayAt is not DateTimeOffset hidden || now - hidden > SameClickWithin;
}
