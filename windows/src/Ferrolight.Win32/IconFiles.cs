using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.Storage.FileSystem;
using Windows.Win32.System.Com;
using Windows.Win32.UI.Shell;

namespace Ferrolight.Win32;

/// <summary>
/// Which files Windows may read for an icon of their own: only those all on a
/// fixed drive of this computer. A file on another computer is read over the
/// network, which ADR 0006 does not allow and which sends the person's
/// credentials (#75); a cloud file not all on the computer is downloaded (#79).
/// Nothing here opens a file on another computer or reads a cloud file's contents.
/// </summary>
internal static unsafe class IconFiles
{
    /// <summary>
    /// Windows' attributes of a file whose contents are not all on the computer, so
    /// reading it for its icon would fetch it. The core's rule for what it indexes
    /// (<c>attributes</c> in <c>crates/ferrolight-core/src/disk.rs</c>) reads the
    /// two recall attributes alone: it only lists folders and never reads a file,
    /// and listing is what they say fetches. Reading a file is more, so here
    /// <c>OFFLINE</c>, contents kept elsewhere, also counts (#92, #103).
    /// </summary>
    private const FILE_FLAGS_AND_ATTRIBUTES NotAllHere =
        FILE_FLAGS_AND_ATTRIBUTES.FILE_ATTRIBUTE_OFFLINE
        | FILE_FLAGS_AND_ATTRIBUTES.FILE_ATTRIBUTE_RECALL_ON_OPEN
        | FILE_FLAGS_AND_ATTRIBUTES.FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS;

    /// <summary>GetDriveType's DRIVE_FIXED: a disk inside this computer, as against a removable, network, CD or RAM drive.</summary>
    private const uint FixedDrive = 3;

    /// <summary><c>PHCM_EXPOSE_PLACEHOLDERS</c> in ntifs.h.</summary>
    private const sbyte ExposePlaceholders = 2;

    /// <summary>SLGP_RAWPATH: a shortcut's target as saved, its environment variables not expanded.</summary>
    private const uint RawPath = 0x4;

    /// <summary>The person's own folders, looked up once, for shortcuts to them.</summary>
    private static readonly Lazy<HashSet<string>> s_knownFolders = new(KnownFolders.WithOwnIcons);

    /// <summary>
    /// Whether the file or folder at <paramref name="path"/> is all on a fixed
    /// drive of this computer: by a drive letter Windows calls fixed, there, and
    /// not a cloud file or folder whose contents are not all on the computer.
    /// Its attributes are read from its folder's listing, with cloud placeholders
    /// shown to this thread as they are, so nothing is opened or fetched.
    /// </summary>
    public static bool IsWholeLocal(string path) => IsWholeLocal(path, out _);

    /// <inheritdoc cref="IsWholeLocal(string)"/>
    /// <param name="path">The file or folder.</param>
    /// <param name="isFolder">Whether it is a folder, when it is all on this computer.</param>
    public static bool IsWholeLocal(string path, out bool isFolder)
    {
        isFolder = false;
        if (LocalPath.DriveOf(path) is not string drive || PInvoke.GetDriveType(drive) != FixedDrive)
        {
            return false;
        }
        // Windows may otherwise disguise a placeholder as an ordinary file to any app but its sync app. This thread only.
        Windows.Wdk.PInvoke.RtlSetThreadPlaceholderCompatibilityMode(new CHAR(ExposePlaceholders));
        // A long path needs the prefix that lifts the 260-character limit.
        var name = path.Length >= 248 && !path.StartsWith(@"\\", StringComparison.Ordinal) ? @"\\?\" + path : path;
        WIN32_FIND_DATAW data;
        using var found = PInvoke.FindFirstFileEx(name, FINDEX_INFO_LEVELS.FindExInfoBasic, &data, FINDEX_SEARCH_OPS.FindExSearchNameMatch, 0);
        if (found.IsInvalid || (data.dwFileAttributes & (uint)NotAllHere) != 0)
        {
            return false;
        }
        isFolder = (data.dwFileAttributes & (uint)FILE_FLAGS_AND_ATTRIBUTES.FILE_ATTRIBUTE_DIRECTORY) != 0;
        return true;
    }

    /// <summary>
    /// The icon for the shortcut at <paramref name="path"/>, as <see cref="ShortcutIcon.For"/>
    /// decides from the icon file and target it names: the shortcut file is read,
    /// and what it names is neither resolved nor opened. A shortcut that cannot be
    /// read is drawn with the shortcut type's icon. Call on a thread in a
    /// single-threaded apartment, and only for a file <see cref="IsWholeLocal"/>.
    /// </summary>
    public static IconKey Shortcut(string path)
    {
        if (PInvoke.CoCreateInstance<IShellLinkW>(typeof(ShellLink).GUID, null, CLSCTX.CLSCTX_INPROC_SERVER, out var link).Failed)
        {
            return IconKey.FileType(".lnk");
        }
        try
        {
            if (link->QueryInterface<IPersistFile>(out var file).Failed)
            {
                return IconKey.FileType(".lnk");
            }
            try
            {
                file->Load(path, STGM.STGM_READ);
            }
            finally
            {
                file->Release();
            }
            Span<char> text = new char[1024];
            link->GetIconLocation(text, out _);
            var iconFile = Expanded(text);
            text.Clear();
            WIN32_FIND_DATAW target = default;
            var targetPath = link->GetPath(text, ref target, RawPath).Succeeded ? Expanded(text) : "";
            var targetIsFolder = (target.dwFileAttributes & (uint)FILE_FLAGS_AND_ATTRIBUTES.FILE_ATTRIBUTE_DIRECTORY) != 0;
            return ShortcutIcon.For(path, iconFile, targetPath, targetIsFolder, IsWholeLocal, s_knownFolders.Value);
        }
        catch (Exception)
        {
            // A shortcut Windows cannot read names nothing that can be trusted.
            return IconKey.FileType(".lnk");
        }
        finally
        {
            link->Release();
        }
    }

    /// <summary>The text up to its first NUL, with environment variables expanded.</summary>
    private static string Expanded(ReadOnlySpan<char> text)
    {
        var end = text.IndexOf('\0');
        return Environment.ExpandEnvironmentVariables(new string(end < 0 ? text : text[..end]));
    }
}
