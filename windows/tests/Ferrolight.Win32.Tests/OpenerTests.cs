using System.Diagnostics;
using Ferrolight.Shell;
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

    /// <summary>A folder in <paramref name="folder"/> whose path is over 260 characters long, made.</summary>
    internal static string LongFolder(TempFolder folder)
    {
        var path = Path.Combine(folder.Path, new string('a', 100), new string('b', 100), new string('c', 100));
        Directory.CreateDirectory(path);
        Assert.True(path.Length > 300);
        return path;
    }

    [Fact]
    public void A_file_at_a_path_over_260_characters_is_opened_in_its_app()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Opening a file needs Windows.");
        using var folder = new TempFolder("open-long");
        var file = Path.Combine(LongFolder(folder), "deep note.txt");
        File.WriteAllText(file, "opened from deep down");
        string[] apps = ["notepad", "OpenWith"];
        var running = apps.SelectMany(Process.GetProcessesByName).Select(p => p.Id).ToHashSet();
        Process? started = null;
        try
        {
            Assert.Equal(0, Opener.OpenPath(file));

            Wait.Until(() => (started = apps.SelectMany(Process.GetProcessesByName).FirstOrDefault(p => !running.Contains(p.Id))) is not null, TimeSpan.FromSeconds(30));
            Assert.True(started is not null, "No new notepad or OpenWith process within 30 s.");
            // Started is not opened: Notepad names the file it opened in its title.
            var opened = Wait.Until(() => TopWindows.Titles("Notepad").Any(title => title.Contains("deep note", StringComparison.OrdinalIgnoreCase)), TimeSpan.FromSeconds(30));
            Assert.True(opened, $"No Notepad window named the file within 30 s: {string.Join(", ", TopWindows.Titles("Notepad").Select(t => $"\"{t}\"").DefaultIfEmpty("none"))}.");
        }
        finally
        {
            try
            {
                started?.Kill(entireProcessTree: true);
                started?.WaitForExit(TimeSpan.FromSeconds(5));
            }
            catch (Exception)
            {
                // Already gone.
            }
        }
    }

    [Fact]
    public void A_path_that_is_no_longer_there_is_not_handed_to_Windows()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Opening a file needs Windows.");
        using var folder = new TempFolder("open");

        Assert.Equal(Opener.Gone, Opener.OpenPath(folder.At("never there.cmd")));
    }

    [Fact]
    public void An_address_no_app_opens_is_not_handed_to_Windows_which_would_offer_the_Store()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Opening an address needs Windows.");
        var before = Process.GetProcessesByName("OpenWith").Select(p => p.Id).ToHashSet();

        Assert.Equal(OpenFailure.NoApp, Opener.OpenAddress("ferrolight-no-app-opens-this://search?q=x"));

        Assert.False(Wait.Until(() => Process.GetProcessesByName("OpenWith").Any(p => !before.Contains(p.Id)), TimeSpan.FromSeconds(3)),
            "Windows asked which app to open it with.");
    }

    /// <summary>A browser's scheme, and one that only a packaged app takes, as many apps from the Store do.</summary>
    [Theory]
    [InlineData("https://example.com/")]
    [InlineData("HTTPS://example.com/")]
    [InlineData("ms-settings:about")]
    public void An_address_an_app_opens_is_known_to_have_one(string address)
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Windows knows which app opens an address.");
        Assert.True(Opener.HasApp(address), $"Windows names no app for {address}.");
    }
}
