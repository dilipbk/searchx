using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>What a button of the "Check for updates" window does.</summary>
public enum UpdateAction
{
    Close,
    OpenPage,
    TryAgain,
}

/// <summary>
/// What the "Check for updates" window shows: its title, the sentence under it,
/// its buttons (a secondary one that closes it, if any, and the primary one), and
/// the release page to open, only ever an https page.
/// </summary>
public sealed record UpdateCheckScreen(string Title, string Detail, string? Secondary, string Primary, UpdateAction PrimaryAction, string? Page = null);

/// <summary>
/// The "Check for updates" window's words for each state (ADR 0006), as the
/// Mac's UpdateCheckView words them; what GitHub's answer means, and why a check
/// could not be made, are the core's.
/// </summary>
public static class UpdateCheckText
{
    /// <summary>While GitHub is asked.</summary>
    public static UpdateCheckScreen Checking { get; } = new(
        "Checking for updates…", "Asking GitHub for the newest release of Ferrolight. Nothing about you is sent.",
        null, "Cancel", UpdateAction.Close);

    /// <summary>What the window shows for <paramref name="outcome"/>, the running version being <paramref name="current"/>.</summary>
    public static UpdateCheckScreen For(ReleaseOutcome outcome, string current) => outcome.Kind switch
    {
        ReleaseOutcomeKind.UpToDate => new(
            "Ferrolight is up to date",
            outcome.Version.Length > 0 && outcome.Version != current
                ? $"You have version {current}. The newest release is {outcome.Version}."
                : $"You have version {current}, and no newer version has been released.",
            null, "OK", UpdateAction.Close),
        ReleaseOutcomeKind.Newer when IsHttps(outcome.Page) => new(
            $"Ferrolight {outcome.Version} is available",
            $"You have version {current}. Download the new version from its release page; Ferrolight doesn't download or install updates itself.",
            "Later", "Open release page", UpdateAction.OpenPage, outcome.Page),
        ReleaseOutcomeKind.Newer => new(
            $"Ferrolight {outcome.Version} is available",
            $"You have version {current}. Download the new version from Ferrolight's releases on GitHub; Ferrolight doesn't download or install updates itself.",
            null, "OK", UpdateAction.Close),
        ReleaseOutcomeKind.NoReleaseYet => new(
            "No release yet",
            $"Ferrolight hasn't published a release on GitHub yet, so there's nothing newer than the version you have ({current}).",
            null, "OK", UpdateAction.Close),
        _ => new("Couldn't check for updates", outcome.Reason, "Close", "Try again", UpdateAction.TryAgain),
    };

    private static bool IsHttps(string page) =>
        Uri.TryCreate(page, UriKind.Absolute, out var uri) && uri.Scheme == Uri.UriSchemeHttps;
}
