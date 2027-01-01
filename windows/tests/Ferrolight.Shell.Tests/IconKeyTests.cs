using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>Which icon a Result shows: one per app, one per file type, and one per file or folder only where it has its own.</summary>
public class IconKeyTests
{
    private static readonly HashSet<string> KnownFolders = new(StringComparer.OrdinalIgnoreCase)
    {
        @"C:\Users\dilip\Downloads",
        @"C:\Users\dilip\OneDrive",
    };

    private static IconKey? For(Kind kind, string locator) =>
        IconKey.For(new Result("name", locator, kind, Tier.NamePrefix), KnownFolders);

    [Fact]
    public void A_window_has_its_apps_icon()
    {
        Assert.Equal(IconKey.App("MSEdge"), For(Kind.Window, "MSEdge"));
        Assert.Equal(IconKey.OwnIcon(@"C:\Tools\tool.exe"), For(Kind.Window, @"C:\Tools\tool.exe"));
    }

    [Fact]
    public void An_app_has_its_own_icon()
    {
        Assert.Equal(IconKey.App("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), For(Kind.App, "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"));
    }

    [Fact]
    public void A_file_shows_the_icon_of_its_type_whatever_case_its_extension_is_in()
    {
        Assert.Equal(IconKey.FileType(".pdf"), For(Kind.File, @"C:\Users\dilip\Documents\Tax Report.pdf"));
        Assert.Equal(IconKey.FileType(".pdf"), For(Kind.File, @"C:\Users\dilip\SCAN.PDF"));
        Assert.Equal(IconKey.FileType(".gz"), For(Kind.File, @"C:\Users\dilip\backup.tar.gz"));
    }

    [Fact]
    public void A_file_with_no_extension_shows_the_icon_of_files_with_none()
    {
        Assert.Equal(IconKey.FileType(""), For(Kind.File, @"C:\Users\dilip\Makefile"));
        Assert.Equal(IconKey.FileType(""), For(Kind.File, @"C:\Users\dilip\.gitconfig"));
        Assert.Equal(IconKey.FileType(""), For(Kind.File, @"C:\Users\dilip\notes."));
        Assert.Equal(IconKey.FileType(""), For(Kind.File, @"C:\Users\dilip\v1.2\README"));
    }

    [Fact]
    public void A_file_of_a_type_that_carries_its_own_icon_shows_its_own()
    {
        foreach (var name in new[] { "setup.exe", "Chrome.lnk", "app.ICO", "pointer.cur", "busy.ani" })
        {
            var path = $@"C:\Users\dilip\Downloads\{name}";
            Assert.Equal(IconKey.OwnIcon(path), For(Kind.File, path));
        }
    }

    [Fact]
    public void An_internet_shortcut_shows_the_icon_of_its_type_because_its_own_can_be_on_another_computer()
    {
        // Its IconFile can name a share on another computer, and reading it there sends the person's credentials (#75).
        Assert.Equal(IconKey.FileType(".url"), For(Kind.File, @"C:\Users\dilip\Downloads\Site.url"));
        Assert.Equal(IconKey.FileType(".url"), For(Kind.File, @"C:\Users\dilip\Downloads\INVOICE.URL"));
    }

    [Fact]
    public void A_folder_shows_the_folder_icon_unless_it_is_one_of_the_persons_own_folders()
    {
        Assert.Equal(IconKey.Folder, For(Kind.Folder, @"C:\Users\dilip\Projects"));
        Assert.Equal(IconKey.Folder, For(Kind.Folder, @"C:\Users\dilip\Projects\Downloads"));
        Assert.Equal(IconKey.OwnIcon(@"C:\Users\dilip\Downloads"), For(Kind.Folder, @"C:\Users\dilip\Downloads"));
        Assert.Equal(IconKey.OwnIcon(@"c:\users\dilip\onedrive"), For(Kind.Folder, @"c:\users\dilip\onedrive"));
    }

    [Fact]
    public void Rows_that_are_not_apps_files_or_folders_have_no_icon_to_fetch()
    {
        Assert.Null(For(Kind.Settings, "ms-settings:bluetooth"));
        Assert.Null(For(Kind.WebSearch, "https://www.google.com/search?q=x"));
        Assert.Null(For(Kind.Answer, "2+2"));
        Assert.Null(For(Kind.Suggestion, "calc"));
    }
}
