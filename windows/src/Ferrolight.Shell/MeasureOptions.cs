using System.Globalization;

namespace Ferrolight.Shell;

/// <summary>Why the arguments after <c>--measure</c> could not be used; its message says so in the Mac's words.</summary>
public sealed class MeasureOptionsException(string message) : Exception(message);

/// <summary>
/// What <c>Ferrolight.exe --measure</c> was asked to do, as the Mac's
/// MeasureOptions. Everything it writes is inside <see cref="Workspace"/>,
/// which scripts/measure-windows.ps1 makes under the temporary folder and
/// removes afterwards; it never reads or writes the person's own data folder.
/// </summary>
public sealed record MeasureOptions
{
    /// <summary>The folder holding the tree indexed (<see cref="Tree"/>) and the data folder (<see cref="Data"/>).</summary>
    public required string Workspace { get; init; }

    /// <summary>How many files the tree has.</summary>
    public int Files { get; init; } = 500_000;

    /// <summary>How many times the panel is shown, each time with a Query typed into it.</summary>
    public int Runs { get; init; } = 30;

    /// <summary>How long each idle reading lasts.</summary>
    public int IdleSeconds { get; init; } = 180;

    /// <summary>Files of <c>measure: key=value</c> lines to put in the report with the app's own.</summary>
    public IReadOnlyList<string> Includes { get; init; } = [];

    /// <summary>Where the Markdown report is written; null prints it only.</summary>
    public string? Report { get; init; }

    /// <summary>Whether only to write the tree, in a process of its own so that writing it leaves nothing in the measured app's memory.</summary>
    public bool WritesTreeOnly { get; init; }

    /// <summary>The folder tree indexed.</summary>
    public string Tree => Path.Combine(Workspace, "home");

    /// <summary>The data folder, holding the settings file and the saved index.</summary>
    public string Data => Path.Combine(Workspace, "data");

    /// <summary>Reads the arguments that follow <c>--measure</c>.</summary>
    /// <exception cref="MeasureOptionsException">They cannot be used.</exception>
    public static MeasureOptions Parse(IReadOnlyList<string> arguments)
    {
        string? workspace = null, report = null;
        int files = 500_000, runs = 30, idle = 180;
        var includes = new List<string>();
        var treeOnly = false;
        var at = 0;

        string Value(string option) =>
            at < arguments.Count ? arguments[at++] : throw new MeasureOptionsException($"{option} needs a value");

        int Number(string option)
        {
            var text = Value(option);
            return int.TryParse(text, NumberStyles.None, CultureInfo.InvariantCulture, out var number) && number > 0
                ? number
                : throw new MeasureOptionsException($"{option} needs a whole number above 0, not {text}");
        }

        while (at < arguments.Count)
        {
            var option = arguments[at++];
            switch (option)
            {
                case "--workspace": workspace = Value(option); break;
                case "--files": files = Number(option); break;
                case "--runs": runs = Number(option); break;
                case "--idle": idle = Number(option); break;
                case "--include": includes.Add(Value(option)); break;
                case "--report": report = Value(option); break;
                case "--write-tree": treeOnly = true; break;
                default: throw new MeasureOptionsException($"unknown option {option}");
            }
        }
        if (string.IsNullOrEmpty(workspace))
        {
            throw new MeasureOptionsException("--workspace FOLDER is needed");
        }
        return new MeasureOptions
        {
            Workspace = workspace,
            Files = files,
            Runs = runs,
            IdleSeconds = idle,
            Includes = includes,
            Report = report,
            WritesTreeOnly = treeOnly,
        };
    }
}
