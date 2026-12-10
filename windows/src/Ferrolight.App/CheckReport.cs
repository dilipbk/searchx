using System.Diagnostics.CodeAnalysis;

namespace Ferrolight.App;

/// <summary>
/// The report of a self-check or snapshot run, a line for each check, "ok" or
/// "FAIL": the app has no console, so CI reads it from a file, and the run's
/// exit code says whether every check passed. Each line is written as it is
/// recorded, so a run that hangs and is stopped still says how far it got.
/// </summary>
internal sealed class CheckReport
{
    private readonly string _path;
    private readonly Lock _writing = new();

    public CheckReport(string path)
    {
        _path = path;
        Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(path))!);
        File.WriteAllText(path, "");
    }

    /// <summary>Whether every check so far passed.</summary>
    public bool Passed { get; private set; } = true;

    /// <summary>Records <paramref name="what"/> as passed or failed by <paramref name="condition"/>, and returns it.</summary>
    public bool Check(bool condition, string what)
    {
        Write((condition ? "ok    " : "FAIL  ") + what);
        Passed &= condition;
        if (!condition)
        {
            Failed?.Invoke();
        }
        return condition;
    }

    /// <summary>Raised after a failed check is written, so what led to it can be noted under it.</summary>
    public event Action? Failed;

    /// <summary>Records <paramref name="what"/> as failed.</summary>
    public void Fail(string what) => Check(false, what);

    /// <summary>Records something worth knowing that is not a check.</summary>
    public void Note(string what) => Write("note  " + what);

    private void Write(string line)
    {
        lock (_writing)
        {
            File.AppendAllText(_path, line + Environment.NewLine);
        }
    }

    /// <summary>Writes the report, closing with whether all passed, and ends the app: 0 when all passed, 1 when not.</summary>
    [DoesNotReturn]
    public void WriteAndExit()
    {
        Write(Passed ? "All checks passed." : "Some checks failed.");
        Environment.Exit(Passed ? 0 : 1);
    }
}
