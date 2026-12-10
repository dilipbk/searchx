using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// The folder tree the measurement indexes: the same tree, name for name, as the
/// Mac's SyntheticTree writes, so the two platforms' numbers are over the same files.
/// </summary>
public class SyntheticTreeTests
{
    /// <summary>Every file and folder under <paramref name="root"/>, relative to it with '/', sorted.</summary>
    private static (List<string> Files, List<string> Folders) Contents(string root)
    {
        string Relative(string path) => Path.GetRelativePath(root, path).Replace('\\', '/');
        var files = Directory.EnumerateFiles(root, "*", SearchOption.AllDirectories).Select(Relative).Order(StringComparer.Ordinal).ToList();
        var folders = Directory.EnumerateDirectories(root, "*", SearchOption.AllDirectories).Select(Relative).Order(StringComparer.Ordinal).ToList();
        return (files, folders);
    }

    [Fact]
    public void Names_each_file_as_the_mac_does()
    {
        // Worked out from the Mac's SyntheticTree.fileName, outside either app.
        Assert.Equal("contract meeting 0.txt", SyntheticTree.FileName(0));
        Assert.Equal("meeting summary 1.jpeg", SyntheticTree.FileName(1));
        Assert.Equal("plan notes 18342.csv", SyntheticTree.FileName(18342));
        Assert.Equal("notes project 499999.csv", SyntheticTree.FileName(499_999));
    }

    [Fact]
    public void Nests_the_folders_as_the_mac_does()
    {
        using var temp = new TempFolder("tree-nesting");
        var root = temp.At("home");
        SyntheticTree.Write(root, files: 14, folders: 14);
        var folders = Contents(root).Folders;
        Assert.Contains("Downloads 11", folders);
        Assert.Contains("drafts 1/Documents 12", folders);
        Assert.Contains("shared 10/Desktop 13", folders);
    }

    [Fact]
    public void Writes_the_files_and_folders_asked_for()
    {
        using var temp = new TempFolder("tree");
        var root = temp.At("home");
        var written = SyntheticTree.Write(root, files: 500, folders: 50);
        Assert.Equal((500, 50), written);
        var (files, folders) = Contents(root);
        Assert.Equal(500, files.Count);
        Assert.Equal(50, folders.Count);
        Assert.All(files, file => Assert.Equal(0, new FileInfo(Path.Combine(root, file)).Length));
    }

    [Fact]
    public void Writes_the_same_tree_each_time()
    {
        using var first = new TempFolder("tree-a");
        using var second = new TempFolder("tree-b");
        SyntheticTree.Write(first.At("home"), files: 300, folders: 30);
        SyntheticTree.Write(second.At("home"), files: 300, folders: 30);
        var a = Contents(first.At("home"));
        var b = Contents(second.At("home"));
        Assert.Equal(a.Files, b.Files);
        Assert.Equal(a.Folders, b.Folders);
    }

    [Fact]
    public void Names_files_as_a_person_might()
    {
        using var temp = new TempFolder("tree-names");
        SyntheticTree.Write(temp.At("home"), files: 400, folders: 40);
        var names = Contents(temp.At("home")).Files.Select(Path.GetFileName).ToList();
        foreach (var name in names)
        {
            Assert.Contains(Path.GetExtension(name)!.TrimStart('.'), SyntheticTree.Extensions);
            Assert.False(name!.StartsWith('.'), name);
        }
        // Each word of the typed Queries starts some file's name.
        foreach (var query in MeasureQueries.All.Where(query => !SyntheticTree.AppQueries.Contains(query)))
        {
            var word = query.Split(' ')[0];
            Assert.True(names.Any(name => name!.StartsWith(word, StringComparison.Ordinal)), $"no file starts with {word}");
        }
    }

    [Fact]
    public void Has_one_folder_for_every_ten_files_unless_asked_otherwise()
    {
        Assert.Equal(50_000, SyntheticTree.DefaultFolders(500_000));
        Assert.Equal(1, SyntheticTree.DefaultFolders(5));
    }

    [Fact]
    public void Never_writes_into_a_folder_that_has_something_in_it()
    {
        using var temp = new TempFolder("tree-busy");
        var root = temp.At("home");
        Directory.CreateDirectory(root);
        File.WriteAllText(Path.Combine(root, "keep.txt"), "");
        var problem = Assert.Throws<IOException>(() => SyntheticTree.Write(root, files: 10, folders: 2));
        Assert.Equal($"{root} is not empty; the tree is written only into an empty folder", problem.Message);
        Assert.Equal(["keep.txt"], Contents(root).Files);
    }
}
