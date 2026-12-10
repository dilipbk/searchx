namespace Ferrolight.Shell;

/// <summary>
/// The folder tree the measurement indexes: empty files with names like a
/// person's ("quarterly report 18342.pdf"), spread over folders nested inside
/// one another. The same arguments always write the same tree, and it is the
/// Mac's tree, name for name (macos/Sources/FerrolightKit/Measurement.swift),
/// so the two platforms are measured over the same files.
/// </summary>
public static class SyntheticTree
{
    internal static readonly string[] Words =
    [
        "quarterly", "report", "invoice", "budget", "notes", "meeting", "draft", "photo", "plan",
        "design", "summary", "project", "client", "review", "receipt", "contract", "backup",
        "export", "data", "roadmap",
    ];

    internal static readonly string[] FolderWords =
    [
        "Documents", "Downloads", "Desktop", "Pictures", "Projects", "work", "personal",
        "archive", "clients", "2024", "2025", "drafts", "shared",
    ];

    /// <summary>The files' extensions, the Mac's, "swift" included, so the trees stay the same.</summary>
    public static readonly string[] Extensions = ["pdf", "docx", "xlsx", "txt", "md", "png", "jpeg", "csv", "zip", "swift"];

    /// <summary>The Queries the measurement types that find apps on the Mac, not files.</summary>
    public static readonly string[] AppQueries = ["saf", "term"];

    /// <summary>One folder for every ten files, as in a typical home folder.</summary>
    public static int DefaultFolders(int files) => Math.Max(files / 10, 1);

    /// <summary>SplitMix64 of <paramref name="value"/>: the same number always gives the same result.</summary>
    internal static ulong Mix(ulong value)
    {
        unchecked
        {
            var z = value + 0x9E37_79B9_7F4A_7C15;
            z = (z ^ (z >> 30)) * 0xBF58_476D_1CE4_E5B9;
            z = (z ^ (z >> 27)) * 0x94D0_49BB_1331_11EB;
            return z ^ (z >> 31);
        }
    }

    /// <summary>The name of file <paramref name="n"/>: "quarterly report 18342.pdf". The number keeps every name unique.</summary>
    public static string FileName(int n)
    {
        var hash = Mix((ulong)n);
        var first = Words[(int)(hash % (ulong)Words.Length)];
        var second = Words[(int)((hash >> 16) % (ulong)Words.Length)];
        var extension = Extensions[(int)((hash >> 32) % (ulong)Extensions.Length)];
        return $"{first} {second} {n}.{extension}";
    }

    /// <summary>
    /// Writes <paramref name="files"/> empty files spread over
    /// <paramref name="folders"/> folders at <paramref name="root"/>, which must be
    /// missing or empty. Folders are made in order, each inside the root or an
    /// earlier folder; then each folder's files are made on whichever processor
    /// is free, each opened new and closed at once, with nothing written.
    /// </summary>
    /// <exception cref="IOException">The folder has something in it already, and nothing was written; or a file or folder could not be made.</exception>
    public static (int Files, int Folders) Write(string root, int files, int folders)
    {
        if (Directory.Exists(root) && Directory.EnumerateFileSystemEntries(root).Any())
        {
            throw new IOException($"{root} is not empty; the tree is written only into an empty folder");
        }
        Directory.CreateDirectory(root);
        var paths = new string[folders];
        for (var n = 0; n < folders; n++)
        {
            var hash = Mix(unchecked((ulong)n + 0xF0_1DE5));
            var parent = n < 12 ? root : paths[(int)(hash % (ulong)n)];
            var word = FolderWords[(int)((hash >> 20) % (ulong)FolderWords.Length)];
            paths[n] = Path.Combine(parent, $"{word} {n}");
            Directory.CreateDirectory(paths[n]);
        }
        // File n goes in folder n % folders.
        Parallel.For(0, folders, folder =>
        {
            for (var n = folder; n < files; n += folders)
            {
                File.OpenHandle(Path.Combine(paths[folder], FileName(n)), FileMode.CreateNew, FileAccess.Write).Dispose();
            }
        });
        return (files, folders);
    }
}
