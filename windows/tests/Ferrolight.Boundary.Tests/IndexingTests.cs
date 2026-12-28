using Xunit;

namespace Ferrolight.Boundary.Tests;

/// <summary>Indexing a folder on disk through the boundary, and reading how far it has got.</summary>
public sealed class IndexingTests : IDisposable
{
    private readonly string _home = Directory.CreateTempSubdirectory("ferrolight-home-").FullName;
    private readonly string _data = Directory.CreateTempSubdirectory("ferrolight-data-").FullName;

    public void Dispose()
    {
        foreach (var folder in new[] { _home, _data })
        {
            try
            {
                Directory.Delete(folder, recursive: true);
            }
            catch (IOException)
            {
            }
        }
    }

    private string Write(string relative)
    {
        var path = Path.Combine(_home, relative);
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        File.WriteAllText(path, "");
        return path;
    }

    private static IndexStatus WaitUntilWatching(Core core)
    {
        var deadline = DateTime.UtcNow.AddSeconds(30);
        while (core.IndexStatus() is var status && status.State != IndexState.Watching)
        {
            Assert.True(DateTime.UtcNow < deadline, $"still {status.State} after 30 s");
            Thread.Sleep(20);
        }
        return core.IndexStatus();
    }

    [Fact]
    public void Before_anything_is_indexed_the_index_is_idle_and_empty()
    {
        using var core = new Core();

        Assert.Equal(new IndexStatus(0, 0, 0, 0, IndexState.Idle, false), core.IndexStatus());
    }

    [Fact]
    public void The_home_folder_is_indexed_and_its_files_and_folders_are_found_by_name()
    {
        var report = Write(Path.Combine("Documents", "Taxes", "tax report.pdf"));
        using var core = new Core();

        Assert.Equal(IndexFolderOutcome.Started, core.IndexFolders(_home, _data));
        var status = WaitUntilWatching(core);

        Assert.Equal((1ul, 2ul), (status.Files, status.Folders));
        var found = Assert.Single(core.Search("tax report", 10), r => r.Kind == Kind.File);
        Assert.Equal(report, found.Locator);
        Assert.Contains(core.Search("taxes", 10), r => r.Kind == Kind.Folder && r.Locator == Path.GetDirectoryName(report));
    }

    [Fact]
    public void Documents_moved_out_of_the_home_folder_is_indexed_with_it()
    {
        var moved = Directory.CreateTempSubdirectory("ferrolight-moved-documents-").FullName;
        try
        {
            var letter = Path.Combine(moved, "moved letter.txt");
            File.WriteAllText(letter, "");
            using var core = new Core();

            Assert.True(core.SetOwnFolders([moved, Path.Combine(_home, "Documents")]));
            Assert.Equal(IndexFolderOutcome.Started, core.IndexFolders(_home, _data));
            WaitUntilWatching(core);

            Assert.Contains(core.Search("moved letter", 10), r => r.Kind == Kind.File && r.Locator == letter);
        }
        finally
        {
            Directory.Delete(moved, recursive: true);
        }
    }

    [Fact]
    public void A_built_in_drive_is_indexed_with_the_home_folder()
    {
        // A folder stands in for the drive.
        var drive = Directory.CreateTempSubdirectory("ferrolight-drive-").FullName;
        try
        {
            Directory.CreateDirectory(Path.Combine(drive, "Sayusha"));
            var image = Path.Combine(drive, "Sayusha", "imagebaby.jpg");
            File.WriteAllText(image, "");
            using var core = new Core();

            Assert.True(core.SetDrives([drive]));
            Assert.Equal(IndexFolderOutcome.Started, core.IndexFolders(_home, _data));
            WaitUntilWatching(core);

            Assert.Contains(core.Search("imagebaby", 10), r => r.Kind == Kind.File && r.Locator == image);
            Assert.Contains(core.Search("sayusha", 10), r => r.Kind == Kind.Folder && r.Locator == Path.GetDirectoryName(image));
        }
        finally
        {
            Directory.Delete(drive, recursive: true);
        }
    }

    [Fact]
    public void A_home_folder_whose_name_is_not_text_is_refused_rather_than_another_indexed()
    {
        // A lone surrogate has no UTF-8 form. Written with U+FFFD in its place, it names
        // another folder, here one that exists, so that folder would be indexed instead.
        var standIn = _home + "-�";
        Directory.CreateDirectory(standIn);
        File.WriteAllText(Path.Combine(standIn, "not mine.txt"), "");
        try
        {
            using var core = new Core();

            Assert.Equal(IndexFolderOutcome.NotAFolder, core.IndexFolders(_home + "-\uD800", _data));
            Assert.Equal(IndexState.Idle, core.IndexStatus().State);
        }
        finally
        {
            Directory.Delete(standIn, recursive: true);
        }
    }

    [Fact]
    public void A_data_folder_whose_name_is_not_text_is_refused_rather_than_another_used()
    {
        Write("receipt.txt");
        using var core = new Core();

        Assert.Equal(IndexFolderOutcome.CouldNotStart, core.IndexFolders(_home, _data + "-\uD800"));
        Assert.Equal(IndexState.Idle, core.IndexStatus().State);
        Assert.False(Directory.Exists(_data + "-�"));
    }

    [Fact]
    public void The_index_is_saved_in_the_data_folder_and_loaded_from_it_next_time()
    {
        Write("receipt.txt");
        using (var core = new Core())
        {
            core.IndexFolders(_home, _data);
            WaitUntilWatching(core);
            Assert.True(core.SaveIndex());
        }
        Assert.True(File.Exists(Path.Combine(_data, "file-index.bin")));

        using var again = new Core();
        again.IndexFolders(_home, _data);

        Assert.True(again.IndexStatus().LoadedSavedIndex);
        Assert.Contains(again.Search("receipt", 10), r => r.Kind == Kind.File);
    }

    [Fact]
    public void A_home_folder_that_is_not_there_is_not_a_folder()
    {
        using var core = new Core();

        Assert.Equal(IndexFolderOutcome.NotAFolder, core.IndexFolders(Path.Combine(_home, "missing"), _data));
        Assert.Equal(IndexState.Idle, core.IndexStatus().State);
        Assert.False(core.SaveIndex());
    }
}
