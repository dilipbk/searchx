using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// A file or folder opened with Enter, from real files: in the folder it is in,
/// as a double-click in Explorer does (#76), so a script or a program that reads
/// or writes files beside it finds them there.
/// </summary>
public class OpenerTests
{
    [Fact]
    public void A_file_is_opened_with_its_own_folder_as_the_working_folder()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Opening a file needs Windows.");
        using var folder = new TempFolder("open");
        const string Written = "written by the script.txt";
        // A file name relative to the working folder: where it lands is where the script ran.
        var script = folder.At("write beside me.cmd");
        File.WriteAllText(script, $"@echo opened> \"{Written}\"\r\n");
        var stray = Path.Combine(Environment.CurrentDirectory, Written);
        File.Delete(stray);
        try
        {
            Assert.Equal(0, Opener.OpenPath(script));

            var landed = Wait.Until(() => File.Exists(folder.At(Written)) || File.Exists(stray), TimeSpan.FromSeconds(30));
            Assert.True(landed, "The script did not run within 30 s.");
            Assert.False(File.Exists(stray), $"The script ran in Ferrolight's own folder, {Environment.CurrentDirectory}, not in its own.");
            Assert.True(File.Exists(folder.At(Written)));
        }
        finally
        {
            File.Delete(stray);
        }
    }

    [Fact]
    public void A_path_that_is_no_longer_there_is_not_handed_to_Windows()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Opening a file needs Windows.");
        using var folder = new TempFolder("open");

        Assert.Equal(Opener.Gone, Opener.OpenPath(folder.At("never there.cmd")));
    }
}
