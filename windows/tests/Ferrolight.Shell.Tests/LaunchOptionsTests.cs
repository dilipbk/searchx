using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>What the app was started to do, read from its command line, whose first argument is the program itself.</summary>
public class LaunchOptionsTests
{
    [Fact]
    public void With_no_arguments_the_app_runs_normally()
    {
        var options = LaunchOptions.Parse([@"C:\Ferrolight\Ferrolight.exe"]);
        Assert.Equal(new LaunchOptions(null, null, null), options);
        Assert.False(options.ChecksOrRenders);
    }

    [Fact]
    public void The_self_check_writes_its_report_where_it_is_told()
    {
        var options = LaunchOptions.Parse(["Ferrolight.exe", "--self-check", "report.txt"]);
        Assert.Equal("report.txt", options.SelfCheckReport);
        Assert.True(options.ChecksOrRenders);
    }

    [Fact]
    public void The_snapshots_go_to_a_folder_in_one_theme()
    {
        var options = LaunchOptions.Parse(["Ferrolight.exe", "--snapshots", "pictures", "--theme", "dark"]);
        Assert.Equal("pictures", options.SnapshotsFolder);
        Assert.Equal(PanelTheme.Dark, options.Theme);
        Assert.Equal(PanelTheme.Light, LaunchOptions.Parse(["Ferrolight.exe", "--theme", "light"]).Theme);
        // Pictured under a contrast theme that CI turns on in Windows: the system's colours, not Heat (ADR 0010).
        Assert.Equal(PanelTheme.Contrast, LaunchOptions.Parse(["Ferrolight.exe", "--theme", "contrast"]).Theme);
        Assert.Equal("contrast", PanelTheme.Contrast.FileName());
        Assert.Equal("dark", PanelTheme.Dark.FileName());
        Assert.Equal("light", PanelTheme.Light.FileName());
    }

    [Fact]
    public void An_unknown_theme_or_an_option_missing_its_value_is_ignored()
    {
        Assert.Null(LaunchOptions.Parse(["Ferrolight.exe", "--theme", "blue"]).Theme);
        Assert.Null(LaunchOptions.Parse(["Ferrolight.exe", "--self-check"]).SelfCheckReport);
        Assert.Null(LaunchOptions.Parse(["Ferrolight.exe", "--snapshots"]).SnapshotsFolder);
    }

    [Fact]
    public void The_program_itself_is_never_read_as_an_option()
    {
        Assert.Null(LaunchOptions.Parse(["--self-check", "report.txt"]).SelfCheckReport);
    }
}
