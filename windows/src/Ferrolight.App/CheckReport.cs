using System.Diagnostics.CodeAnalysis;

namespace Ferrolight.App;

/// <summary>
/// The report of a self-check or snapshot run, a line for each check, "ok" or
/// "FAIL": the app has no console, so CI reads it from a file, and the run's
/// exit code says whether every check passed.
/// </summary>
internal sealed class CheckReport(string path)
{
    private readonly List<string> _lines = [];

    /// <summary>Whether every check so far passed.</summary>
    public bool Passed { get; private set; } = true;

    /// <summary>Records <paramref name="what"/> as passed or failed by <paramref name="condition"/>, and returns it.</summary>
    public bool Check(bool condition, string what)
    {
        _lines.Add((condition ? "ok    " : "FAIL  ") + what);
        Passed &= condition;
        return condition;
    }

    /// <summary>Records <paramref name="what"/> as failed.</summary>
    public void Fail(string what) => Check(false, what);

    /// <summary>Records something worth knowing that is not a check.</summary>
    public void Note(string what) => _lines.Add("note  " + what);

    /// <summary>Writes the report, closing with whether all passed, and ends the app: 0 when all passed, 1 when not.</summary>
    [DoesNotReturn]
    public void WriteAndExit()
    {
        _lines.Add(Passed ? "All checks passed." : "Some checks failed.");
        File.WriteAllLines(path, _lines);
        Environment.Exit(Passed ? 0 : 1);
    }
}
