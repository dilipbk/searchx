using System.Globalization;
using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>What the notification-area menu says of the file index, in the same words as the Mac's menu.</summary>
public static class IndexStatusText
{
    /// <summary>
    /// The menu's line about the file index: <paramref name="outcome"/> is what
    /// starting to index came to (null while it is still starting), and
    /// <paramref name="status"/> what the index holds and does now. Numbers are
    /// written for <paramref name="culture"/>.
    /// </summary>
    public static string MenuText(IndexFolderOutcome? outcome, IndexStatus status, CultureInfo culture)
    {
        if (outcome is not null and not IndexFolderOutcome.Started)
        {
            return "File index unavailable";
        }
        var files = status.Files == 1 ? "1 file" : $"{status.Files.ToString("N0", culture)} files";
        return status.State switch
        {
            IndexState.Watching or IndexState.NotWatching => $"{files} indexed",
            // A first reading counts up from its first folder.
            IndexState.Scanning when status.Files > 0 => $"Indexing… {files}",
            _ => "Indexing files…",
        };
    }
}
