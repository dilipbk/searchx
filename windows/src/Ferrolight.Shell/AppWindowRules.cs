namespace Ferrolight.Shell;

/// <summary>
/// What Windows says of the app a window belongs to: the AppUserModelID set on
/// the window, the one its process runs under, as a Store app's does, and its
/// program's full path; each null when it says nothing.
/// </summary>
public sealed record WindowOwner(string? Aumid, string? ProcessAumid, string? Program);

/// <summary>
/// Whether a window is an app's, so that the app's hotkey can bring it to the
/// front (ADR 0020). An app need not say which app a window is of, so not every
/// window can be told: its hotkey then does what Enter does.
/// </summary>
public static class AppWindowRules
{
    /// <summary>File Explorer, which Start names a folder for, and whose windows say only that they are explorer.exe's.</summary>
    private const string FileExplorer = "Microsoft.Windows.Explorer";

    /// <summary>
    /// Whether a window in sight is one a person switches to, as the taskbar has it: not a tool
    /// window, and, unless it asks for a button there, neither owned by another nor one that
    /// never takes the keyboard, such as an overlay or the on-screen keyboard.
    /// </summary>
    public static bool IsSwitchedTo(bool isTool, bool asksForButton, bool isOwned, bool takesNoKeys) =>
        !isTool && (asksForButton || !isOwned && !takesNoKeys);

    /// <summary>
    /// The window a person is in while <paramref name="front"/> is in front: itself, or the
    /// nearest of its owners that is listed, as of a dialog; 0 if none is. One of an app's own
    /// windows can be owned by another and be listed beside it.
    /// </summary>
    public static nint Current(nint front, Func<nint, nint> ownerOf, Func<nint, bool> isListed)
    {
        var window = front;
        while (window != 0 && !isListed(window))
        {
            window = ownerOf(window);
        }
        return window;
    }

    /// <summary>
    /// The window used last of <paramref name="windows"/>, an app's, front to back; 0 with none.
    /// Windows puts a window behind every other as it is minimised, so with all of them
    /// minimised it is the last.
    /// </summary>
    public static nint UsedLast(IReadOnlyList<nint> windows, Func<nint, bool> isMinimised) =>
        windows.FirstOrDefault(window => !isMinimised(window)) is var open and not 0 ? open : windows.LastOrDefault();

    /// <summary>
    /// Whether the window <paramref name="owner"/> describes is of the app whose
    /// AppUserModelID is <paramref name="aumid"/>, one of <paramref name="entries"/>,
    /// Start's app list: by the ID on the window, unless that is no app's in Start; then by
    /// its process's; then by the program Start's entry starts. A program several entries
    /// start, such as cmd.exe, tells nothing of the ones that start it with arguments.
    /// </summary>
    public static bool IsOf(string aumid, WindowOwner owner, IReadOnlyList<ShellApp> entries)
    {
        if (!string.IsNullOrEmpty(owner.Aumid) && (Same(owner.Aumid, aumid) || entries.Any(entry => Same(entry.Aumid, owner.Aumid))))
        {
            return Same(owner.Aumid, aumid);
        }
        if (!string.IsNullOrEmpty(owner.ProcessAumid))
        {
            return Same(owner.ProcessAumid, aumid);
        }
        if (Same(aumid, FileExplorer))
        {
            return owner.Program?.EndsWith(@"\explorer.exe", StringComparison.OrdinalIgnoreCase) == true;
        }
        return entries.FirstOrDefault(entry => Same(entry.Aumid, aumid)) is { Target.Length: > 0 } app
            && Same(app.Target, owner.Program)
            && (string.IsNullOrWhiteSpace(app.Arguments) || entries.Count(entry => Same(entry.Target, app.Target)) == 1);
    }

    /// <summary>
    /// Start's entry, one of <paramref name="entries"/>, for the app of the window
    /// <paramref name="owner"/> describes; null when Start has none, or it cannot be told.
    /// </summary>
    public static ShellApp? AppOf(WindowOwner owner, IReadOnlyList<ShellApp> entries) => entries.FirstOrDefault(entry =>
        // Those it can be, first, as the rest is asked of every entry for each window there is.
        (Same(entry.Aumid, owner.Aumid) || Same(entry.Aumid, owner.ProcessAumid) || Same(entry.Aumid, FileExplorer)
            || !string.IsNullOrEmpty(owner.Program) && Same(entry.Target, owner.Program))
        && IsOf(entry.Aumid, owner, entries));

    private static bool Same(string? first, string? second) => string.Equals(first, second, StringComparison.OrdinalIgnoreCase);
}
