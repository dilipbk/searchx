namespace Ferrolight.Shell;

/// <summary>
/// Paths that name a file by a drive letter, so a file is read for its icon
/// only where that cannot reach another computer (#75, ADR 0006).
/// </summary>
public static class LocalPath
{
    private const string LongPathPrefix = @"\\?\";

    /// <summary>
    /// The root of the drive <paramref name="path"/> names a file on ("C:\"), or
    /// null when it does not start at a drive letter's root: a path to another
    /// computer (\\server\share, \\?\UNC\…), a device path (\\.\…, \??\…), a URL,
    /// a relative path, or one with environment variables still in it. Whether
    /// that drive is itself on this computer is for the caller to ask Windows.
    /// </summary>
    public static string? DriveOf(string path)
    {
        if (path.StartsWith(LongPathPrefix, StringComparison.Ordinal))
        {
            path = path[LongPathPrefix.Length..];
        }
        if (path.Length < 3 || !char.IsAsciiLetter(path[0]) || path[1] != ':' || path[2] is not ('\\' or '/'))
        {
            return null;
        }
        return $"{char.ToUpperInvariant(path[0])}:\\";
    }
}
