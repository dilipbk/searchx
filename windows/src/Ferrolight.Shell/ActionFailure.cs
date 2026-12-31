namespace Ferrolight.Shell;

/// <summary>
/// What could not be done with a Result, in two lines on the row that failed
/// (rulebook, E8 and W5): <paramref name="What"/> in place of its name
/// ("Couldn't open Taxes.pdf") and <paramref name="Why"/>, or what to do, under it.
/// </summary>
public sealed record ActionFailure(string What, string Why)
{
    /// <summary><paramref name="what"/> failed, as the file, folder or program is no longer where it was.</summary>
    public static ActionFailure Gone(string what) => new(what, "It was moved or deleted");

    /// <summary><paramref name="what"/> failed, as no app on this PC opens addresses like <paramref name="address"/>; only its scheme is said, as the rest can hold what was typed.</summary>
    public static ActionFailure NoApp(string what, string address) =>
        new(what, $"No app on this PC opens {address[..(address.IndexOf(':') + 1)]} addresses");

    /// <summary><paramref name="text"/> could not be put on the clipboard.</summary>
    public static ActionFailure NotCopied(string text) => new($"Couldn't copy {text}", "The clipboard did not take it. Try again");

    /// <summary>Windows did not perform <paramref name="command"/>.</summary>
    public static ActionFailure Of(SystemCommand command)
    {
        var (what, instead) = command switch
        {
            SystemCommand.Lock => ("lock this PC", "it from Start"),
            SystemCommand.Sleep => ("put this PC to sleep", "it from Start"),
            SystemCommand.Restart => ("restart this PC", "it from Start"),
            SystemCommand.ShutDown => ("shut down this PC", "it from Start"),
            SystemCommand.EmptyRecycleBin => ("empty the Recycle Bin", "it from File Explorer"),
            _ => ("toggle dark mode", "Settings, Personalization, Colors"),
        };
        return new($"Couldn't {what}", $"Windows could not do it. Try {instead}");
    }
}
