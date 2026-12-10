using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>What is logged when indexing the user folder does not start: one line per failure, none for quitting (#82).</summary>
public class IndexStartLogTests
{
    private const string Folder = @"C:\Users\someone";

    [Fact]
    public void Indexing_that_started_logs_nothing()
    {
        Assert.Null(IndexStartLog.Line(Folder, IndexFolderOutcome.Started, failure: null));
    }

    [Fact]
    public void Quitting_before_indexing_started_logs_nothing()
    {
        // The core is disposed as Ferrolight quits; a start still on its way then throws this.
        Assert.Null(IndexStartLog.Line(Folder, IndexFolderOutcome.CouldNotStart, new ObjectDisposedException("Core")));
    }

    [Fact]
    public void A_failure_is_one_line_saying_why()
    {
        var line = IndexStartLog.Line(Folder, IndexFolderOutcome.CouldNotStart, new IOException("the disk is full"));

        Assert.Equal($@"indexing {Folder} did not start: the disk is full", line);
    }

    [Fact]
    public void A_folder_the_core_could_not_index_is_one_line_with_its_outcome()
    {
        Assert.Equal($@"indexing {Folder} did not start (NotAFolder).", IndexStartLog.Line(Folder, IndexFolderOutcome.NotAFolder, failure: null));
        Assert.Equal($@"indexing {Folder} did not start (CouldNotStart).", IndexStartLog.Line(Folder, IndexFolderOutcome.CouldNotStart, failure: null));
    }

    [Fact]
    public void A_user_folder_Windows_did_not_name_is_said_so()
    {
        var line = IndexStartLog.Line(null, IndexFolderOutcome.CouldNotStart, new InvalidOperationException("Windows did not say where the user folder or its data folder is."));

        Assert.Equal("indexing the user folder did not start: Windows did not say where the user folder or its data folder is.", line);
    }
}
