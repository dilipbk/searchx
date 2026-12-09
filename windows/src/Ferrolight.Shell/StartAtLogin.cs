namespace Ferrolight.Shell;

/// <summary>What is done with Ferrolight's value under the per-user Run key.</summary>
public enum StartAtLoginStep
{
    /// <summary>It is already as wanted.</summary>
    None,
    /// <summary>Written, or written again to the program's path now, as after the folder was moved or unzipped again.</summary>
    Write,
    /// <summary>Taken away.</summary>
    Remove,
}

/// <summary>
/// Start at login (general.start_at_login), through the per-user Run key
/// (ADR 0007): its value, named Ferrolight, is the program's path, quoted.
/// </summary>
public static class StartAtLogin
{
    /// <summary>The value's name under HKCU\Software\Microsoft\Windows\CurrentVersion\Run.</summary>
    public const string ValueName = "Ferrolight";

    /// <summary>The value for the program at <paramref name="exePath"/>.</summary>
    public static string Command(string exePath) => $"\"{exePath}\"";

    /// <summary>
    /// What to do, with start at login <paramref name="wanted"/> or not, when the
    /// value is <paramref name="current"/> (null when there is none) and the
    /// program runs from <paramref name="exePath"/>. Paths are compared ignoring
    /// case, as Windows compares them.
    /// </summary>
    public static StartAtLoginStep Step(bool wanted, string? current, string exePath) =>
        wanted
            ? string.Equals(current?.Trim(), Command(exePath), StringComparison.OrdinalIgnoreCase) ? StartAtLoginStep.None : StartAtLoginStep.Write
            : current is null ? StartAtLoginStep.None : StartAtLoginStep.Remove;
}
