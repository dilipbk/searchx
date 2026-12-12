using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// How a shortcut (.lnk) is drawn: with its own icon only when Windows would
/// read it from a file all on this computer; otherwise with the icon of the
/// type of what it opens, which touches no file (#75, #79).
/// </summary>
public class ShortcutIconTests
{
    private const string Shortcut = @"C:\Users\dilip\Desktop\Tool.lnk";

    /// <summary>The files this computer holds whole; any other path stands for one on another computer, or in the cloud only.</summary>
    private static readonly HashSet<string> Local = new(StringComparer.OrdinalIgnoreCase)
    {
        @"C:\Program Files\Tool\Tool.exe",
        @"C:\Program Files\Tool\Tool.ico",
        @"C:\Users\dilip\Documents\Site.url",
        @"C:\Users\dilip\Documents\Other.lnk",
        @"C:\Users\dilip\Documents\Report.pdf",
        @"C:\Users\dilip\Projects",
    };

    /// <summary>The person's own folders, which Windows draws with icons of their own.</summary>
    private static readonly HashSet<string> KnownFolders = new(StringComparer.OrdinalIgnoreCase)
    {
        @"C:\Users\dilip\Downloads",
    };

    private static IconKey For(string iconFile, string target, bool targetIsFolder = false) =>
        ShortcutIcon.For(Shortcut, iconFile, target, targetIsFolder, Local.Contains, KnownFolders);

    [Fact]
    public void A_shortcut_whose_icon_file_is_on_this_computer_shows_its_own_icon()
    {
        Assert.Equal(IconKey.OwnIcon(Shortcut), For(@"C:\Program Files\Tool\Tool.ico", @"\\203.0.113.5\share\Tool.exe"));
    }

    [Fact]
    public void A_shortcut_whose_icon_file_is_not_on_this_computer_shows_the_icon_of_what_it_opens_type()
    {
        Assert.Equal(IconKey.FileType(".exe"), For(@"\\203.0.113.5\share\x.ico", @"C:\Program Files\Tool\Tool.exe"));
        Assert.Equal(IconKey.FileType(".exe"), For(@"C:\Users\dilip\OneDrive\cloud only.ico", @"C:\Program Files\Tool\Tool.exe"));
        Assert.Equal(IconKey.Folder, For(@"\\203.0.113.5\share\x.ico", @"C:\Users\dilip\Projects", targetIsFolder: true));
    }

    [Fact]
    public void A_shortcut_with_no_icon_file_to_a_program_or_icon_on_this_computer_shows_its_own_icon()
    {
        Assert.Equal(IconKey.OwnIcon(Shortcut), For("", @"C:\Program Files\Tool\Tool.exe"));
        Assert.Equal(IconKey.OwnIcon(Shortcut), For("", @"C:\Program Files\Tool\Tool.ico"));
    }

    [Fact]
    public void A_shortcut_with_no_icon_file_to_a_program_not_on_this_computer_shows_the_programs_type()
    {
        Assert.Equal(IconKey.FileType(".exe"), For("", @"\\203.0.113.5\share\Tool.exe"));
        Assert.Equal(IconKey.FileType(".exe"), For("", @"C:\Users\dilip\OneDrive\Apps\cloud only.exe"));
    }

    [Fact]
    public void A_shortcut_with_no_icon_file_to_anything_else_shows_its_type_because_that_could_name_an_icon_elsewhere()
    {
        // A .url or a .lnk names its own icon file, and a folder's desktop.ini can name one, anywhere.
        Assert.Equal(IconKey.FileType(".url"), For("", @"C:\Users\dilip\Documents\Site.url"));
        Assert.Equal(IconKey.FileType(".lnk"), For("", @"C:\Users\dilip\Documents\Other.lnk"));
        Assert.Equal(IconKey.Folder, For("", @"C:\Users\dilip\Projects", targetIsFolder: true));
        Assert.Equal(IconKey.FileType(".pdf"), For("", @"C:\Users\dilip\Documents\Report.pdf"));
    }

    [Fact]
    public void A_shortcut_with_no_icon_file_to_one_of_the_persons_own_folders_shows_that_folders_icon()
    {
        // As the folder's own Result does, such as the Downloads shortcut Windows puts in Links.
        Assert.Equal(IconKey.OwnIcon(@"C:\Users\dilip\Downloads"), For("", @"C:\Users\dilip\Downloads", targetIsFolder: true));
        Assert.Equal(IconKey.OwnIcon(@"c:\users\dilip\downloads"), For("", @"c:\users\dilip\downloads", targetIsFolder: true));
        Assert.Equal(IconKey.Folder, For(@"\\203.0.113.5\share\x.ico", @"C:\Users\dilip\Downloads", targetIsFolder: true));
    }

    [Fact]
    public void A_shortcut_that_opens_no_file_shows_the_shortcut_type()
    {
        // Such as one to a Control Panel page: what it opens is no path to look at.
        Assert.Equal(IconKey.FileType(".lnk"), For("", ""));
    }
}
