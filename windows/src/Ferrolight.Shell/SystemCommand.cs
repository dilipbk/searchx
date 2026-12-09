using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>
/// A Command Ferrolight performs on this PC when it is chosen, as the Mac's
/// SystemCommand. The app hands each to the core as an Item
/// (<see cref="SystemCommands.Items"/>), and the core finds, ranks and learns
/// about it like an app; the locator it hands back says which one it is.
/// </summary>
public enum SystemCommand
{
    Lock,
    Sleep,
    Restart,
    ShutDown,
    EmptyRecycleBin,
    ToggleDarkMode,
}

/// <summary>What a Command that asks before it runs shows in its row while asking: the question in place of its name, and what Enter and Esc do now under it.</summary>
public sealed record CommandConfirmation(string Question, string Hint);

/// <summary>The Commands' names, locators and whether they ask first.</summary>
public static class SystemCommands
{
    private static readonly SystemCommand[] All = Enum.GetValues<SystemCommand>();

    /// <summary>The Commands as Items for the core, named in Windows' sentence case.</summary>
    public static IReadOnlyList<Item> Items { get; } = All.Select(command => new Item(command.Name(), command.Locator())).ToArray();

    /// <summary>The name a Query is matched against.</summary>
    public static string Name(this SystemCommand command) => command switch
    {
        SystemCommand.Lock => "Lock",
        SystemCommand.Sleep => "Sleep",
        SystemCommand.Restart => "Restart",
        SystemCommand.ShutDown => "Shut down",
        SystemCommand.EmptyRecycleBin => "Empty Recycle Bin",
        SystemCommand.ToggleDarkMode => "Toggle dark mode",
        _ => throw new ArgumentOutOfRangeException(nameof(command)),
    };

    /// <summary>What the core knows it by. What is learned is never shared with the Mac, so these are Windows' own.</summary>
    public static string Locator(this SystemCommand command) => command switch
    {
        SystemCommand.Lock => "lock",
        SystemCommand.Sleep => "sleep",
        SystemCommand.Restart => "restart",
        SystemCommand.ShutDown => "shut-down",
        SystemCommand.EmptyRecycleBin => "empty-recycle-bin",
        SystemCommand.ToggleDarkMode => "toggle-dark-mode",
        _ => throw new ArgumentOutOfRangeException(nameof(command)),
    };

    /// <summary>The Command a Result the core gave points at; null for any other Result.</summary>
    public static SystemCommand? From(Result result)
    {
        if (result.Kind != Kind.Command)
        {
            return null;
        }
        foreach (var command in All)
        {
            if (command.Locator() == result.Locator)
            {
                return command;
            }
        }
        return null;
    }

    /// <summary>
    /// How a Command asks before it runs: Restart, Shut down and Empty Recycle
    /// Bin cannot be undone, so Enter asks first and runs them only when pressed
    /// again. Null for the others, which run at once.
    /// </summary>
    public static CommandConfirmation? Confirmation(this SystemCommand command) => command switch
    {
        SystemCommand.Restart => new("Restart now?", "Press Enter again to restart, Esc to cancel"),
        SystemCommand.ShutDown => new("Shut down now?", "Press Enter again to shut down, Esc to cancel"),
        SystemCommand.EmptyRecycleBin => new("Empty the Recycle Bin?", "Press Enter again to empty it, Esc to cancel"),
        _ => null,
    };
}

/// <summary>Toggle dark mode: both the apps' and Windows' own theme become the opposite of what apps use now, so a mixed setting ends all dark or all light.</summary>
public static class DarkMode
{
    /// <summary>Whether apps and Windows should use the light theme next, when apps use it now (<paramref name="appsLight"/>) or not.</summary>
    public static bool NextLight(bool appsLight) => !appsLight;
}
