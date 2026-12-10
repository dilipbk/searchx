using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// What <c>Ferrolight.exe --measure</c> was asked to do, as the Mac's
/// MeasureOptionsTests check it. The run itself is checked by CI running
/// scripts/measure-windows.ps1 -Quick.
/// </summary>
public class MeasureOptionsTests
{
    [Fact]
    public void Defaults_to_the_full_measurement()
    {
        var options = MeasureOptions.Parse(["--workspace", "w"]);
        Assert.Equal("w", options.Workspace);
        Assert.Equal(500_000, options.Files);
        Assert.Equal(30, options.Runs);
        Assert.Equal(180, options.IdleSeconds);
        Assert.False(options.WritesTreeOnly);
        Assert.Empty(options.Includes);
        Assert.Null(options.Report);
    }

    [Fact]
    public void Reads_every_option()
    {
        var options = MeasureOptions.Parse([
            "--workspace", "w", "--files", "20000", "--runs", "5", "--idle", "10",
            "--include", "a.txt", "--include", "b.txt", "--report", "r.md", "--write-tree",
        ]);
        Assert.Equal(20_000, options.Files);
        Assert.Equal(5, options.Runs);
        Assert.Equal(10, options.IdleSeconds);
        Assert.Equal(["a.txt", "b.txt"], options.Includes);
        Assert.Equal("r.md", options.Report);
        Assert.True(options.WritesTreeOnly);
    }

    [Fact]
    public void The_tree_and_the_data_are_inside_the_workspace()
    {
        var options = MeasureOptions.Parse(["--workspace", "w"]);
        Assert.Equal(Path.Combine("w", "home"), options.Tree);
        Assert.Equal(Path.Combine("w", "data"), options.Data);
    }

    [Fact]
    public void Needs_a_workspace()
    {
        var problem = Assert.Throws<MeasureOptionsException>(() => MeasureOptions.Parse(["--files", "10"]));
        Assert.Equal("--workspace FOLDER is needed", problem.Message);
    }

    [Fact]
    public void Refuses_a_number_that_is_not_one()
    {
        Assert.Equal("--files needs a whole number above 0, not many",
            Assert.Throws<MeasureOptionsException>(() => MeasureOptions.Parse(["--workspace", "w", "--files", "many"])).Message);
        Assert.Equal("--runs needs a whole number above 0, not 0",
            Assert.Throws<MeasureOptionsException>(() => MeasureOptions.Parse(["--workspace", "w", "--runs", "0"])).Message);
    }

    [Fact]
    public void Refuses_an_option_it_does_not_know()
    {
        Assert.Equal("unknown option --fast",
            Assert.Throws<MeasureOptionsException>(() => MeasureOptions.Parse(["--workspace", "w", "--fast"])).Message);
    }

    [Fact]
    public void Refuses_an_option_without_its_value()
    {
        Assert.Equal("--runs needs a value",
            Assert.Throws<MeasureOptionsException>(() => MeasureOptions.Parse(["--workspace", "w", "--runs"])).Message);
    }

    [Fact]
    public void The_app_measures_with_what_follows_measure()
    {
        var options = LaunchOptions.Parse(["Ferrolight.exe", "--measure", "--workspace", "w", "--runs", "3"]);
        Assert.Equal(3, options.Measure?.Runs);
        Assert.Null(options.MeasureProblem);
        Assert.True(options.ChecksOrRenders);
        Assert.Null(LaunchOptions.Parse(["Ferrolight.exe"]).Measure);
    }

    [Fact]
    public void A_measure_it_cannot_use_says_why_rather_than_starting_as_normal()
    {
        var options = LaunchOptions.Parse(["Ferrolight.exe", "--measure", "--runs", "3"]);
        Assert.Null(options.Measure);
        Assert.Equal("--workspace FOLDER is needed", options.MeasureProblem);
        Assert.True(options.ChecksOrRenders);
    }
}
