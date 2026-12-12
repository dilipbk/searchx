namespace Ferrolight.Shell;

/// <summary>
/// How a shortcut (.lnk) Result is drawn. Windows draws a shortcut with the icon
/// file it names, or with the icon of what it opens; either can be on another
/// computer, where reading it is a network request that sends the person's
/// credentials (ADR 0006), or a cloud file not on this computer, which reading
/// would download. So a shortcut shows its own icon only when Windows would read
/// it from a file all on this computer, and otherwise the icon of the type of
/// what it opens, which touches no file (#75, #79).
/// </summary>
public static class ShortcutIcon
{
    /// <summary>
    /// Types whose icon Windows reads from the file itself, with no handler that
    /// could name an icon somewhere else, as a .url, a .lnk or a folder's
    /// desktop.ini can. Compared without regard to case.
    /// </summary>
    public static readonly IReadOnlyList<string> DrawnFromThemselves = [".exe", ".ico", ".cur", ".ani"];

    /// <summary>
    /// The icon for the shortcut at <paramref name="shortcut"/>: its own,
    /// <c>IconKey.OwnIcon(shortcut)</c>, or the one to show in its place.
    /// <paramref name="iconFile"/> is the icon file it names and
    /// <paramref name="target"/> the path it opens, each with environment
    /// variables expanded, or "" for none; <paramref name="targetIsFolder"/> is
    /// what the shortcut itself says of its target. <paramref name="isWholeLocalFile"/>
    /// tells whether a path is a file all on this computer, on its fixed drive and
    /// not a cloud file waiting to be fetched, without reading or reaching it.
    /// A shortcut with no icon file to one of the person's own folders, in
    /// <paramref name="knownFolders"/>, shows that folder's own icon, as the
    /// folder's own Result does (see <see cref="IconKey.For"/>).
    /// </summary>
    public static IconKey For(string shortcut, string iconFile, string target, bool targetIsFolder, Func<string, bool> isWholeLocalFile, IReadOnlySet<string> knownFolders)
    {
        if (iconFile == "" && targetIsFolder && knownFolders.Contains(target))
        {
            return IconKey.OwnIcon(target);
        }
        var standIn = targetIsFolder ? IconKey.Folder
            : target == "" ? IconKey.FileType(".lnk")
            : IconKey.FileType(IconKey.Extension(target));
        var own = iconFile != ""
            ? isWholeLocalFile(iconFile)
            : !targetIsFolder
                && DrawnFromThemselves.Contains(IconKey.Extension(target), StringComparer.OrdinalIgnoreCase)
                && isWholeLocalFile(target);
        return own ? IconKey.OwnIcon(shortcut) : standIn;
    }
}
