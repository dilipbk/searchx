using System.Globalization;
using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>What the notification-area menu says of the file index, in the Mac's words.</summary>
public class IndexStatusTextTests
{
    private static readonly CultureInfo English = CultureInfo.InvariantCulture;

    private static IndexStatus Status(IndexState state, ulong files) => new(files, 3, 0, 0, state, false);

    [Fact]
    public void Before_indexing_has_started_or_found_a_file_it_says_files_are_being_indexed()
    {
        Assert.Equal("Indexing files…", IndexStatusText.MenuText(null, default, English));
        Assert.Equal("Indexing files…", IndexStatusText.MenuText(IndexFolderOutcome.Started, Status(IndexState.Idle, 0), English));
        Assert.Equal("Indexing files…", IndexStatusText.MenuText(IndexFolderOutcome.Started, Status(IndexState.Scanning, 0), English));
    }

    [Fact]
    public void While_reading_it_counts_the_files_found_so_far()
    {
        Assert.Equal("Indexing… 1 file", IndexStatusText.MenuText(IndexFolderOutcome.Started, Status(IndexState.Scanning, 1), English));
        Assert.Equal("Indexing… 12,345 files", IndexStatusText.MenuText(IndexFolderOutcome.Started, Status(IndexState.Scanning, 12_345), English));
    }

    [Fact]
    public void Once_caught_up_it_says_how_many_files_are_indexed()
    {
        Assert.Equal("48,210 files indexed", IndexStatusText.MenuText(IndexFolderOutcome.Started, Status(IndexState.Watching, 48_210), English));
        Assert.Equal("1 file indexed", IndexStatusText.MenuText(IndexFolderOutcome.Started, Status(IndexState.NotWatching, 1), English));
    }

    [Fact]
    public void Numbers_are_written_as_the_person_reads_them()
    {
        var german = (CultureInfo)CultureInfo.InvariantCulture.Clone();
        german.NumberFormat.NumberGroupSeparator = ".";
        Assert.Equal("Indexing… 12.345 files", IndexStatusText.MenuText(IndexFolderOutcome.Started, Status(IndexState.Scanning, 12_345), german));
    }

    [Fact]
    public void When_indexing_could_not_start_it_says_the_index_is_unavailable()
    {
        Assert.Equal("File index unavailable", IndexStatusText.MenuText(IndexFolderOutcome.NotAFolder, default, English));
        Assert.Equal("File index unavailable", IndexStatusText.MenuText(IndexFolderOutcome.CouldNotStart, default, English));
    }
}
