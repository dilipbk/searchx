using System.Diagnostics;
using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>Which drives are built into the PC, on the PC the tests run on.</summary>
public class BuiltInDrivesTests
{
    [Fact]
    public void The_drive_Windows_is_on_is_one()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Real drives need Windows.");
        var folders = BuiltInDrives.Folders().ToArray();

        Assert.Contains(Path.GetPathRoot(Environment.SystemDirectory)!, folders);
        Assert.All(folders, folder => Assert.True(Directory.Exists(folder), folder));
    }

    [Fact]
    public void A_letter_given_to_a_folder_is_not_one_although_Windows_calls_it_fixed()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Real drives need Windows.");
        var used = DriveInfo.GetDrives().Select(drive => drive.Name[0]).ToHashSet();
        var letter = "ZYXWVUTSRQPONMLKJIHGFEDCBA".First(free => !used.Contains(free));
        Subst($"{letter}:", Path.GetTempPath().TrimEnd('\\'));
        try
        {
            Assert.Equal(DriveType.Fixed, new DriveInfo($"{letter}").DriveType);

            Assert.DoesNotContain($@"{letter}:\", BuiltInDrives.Folders());
        }
        finally
        {
            Subst($"{letter}:", "/d");
        }
    }

    /// <summary>By how Windows says a drive is attached, its <c>STORAGE_BUS_TYPE</c>.</summary>
    [Theory]
    [InlineData(17, true)] // NVMe
    [InlineData(11, true)] // SATA
    [InlineData(12, true)] // SD, as a laptop's own soldered storage is
    [InlineData(16, true)] // several disks Windows joined into one
    [InlineData(7, false)] // USB
    [InlineData(4, false)] // FireWire
    [InlineData(9, false)] // iSCSI, a disk on another computer
    [InlineData(14, false)] // a disk Windows makes up
    [InlineData(15, false)] // a disk that is a file
    public void Only_what_is_attached_inside_the_PC_is_built_in(int bus, bool builtIn) =>
        Assert.Equal(builtIn, BuiltInDrives.IsBuiltIn(bus));

    private static void Subst(params string[] arguments)
    {
        using var subst = Process.Start("subst.exe", arguments);
        Assert.True(subst.WaitForExit(TimeSpan.FromSeconds(10)) && subst.ExitCode == 0, "subst did not run");
    }
}
