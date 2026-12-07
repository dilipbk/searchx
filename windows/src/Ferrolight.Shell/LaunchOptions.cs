namespace Ferrolight.Shell;

/// <summary>A theme the panel can be rendered in, whatever Windows uses.</summary>
public enum PanelTheme
{
    Light,
    Dark,
}

/// <summary>
/// What the app was started to do: run normally, check itself and write a
/// report (<c>--self-check report.txt</c>), or render each screen state to a
/// picture (<c>--snapshots folder</c>), in one theme (<c>--theme light|dark</c>).
/// </summary>
public sealed record LaunchOptions(string? SelfCheckReport, string? SnapshotsFolder, PanelTheme? Theme)
{
    /// <summary>Whether the app was started for CI, to check itself or render pictures, rather than for a person.</summary>
    public bool ChecksOrRenders => SelfCheckReport is not null || SnapshotsFolder is not null;

    /// <summary>Reads <paramref name="args"/>, the command line whose first argument is the program itself.</summary>
    public static LaunchOptions Parse(IReadOnlyList<string> args)
    {
        string? report = null, folder = null;
        PanelTheme? theme = null;
        for (var i = 1; i < args.Count; i++)
        {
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
                case "--theme" when value is "light" or "dark":
                    theme = value == "dark" ? PanelTheme.Dark : PanelTheme.Light;
                    i++;
                    break;
            }
        }
        return new LaunchOptions(report, folder, theme);
    }
}
