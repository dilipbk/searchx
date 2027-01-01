using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>Which app a window is of, by what Windows says of it, for the app's hotkey (ADR 0020).</summary>
public sealed class AppWindowRulesTests
{
    private static readonly ShellApp Calculator = new("Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", null, null);
    private static readonly ShellApp Paint = new("Paint Classic", @"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\mspaint.exe", @"C:\Windows\System32\mspaint.exe", null);
    private static readonly ShellApp Chrome = new("Chrome", "Chrome", @"C:\Program Files\Google\Chrome\chrome.exe", null);
    private static readonly ShellApp Mail = new("Mail", "Chrome._crx_mail", @"C:\Program Files\Google\Chrome\chrome.exe", "--app-id=mail");
    private static readonly ShellApp Prompt = new("Tools Prompt", "tools.prompt", @"C:\Windows\System32\cmd.exe", "/k tools.bat");
    private static readonly ShellApp Explorer = new("File Explorer", "Microsoft.Windows.Explorer", "::{52205FD8-5DFB-447D-801A-D0B52F2E83E1}", null);
    private static readonly ShellApp ControlPanel = new("Control Panel", "Microsoft.Windows.ControlPanel", "::{5399E694-6CE5-4D6C-8FCE-1D8870FDCBA0}", null);
    private static readonly ShellApp[] Entries = [Calculator, Paint, Chrome, Mail, Prompt, Explorer, ControlPanel];

    private static string[] Of(string? aumid, string? process, string? program)
    {
        var owner = new WindowOwner(aumid, process, program);
        var of = Entries.Where(entry => AppWindowRules.IsOf(entry.Aumid, owner, Entries)).Select(entry => entry.Name).ToArray();
        // What a window's row says it is of is what the app's hotkey takes it to be.
        Assert.Equal(of.FirstOrDefault(), AppWindowRules.AppOf(owner, Entries)?.Name);
        return of;
    }

    [Theory]
    [InlineData(false, false, false, false, true)]
    [InlineData(true, true, false, false, false)]
    [InlineData(false, false, true, false, false)]
    [InlineData(false, true, true, false, true)]
    [InlineData(false, false, false, true, false)]
    [InlineData(false, true, false, true, true)]
    public void A_window_is_switched_to_as_the_taskbar_has_it(bool isTool, bool asksForButton, bool isOwned, bool takesNoKeys, bool isSwitchedTo) =>
        Assert.Equal(isSwitchedTo, AppWindowRules.IsSwitchedTo(isTool, asksForButton, isOwned, takesNoKeys));

    [Fact]
    public void The_window_a_person_is_in_is_the_nearest_that_is_listed()
    {
        // 3 is a dialog of 2, which is listed beside its owner, 1.
        nint OwnerOf(nint window) => window - 1;
        Assert.Equal(2, AppWindowRules.Current(3, OwnerOf, window => window is 1 or 2));
        Assert.Equal(1, AppWindowRules.Current(1, OwnerOf, window => window is 1 or 2));
        Assert.Equal(0, AppWindowRules.Current(3, OwnerOf, _ => false));
    }

    [Fact]
    public void A_window_windows_says_nothing_of_is_no_apps() => Assert.Empty(Of(null, null, null));

    [Fact]
    public void The_id_on_the_window_decides_whatever_its_program_is()
    {
        Assert.Equal(["Mail"], Of("chrome._CRX_mail", null, Chrome.Target));
        Assert.Equal(["Calculator"], Of(Calculator.Aumid, null, @"C:\Windows\System32\ApplicationFrameHost.exe"));
    }

    [Fact]
    public void An_id_that_is_no_apps_in_start_is_left_for_the_process_and_the_program()
    {
        Assert.Equal(["Paint Classic"], Of("Some.Other.Id", null, @"c:\windows\system32\MSPAINT.EXE"));
        Assert.Equal(["Calculator"], Of(null, Calculator.Aumid, @"C:\Program Files\WindowsApps\Calculator.exe"));
    }

    [Fact]
    public void A_program_two_entries_start_is_the_ones_without_arguments()
    {
        Assert.Equal(["Chrome"], Of(null, null, Chrome.Target));
        Assert.Equal(["Tools Prompt"], Of(null, null, Prompt.Target));
    }

    [Fact]
    public void A_window_of_explorer_exe_is_file_explorers_unless_it_says_otherwise()
    {
        Assert.Equal(["File Explorer"], Of(null, null, @"C:\Windows\explorer.exe"));
        Assert.Equal(["Control Panel"], Of(ControlPanel.Aumid, null, @"C:\Windows\explorer.exe"));
    }

    [Theory]
    [InlineData(new[] { 1, 2, 3 }, new int[0], 1)]
    [InlineData(new[] { 1, 2, 3 }, new[] { 3 }, 1)]
    // Minimised, a window goes behind every other: the last was minimised last.
    [InlineData(new[] { 1, 2 }, new[] { 1, 2 }, 2)]
    [InlineData(new int[0], new int[0], 0)]
    public void The_window_used_last_is_the_first_that_is_not_minimised_or_the_one_minimised_last(int[] windows, int[] minimised, int used) =>
        Assert.Equal(used, AppWindowRules.UsedLast(windows.Select(window => (nint)window).ToArray(), window => minimised.Contains((int)window)));

    [Fact]
    public void A_window_of_which_nothing_is_known_is_no_apps()
    {
        Assert.Empty(Of(null, null, null));
        Assert.Empty(Of(null, null, @"C:\Windows\System32\mmc.exe"));
        Assert.False(AppWindowRules.IsOf("not in Start", new WindowOwner(null, null, null), Entries));
    }
}
