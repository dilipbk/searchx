using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.UI.Shell;

namespace Ferrolight.Win32;

/// <summary>The person's own folders, where Windows keeps them: the user folder, its data folder, and the folders Windows draws with icons of their own.</summary>
public static unsafe class KnownFolders
{
    /// <summary>The user folder, such as <c>C:\Users\dilip</c>: what is indexed by default (ADR 0001).</summary>
    public static string? Profile => Path(PInvoke.FOLDERID_Profile);

    /// <summary>The per-computer app data folder, such as <c>C:\Users\dilip\AppData\Local</c>.</summary>
    public static string? LocalAppData => Path(PInvoke.FOLDERID_LocalAppData);

    /// <summary>
    /// Where Ferrolight keeps what it saves on this computer, the file index among
    /// it: <c>%LOCALAPPDATA%\Ferrolight</c>. Inside AppData, whose contents are never
    /// indexed or watched, so saving there wakes nothing.
    /// </summary>
    public static string? DataFolder => LocalAppData is string local ? System.IO.Path.Combine(local, "Ferrolight") : null;

    /// <summary>
    /// Desktop, Documents, Downloads, Music, Pictures and Videos, wherever the person
    /// has moved them, such as to another drive: the core indexes those outside the
    /// user folder with it (#80).
    /// </summary>
    public static IEnumerable<string> Own() =>
        new[]
        {
            PInvoke.FOLDERID_Desktop, PInvoke.FOLDERID_Documents, PInvoke.FOLDERID_Downloads,
            PInvoke.FOLDERID_Music, PInvoke.FOLDERID_Pictures, PInvoke.FOLDERID_Videos,
        }.Select(Path).OfType<string>();

    /// <summary>The folders Windows draws with icons of their own, those that exist, compared without regard to case.</summary>
    public static HashSet<string> WithOwnIcons()
    {
        Guid[] folders =
        [
            PInvoke.FOLDERID_Desktop, PInvoke.FOLDERID_Documents, PInvoke.FOLDERID_Downloads,
            PInvoke.FOLDERID_Music, PInvoke.FOLDERID_Pictures, PInvoke.FOLDERID_Videos,
            PInvoke.FOLDERID_Favorites, PInvoke.FOLDERID_Links, PInvoke.FOLDERID_Contacts,
            PInvoke.FOLDERID_SavedGames, PInvoke.FOLDERID_SavedSearches, PInvoke.FOLDERID_Objects3D,
            PInvoke.FOLDERID_SkyDrive,
        ];
        var paths = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        foreach (var folder in folders)
        {
            if (Path(folder) is string path)
            {
                paths.Add(path);
            }
        }
        return paths;
    }

    /// <summary>Where the known folder <paramref name="id"/> is, without creating it; null if it has no place.</summary>
    private static string? Path(Guid id)
    {
        PWSTR path = default;
        try
        {
            // KF_FLAG_DONT_VERIFY: the path alone, the folder not looked at.
            return PInvoke.SHGetKnownFolderPath(&id, KNOWN_FOLDER_FLAG.KF_FLAG_DONT_VERIFY, HANDLE.Null, &path).Failed
                ? null
                : path.ToString();
        }
        finally
        {
            // Freed whether or not the call succeeded, as Windows asks (#97); freeing null does nothing.
            PInvoke.CoTaskMemFree(path.Value);
        }
    }
}
