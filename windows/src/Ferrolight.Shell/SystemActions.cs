using System.Globalization;
using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>
/// What the panel has Windows, or the rest of Ferrolight, do with a Result besides
/// opening it, and what it knows of Windows to offer it: each a delegate, so the app hands in Windows'
/// own calls, the tests hand in recorders, and the self-check swaps in a
/// recorder for what would lock, sleep or end the session, or ask for
/// administrator rights. Each defaults to doing nothing.
/// </summary>
public sealed class SystemActions
{
    /// <summary>Performs a Command chosen, once the panel is hidden.</summary>
    public Action<SystemCommand> Run { get; set; } = _ => { };

    /// <summary>Shows the file, folder or program at a path selected in File Explorer.</summary>
    public Action<string> Reveal { get; set; } = _ => { };

    /// <summary>The apps Windows offers to open the file or folder at a path with, in any order.</summary>
    public Func<string, IReadOnlyList<OpenWithApp>> AppsToOpen { get; set; } = _ => [];

    /// <summary>Opens the file or folder at a path with an app Open with listed.</summary>
    public Action<string, OpenWithApp> OpenWith { get; set; } = (_, _) => { };

    /// <summary>Runs a program as administrator, which Windows asks the person to allow.</summary>
    public Action<ElevatedLaunch> RunAsAdministrator { get; set; } = _ => { };

    /// <summary>Shows the Quicklink saved with an address in Settings, to change it, once the panel is hidden.</summary>
    public Action<string> EditQuicklink { get; set; } = _ => { };

    /// <summary>Shows the Snippet of a name in Settings, to change it, once the panel is hidden; true to have the keyboard in its Keyword.</summary>
    public Action<string, bool> EditSnippet { get; set; } = (_, _) => { };

    /// <summary>Starts a Snippet in Settings with a text, copied before, once the panel is hidden.</summary>
    public Action<string> SaveAsSnippet { get; set; } = _ => { };

    /// <summary>
    /// Pastes a Snippet's text, filled in, into the app that was in front, once the panel
    /// is hidden; false if it could not even be put on the clipboard.
    /// </summary>
    public Func<string, bool> PasteSnippet { get; set; } = _ => false;

    /// <summary>The text on the clipboard; null when it holds none.</summary>
    public Func<string?> ClipboardText { get; set; } = () => null;

    /// <summary>The time now where the person is, which a Snippet's date and time are filled in from.</summary>
    public Func<DateTimeOffset> Now { get; set; } = () => DateTimeOffset.Now;

    /// <summary>How Windows writes dates and times for the person.</summary>
    public Func<CultureInfo> Culture { get; set; } = () => CultureInfo.CurrentCulture;

    /// <summary>Shows an Item in Settings, to give it a Keyword or a hotkey, once the panel is hidden.</summary>
    public Action<Result> SetKeys { get; set; } = _ => { };

    /// <summary>What an app's hotkey does with the window of the app whose AppUserModelID is given, and says which it did.</summary>
    public Func<string, AppSwitch> SwitchTo { get; set; } = _ => AppSwitch.NoWindow;

    /// <summary>Gives the core the open windows there are now (ADR 0022).</summary>
    public Action ReadWindows { get; set; } = () => { };

    /// <summary>Brings an open window to the front, from the taskbar or another desktop; says why if it could not.</summary>
    public Func<Result, ActionFailure?> BringForward { get; set; } = window => ActionFailure.WindowGone(window.Name);

    /// <summary>
    /// Asks the app of the open window of a handle to close it, and calls back once it has, or
    /// with false once it is still open after a moment. The core has the windows anew by then.
    /// </summary>
    public Action<ulong, Action<bool>> CloseWindow { get; set; } = (_, _) => { };

    /// <summary>Minimizes the open window of a handle, and calls back once the core has the windows anew.</summary>
    public Action<ulong, Action> MinimizeWindow { get; set; } = (_, _) => { };

    /// <summary>Start's entry for the app whose AppUserModelID is given; null when not known.</summary>
    public Func<string, ShellApp?> AppFor { get; set; } = _ => null;

    /// <summary>The command Windows registers to run a PowerShell script ("Run with PowerShell"), "%1" for its path; null when there is none.</summary>
    public string? PowerShellCommand { get; set; }
}

/// <summary>What an app's hotkey did with its windows (ADR 0020).</summary>
public enum AppSwitch
{
    /// <summary>None was found, or Windows let none be brought to the front: the app is opened, as Enter does.</summary>
    NoWindow,
    /// <summary>The one used last was brought to the front.</summary>
    BroughtToFront,
    /// <summary>The one in front was minimised.</summary>
    Minimised,
}

/// <summary>
/// The list Ctrl+K shows in place of the Results: what can be done with one
/// Result, or, once Open with is chosen, the apps that can open it, as the
/// Mac's ActionList.
/// </summary>
/// <param name="Result">The Result it is about.</param>
/// <param name="Actions">What can be done with it, what Enter does first.</param>
/// <param name="Apps">The apps Open with lists, the default first; empty unless <paramref name="Actions"/> has Open with.</param>
/// <param name="IsOpenWith">Whether it lists <paramref name="Apps"/> instead of <paramref name="Actions"/>.</param>
/// <param name="SelectedIndex">The position of the selected entry among those listed.</param>
public sealed record ActionList(Result Result, IReadOnlyList<ResultAction> Actions, IReadOnlyList<OpenWithApp> Apps, bool IsOpenWith = false, int SelectedIndex = 0)
{
    /// <summary>How many entries it lists.</summary>
    public int Count => IsOpenWith ? Apps.Count : Actions.Count;
}

/// <summary>Ctrl+1 to Ctrl+9: which Result each opens, and the label each of the first nine rows shows while Ctrl alone is held.</summary>
public static class RowShortcuts
{
    /// <summary>The most rows that have a shortcut.</summary>
    public const int Count = 9;

    /// <summary>
    /// The position among <paramref name="resultCount"/> Results of row
    /// <paramref name="number"/>, counted from 1 among the rows listed: an answer
    /// drawn in the search field (<paramref name="firstIsInField"/>) has no row.
    /// Null when there is no such row or it has no shortcut.
    /// </summary>
    public static int? ResultIndex(int number, int resultCount, bool firstIsInField)
    {
        if (number is < 1 or > Count)
        {
            return null;
        }
        var index = number - 1 + (firstIsInField ? 1 : 0);
        return index < resultCount ? index : null;
    }

    /// <summary>The shortcut of the row at <paramref name="position"/> among the rows listed, from 0: "Ctrl+1" to "Ctrl+9", null after them.</summary>
    public static string? Label(int position) => position is >= 0 and < Count ? $"Ctrl+{position + 1}" : null;
}
