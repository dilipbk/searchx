using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>What is logged when indexing the user folder does not start (#82).</summary>
public static class IndexStartLog
{
    /// <summary>
    /// The one line to log for starting to index <paramref name="folder"/> (null
    /// when Windows did not name it), which came to <paramref name="outcome"/>, or
    /// threw <paramref name="failure"/>; null when there is nothing to tell: it
    /// started, or the core was disposed because Ferrolight is quitting.
    /// </summary>
    public static string? Line(string? folder, IndexFolderOutcome outcome, Exception? failure)
    {
        var what = folder is null ? "the user folder" : folder;
        return failure switch
        {
            ObjectDisposedException => null,
            not null => $"indexing {what} did not start: {failure.Message}",
            null when outcome == IndexFolderOutcome.Started => null,
            null => $"indexing {what} did not start ({outcome}).",
        };
    }
}
