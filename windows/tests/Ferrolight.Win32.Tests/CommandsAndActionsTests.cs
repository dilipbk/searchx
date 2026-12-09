using Ferrolight.Shell;
using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// The Windows side of Commands and secondary actions (#56), checked without
/// locking, sleeping, restarting or shutting down, and without asking for
/// administrator rights: that each is allowed, and that each file type run as
/// administrator is one Windows itself can elevate.
/// </summary>
public sealed class CommandsAndActionsTests : IDisposable
{
    private readonly TempFolder _folder = new("commands-win32");

    public void Dispose() => _folder.Dispose();

    private static void OnWindows() => Assert.SkipUnless(OperatingSystem.IsWindows(), "Needs Windows.");

    [Fact]
    public void Restart_and_shut_down_would_be_allowed_turning_on_the_shutdown_privilege_and_off_again()
    {
        OnWindows();
        Assert.True(CommandRunner.SetShutdownPrivilege(true), "the shutdown privilege could not be turned on");
        Assert.True(CommandRunner.SetShutdownPrivilege(false), "the shutdown privilege could not be turned off");
    }

    [Fact]
    public void Windows_says_which_sleep_states_this_pc_has()
    {
        OnWindows();
        Assert.Matches("^S3 (yes|no), Modern Standby (yes|no)$", CommandRunner.SleepStates());
    }

    [Fact]
    public void Emptying_the_recycle_bin_empties_a_bin_with_a_file_in_it()
    {
        OnWindows();
        // It empties the whole bin, so only on a CI runner, never a person's own PC.
        Assert.SkipUnless(Environment.GetEnvironmentVariable("CI") == "true", "Empties the Recycle Bin: only on CI.");
        var file = _folder.At("recycled.txt");
        File.WriteAllText(file, "to the bin");
        Assert.True(CommandRunner.Recycle(file), "the file was not sent to the Recycle Bin");
        Assert.False(File.Exists(file));
        Assert.True(CommandRunner.RecycleBinItems() > 0, $"the bin holds {CommandRunner.RecycleBinItems()} items after recycling");

        Assert.True(CommandRunner.EmptyRecycleBin() >= 0);

        Assert.Equal(0, CommandRunner.RecycleBinItems());
    }

    [Theory]
    [InlineData(".exe")]
    [InlineData(".bat")]
    [InlineData(".cmd")]
    [InlineData(".msc")]
    [InlineData(".cpl")]
    public void Each_type_run_as_administrator_is_one_windows_can_elevate(string extension)
    {
        OnWindows();
        Assert.False(string.IsNullOrEmpty(Opener.RunAsCommand(extension)), $"Windows has no runas verb for {extension}");
    }

    [Fact]
    public void Windows_registers_a_command_to_run_a_powershell_script()
    {
        OnWindows();
        var command = Opener.PowerShellCommand();
        // What the type has instead, to say why when it has no "Run with PowerShell".
        var verbs = string.Join("; ", new[] { "0", "open", "edit", "runas", "runasuser", "Windows.PowerShell.Run" }
            .Select(verb => $"{verb}: {Opener.Command(".ps1", verb) ?? "none"}"));
        // Then .ps1 files offer no Run as administrator, as the owner chose (see the PR): said, not failed.
        Assert.SkipWhen(command is null, $"Windows has no \"Run with PowerShell\" for .ps1 files here; its verbs: {verbs}; it opens with {Opener.DefaultProgram(".ps1") ?? "nothing"}");
        Assert.Contains("%1", command!);
        Assert.Contains("powershell", command, StringComparison.OrdinalIgnoreCase);
        var launch = RunAsAdministrator.Launch(new Boundary.Result("fix.ps1", @"C:\Users\me\fix.ps1", Boundary.Kind.File, Boundary.Tier.ExactName), null, command);
        Assert.NotNull(launch);
        Assert.True(File.Exists(Environment.ExpandEnvironmentVariables(launch.File)), $"{launch.File} is not there");
    }

    [Fact]
    public void A_text_file_can_be_opened_with_at_least_one_app()
    {
        OnWindows();
        var file = _folder.At("notes.txt");
        File.WriteAllText(file, "notes");

        var apps = Wait.OnSta(() => OpenWith.Apps(file));

        Assert.NotEmpty(apps);
        Assert.All(apps, app => Assert.False(string.IsNullOrWhiteSpace(app.Name)));
    }

    [Fact]
    public void A_folder_has_no_apps_to_open_it_with()
    {
        OnWindows();
        Assert.Empty(Wait.OnSta(() => OpenWith.Apps(_folder.Path)));
    }

    [Fact]
    public void A_path_no_longer_there_is_neither_revealed_nor_run_as_administrator()
    {
        OnWindows();
        var gone = _folder.At("never there.exe");
        Assert.Equal(Opener.Gone, Explorer.Reveal(gone));
        Assert.Equal(Opener.Gone, Opener.RunAsAdministrator(new ElevatedLaunch(gone, "", _folder.Path)));
        Assert.False(OpenWith.Open(gone, new OpenWithApp("Notepad", @"C:\Windows\System32\notepad.exe", true)));
    }
}
