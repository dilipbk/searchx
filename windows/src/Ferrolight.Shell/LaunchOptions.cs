namespace Ferrolight.Shell;

/// <summary>A theme the panel can be rendered in, whatever Windows uses.</summary>
public enum PanelTheme
{
    Light,
    Dark,

    /// <summary>A contrast theme, which only Windows can turn on: CI turns one on before it asks for these pictures.</summary>
    Contrast,
}

/// <summary>How a theme is written on the command line and in the pictures' file names.</summary>
public static class PanelThemes
{
    public static string FileName(this PanelTheme theme) => theme switch
    {
        PanelTheme.Dark => "dark",
        PanelTheme.Contrast => "contrast",
        _ => "light",
    };
}

/// <summary>
/// What the app was started to do: run normally, check itself and write a
/// report (<c>--self-check report.txt</c>), or render each screen state to a
/// picture (<c>--snapshots folder</c>), in one theme (<c>--theme light|dark|contrast</c>),
/// or measure its speed, memory and idle numbers (<c>--measure</c>, followed by
/// <see cref="MeasureOptions"/>' own arguments, as scripts/measure-windows.ps1 runs it).
/// </summary>
public sealed record LaunchOptions(string? SelfCheckReport, string? SnapshotsFolder, PanelTheme? Theme)
{
    /// <summary>Whether the app was started for CI, to check itself or render pictures, rather than for a person.</summary>
    public bool ChecksOrRenders => SelfCheckReport is not null || SnapshotsFolder is not null || Measure is not null || MeasureProblem is not null;

    /// <summary>What <c>--measure</c> was asked to do; null when the app was not started to measure.</summary>
    public MeasureOptions? Measure { get; init; }

    /// <summary>Why the arguments after <c>--measure</c> could not be used; null when they could, or there was none.</summary>
    public string? MeasureProblem { get; init; }

    /// <summary>Reads <paramref name="args"/>, the command line whose first argument is the program itself.</summary>
    public static LaunchOptions Parse(IReadOnlyList<string> args)
    {
        string? report = null, folder = null;
        PanelTheme? theme = null;
        for (var i = 1; i < args.Count; i++)
        {
            if (args[i] == "--measure")
            {
                // Everything after it is the measurement's own, as on the Mac.
                try
                {
                    return new LaunchOptions(report, folder, theme) { Measure = MeasureOptions.Parse([.. args.Skip(i + 1)]) };
                }
                catch (MeasureOptionsException problem)
                {
                    return new LaunchOptions(report, folder, theme) { MeasureProblem = problem.Message };
                }
            }
            var value = i + 1 < args.Count ? args[i + 1] : null;
            switch (args[i])
            {
                case "--self-check" when value is not null:
                    report = value;
                    i++;
                    break;
                case "--snapshots" when value is not null:
                    folder = value;
                    i++;
                    break;
                case "--theme" when value is "light" or "dark" or "contrast":
                    theme = value switch { "dark" => PanelTheme.Dark, "contrast" => PanelTheme.Contrast, _ => PanelTheme.Light };
                    i++;
                    break;
            }
        }
        return new LaunchOptions(report, folder, theme);
    }
}
