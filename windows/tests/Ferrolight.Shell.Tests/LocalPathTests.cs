using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// Which drive a path names a file on, so an icon is read only from a file on
/// this computer: a path Windows could follow to another computer by its name
/// alone has no drive (#75).
/// </summary>
public class LocalPathTests
{
    [Theory]
    [InlineData(@"C:\Users\dilip\Downloads\tool.ico", @"C:\")]
    [InlineData(@"d:\Apps\Tool.exe", @"D:\")]
    [InlineData(@"C:/Users/dilip/tool.ico", @"C:\")]
    [InlineData(@"C:\", @"C:\")]
    [InlineData(@"\\?\C:\Users\dilip\a very deep folder\tool.exe", @"C:\")]
    public void A_path_from_a_drive_letters_root_is_on_that_drive(string path, string drive)
    {
        Assert.Equal(drive, LocalPath.DriveOf(path));
    }

    [Theory]
    [InlineData(@"\\203.0.113.5\share\x.ico")]
    [InlineData(@"//203.0.113.5/share/x.ico")]
    [InlineData(@"\\server@SSL@443\DavWWWRoot\x.ico")]
    [InlineData(@"\\?\UNC\server\share\x.ico")]
    [InlineData(@"\\.\pipe\x")]
    [InlineData(@"\\.\C:\x.ico")]
    [InlineData(@"\??\C:\x.ico")]
    [InlineData(@"\??\UNC\server\share\x.ico")]
    public void A_path_to_another_computer_or_a_device_has_no_drive(string path)
    {
        Assert.Null(LocalPath.DriveOf(path));
    }

    [Theory]
    [InlineData(@"http://203.0.113.5/x.ico")]
    [InlineData(@"file://203.0.113.5/share/x.ico")]
    [InlineData(@"%SystemRoot%\System32\shell32.dll")]
    [InlineData(@"C:tool.ico")]
    [InlineData(@"\Windows\tool.ico")]
    [InlineData(@"tool.ico")]
    [InlineData(@"1:\tool.ico")]
    [InlineData("")]
    public void A_path_not_from_a_drive_letters_root_has_no_drive(string path)
    {
        Assert.Null(LocalPath.DriveOf(path));
    }
}
