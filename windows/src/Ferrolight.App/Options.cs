using Microsoft.UI.Xaml;

namespace Ferrolight.App;

/// <summary>
/// What the app was started to do: run normally, check itself and write a
/// report (<c>--self-check report.txt</c>), or render each screen state to a
/// picture (<c>--snapshots folder</c>), in one theme (<c>--theme light|dark</c>).
/// </summary>
internal sealed record Options(string? SelfCheckReport, string? SnapshotsFolder, ApplicationTheme? Theme)
{
    public static Options Parse(IReadOnlyList<string> args)
    {
        string? report = null, folder = null;
        ApplicationTheme? theme = null;
        // The first argument is the program itself.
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
                    theme = value == "dark" ? ApplicationTheme.Dark : ApplicationTheme.Light;
                    i++;
                    break;
            }
        }
        return new Options(report, folder, theme);
    }
}
