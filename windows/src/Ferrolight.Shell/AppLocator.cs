namespace Ferrolight.Shell;

/// <summary>An app's locator on Windows: its AppUserModelID, the ID Start's app list knows it by.</summary>
public static class AppLocator
{
    /// <summary>
    /// The address that opens the app with locator <paramref name="aumid"/> as
    /// Start does: through its own entry in Start's app list, so a shortcut keeps
    /// its arguments and working folder, and a Store app starts by its app ID.
    /// </summary>
    public static string OpenAddress(string aumid) => @"shell:AppsFolder\" + aumid;

    /// <summary>Whether <paramref name="aumid"/> is a Store app's: its package family name, "!", and its app ID.</summary>
    public static bool IsPackaged(string aumid) =>
        aumid.Contains('!') && !aumid.Contains('\\') && !aumid.Contains("://", StringComparison.Ordinal);
}
