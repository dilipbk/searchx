using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>
/// Something that can be done with a Result, as Ctrl+K lists it: what Enter
/// does, and the secondary actions besides it, as the Mac's ResultAction. Which
/// of them a Result has follows from its Kind, and for an app from what Start
/// says it starts; the Results themselves, and their order, are the core's (ADR 0004).
/// </summary>
public enum ResultAction
{
    /// <summary>What Enter does: open, run, copy, paste or search.</summary>
    Choose,
    /// <summary>Shows a file, a folder or a desktop app's program selected in File Explorer.</summary>
    RevealInExplorer,
    /// <summary>Copies a file's or folder's full path, a desktop app's program's, or the address a Quicklink opens, with the words typed for it.</summary>
    CopyPath,
    /// <summary>Copies a Snippet's text, filled in as Enter pastes it.</summary>
    CopyText,
    /// <summary>Copies the Result's name.</summary>
    CopyName,
    /// <summary>Lists the apps Windows offers to open a file with, to open it with one.</summary>
    OpenWith,
    /// <summary>Runs a program, script, console or Control Panel item, or a desktop app, as administrator.</summary>
    RunAsAdministrator,
    /// <summary>Pastes a clipboard entry of formatted text with its formatting.</summary>
    PasteWithFormatting,
    /// <summary>Copies a copied colour written as "#F5A524".</summary>
    CopyAsHex,
    /// <summary>Copies a copied colour written as "rgb(245 165 36)".</summary>
    CopyAsRgb,
    /// <summary>Copies a copied colour written as "hsl(37 91% 55%)".</summary>
    CopyAsHsl,
    /// <summary>Copies a copied colour written as "oklch(78.2% 0.158 72.3)".</summary>
    CopyAsOklch,
    /// <summary>Pins a clipboard entry, or unpins it.</summary>
    TogglePin,
    /// <summary>Deletes a clipboard entry.</summary>
    Delete,
    /// <summary>Shows the Preview beside the Results, or hides it (Alt+P).</summary>
    TogglePreview,
    /// <summary>Starts a Snippet in Settings with a clipboard entry's text.</summary>
    SaveAsSnippet,
    /// <summary>Shows a Quicklink or a Snippet in Settings, to change it.</summary>
    EditInSettings,
    /// <summary>Shows an Item in Settings, to give it a Keyword or a hotkey (ADR 0020).</summary>
    SetKeys,
    /// <summary>Asks the app of an open window to close it (ADR 0022).</summary>
    CloseWindow,
    /// <summary>Minimizes an open window.</summary>
    MinimizeWindow,
}

/// <summary>Which actions a Result has, how each is worded and its keys.</summary>
public static class ResultActions
{
    /// <summary>
    /// What can be done with <paramref name="result"/>, what Enter does first.
    /// An app also lists copying its name; a desktop app, whose Start entry
    /// <paramref name="app"/> starts a program, also revealing it, copying its
    /// path and running it as administrator. A file or folder lists revealing,
    /// copying its path or name and opening it with another app, and a file that
    /// can run as administrator (see <see cref="RunAsAdministrator"/>) that too;
    /// <paramref name="powerShellCommand"/> is what Windows registers to run a
    /// PowerShell script. A clipboard entry lists pasting formatted text with
    /// its formatting, copying a colour each way it is written, pinning,
    /// deleting and saving its text as a Snippet. A Snippet lists copying its text
    /// and editing it. An app, file, folder, clipboard entry or Snippet lists showing
    /// or hiding the Preview last. A Quicklink lists editing it, and copying its address
    /// unless that waits for words. Every Item but a clipboard entry can be given
    /// a Keyword or a hotkey. An open window lists closing and minimizing it. Every other Result lists only what Enter does,
    /// and a notice that cannot be chosen lists nothing.
    /// </summary>
    public static IReadOnlyList<ResultAction> For(Result result, ShellApp? app, string? powerShellCommand)
    {
        if (!result.IsChoosable)
        {
            return [];
        }
        var actions = new List<ResultAction> { ResultAction.Choose };
        switch (result.Kind)
        {
            case Kind.App:
                if (RunAsAdministrator.ProgramOf(result, app) is not null)
                {
                    actions.AddRange([ResultAction.RevealInExplorer, ResultAction.CopyPath, ResultAction.CopyName, ResultAction.RunAsAdministrator]);
                }
                else
                {
                    actions.Add(ResultAction.CopyName);
                }
                actions.AddRange([ResultAction.SetKeys, ResultAction.TogglePreview]);
                break;
            case Kind.File or Kind.Folder:
                actions.AddRange([ResultAction.RevealInExplorer, ResultAction.CopyPath, ResultAction.CopyName, ResultAction.OpenWith]);
                if (RunAsAdministrator.Launch(result, app, powerShellCommand) is not null)
                {
                    actions.Add(ResultAction.RunAsAdministrator);
                }
                actions.AddRange([ResultAction.SetKeys, ResultAction.TogglePreview]);
                break;
            case Kind.Clipboard when result.Entry is { } entry:
                if (entry.Content == ContentKind.RichText)
                {
                    actions.Add(ResultAction.PasteWithFormatting);
                }
                if (entry.Type == EntryType.Colour)
                {
                    actions.AddRange([ResultAction.CopyAsHex, ResultAction.CopyAsRgb, ResultAction.CopyAsHsl, ResultAction.CopyAsOklch]);
                }
                actions.AddRange([ResultAction.TogglePin, ResultAction.Delete]);
                if (entry.Content is ContentKind.Text or ContentKind.RichText)
                {
                    actions.Add(ResultAction.SaveAsSnippet);
                }
                actions.Add(ResultAction.TogglePreview);
                break;
            case Kind.Quicklink:
                if (result.Fill.Length == 0)
                {
                    actions.Add(ResultAction.CopyPath);
                }
                actions.AddRange([ResultAction.SetKeys, ResultAction.EditInSettings]);
                break;
            case Kind.Snippet:
                actions.AddRange([ResultAction.CopyText, ResultAction.SetKeys, ResultAction.EditInSettings, ResultAction.TogglePreview]);
                break;
            case Kind.Settings or Kind.Command:
                actions.Add(ResultAction.SetKeys);
                break;
            case Kind.Window:
                actions.AddRange([ResultAction.CloseWindow, ResultAction.MinimizeWindow]);
                break;
        }
        return actions;
    }

    /// <summary>
    /// The path revealing and copying the path use: a file's or folder's own,
    /// or the program a desktop app's Start entry starts; for a Quicklink, the
    /// address it opens, which is only copied; null for anything else.
    /// </summary>
    public static string? PathOf(Result result, ShellApp? app) => result.Kind switch
    {
        Kind.File or Kind.Folder or Kind.Quicklink => result.Locator,
        Kind.App => RunAsAdministrator.ProgramOf(result, app),
        _ => null,
    };

    /// <summary>The way <paramref name="action"/> writes a copied colour; null for an action that copies none.</summary>
    public static ColourNotation? NotationOf(ResultAction action) => action switch
    {
        ResultAction.CopyAsHex => ColourNotation.Hex,
        ResultAction.CopyAsRgb => ColourNotation.Rgb,
        ResultAction.CopyAsHsl => ColourNotation.Hsl,
        ResultAction.CopyAsOklch => ColourNotation.Oklch,
        _ => null,
    };

    /// <summary>How <paramref name="action"/> is worded in the list for <paramref name="result"/>, while the Preview is on if <paramref name="showsPreview"/>.</summary>
    public static string Title(this ResultAction action, Result result, bool showsPreview = false) => action switch
    {
        ResultAction.Choose => ChooseTitle(result),
        ResultAction.RevealInExplorer => "Reveal in File Explorer",
        ResultAction.CopyPath => result.Kind == Kind.Quicklink ? "Copy address" : "Copy path",
        ResultAction.CopyText => "Copy",
        ResultAction.CopyName => "Copy name",
        ResultAction.OpenWith => "Open with…",
        ResultAction.RunAsAdministrator => "Run as administrator",
        ResultAction.PasteWithFormatting => "Paste with formatting",
        ResultAction.CopyAsHex => "Copy as HEX",
        ResultAction.CopyAsRgb => "Copy as RGB",
        ResultAction.CopyAsHsl => "Copy as HSL",
        ResultAction.CopyAsOklch => "Copy as OKLCH",
        ResultAction.TogglePin => result.Entry?.Pinned == true ? "Unpin" : "Pin",
        ResultAction.Delete => "Delete",
        ResultAction.TogglePreview => showsPreview ? "Hide Preview" : "Show Preview",
        ResultAction.SaveAsSnippet => "Save as snippet…",
        ResultAction.EditInSettings => "Edit in Settings",
        ResultAction.SetKeys => "Set keyword or hotkey…",
        ResultAction.CloseWindow => "Close window",
        ResultAction.MinimizeWindow => "Minimize window",
        _ => throw new ArgumentOutOfRangeException(nameof(action)),
    };

    /// <summary>What Enter does to <paramref name="result"/>, in one word, as its Key Hint says it ("Enter Open"), as on the Mac.</summary>
    public static string EnterWord(Result result) => result.Kind switch
    {
        Kind.Command => "Run",
        Kind.Answer => "Copy",
        Kind.Clipboard or Kind.Snippet => "Paste",
        Kind.Suggestion => "Use",
        Kind.WebSearch => "Search",
        Kind.Scope => "Search in it",
        Kind.Window => "Switch",
        // It waits for its words: its Keyword is put in the field, as a Suggestion is.
        Kind.Quicklink when result.Fill.Length > 0 => "Use",
        _ => "Open",
    };

    private static string ChooseTitle(Result result) => result.Kind switch
    {
        Kind.Settings => "Open in Settings",
        Kind.Command => "Run",
        Kind.Answer => "Copy answer",
        Kind.Clipboard or Kind.Snippet => "Paste",
        Kind.Suggestion => "Use suggestion",
        Kind.WebSearch => "Search the web",
        Kind.Scope => "Search in it",
        Kind.Window => "Switch to window",
        Kind.Quicklink when result.Fill.Length > 0 => "Use quicklink",
        _ => "Open",
    };

    /// <summary>The keys that do it at once, shown beside it; null for those reached only from the list.</summary>
    public static string? Shortcut(this ResultAction action) => action switch
    {
        ResultAction.Choose => "Enter",
        ResultAction.RevealInExplorer => "Ctrl+Enter",
        ResultAction.CopyPath => "Ctrl+Shift+C",
        ResultAction.RunAsAdministrator => "Ctrl+Shift+Enter",
        ResultAction.PasteWithFormatting => "Alt+Enter",
        ResultAction.TogglePin => "Ctrl+P",
        ResultAction.Delete => "Ctrl+Delete",
        ResultAction.CloseWindow => "Ctrl+W",
        ResultAction.TogglePreview => "Alt+P",
        _ => null,
    };
}

/// <summary>An app Windows offers to open a file with, as Open with lists them.</summary>
/// <param name="Name">Its name, as Windows shows it.</param>
/// <param name="Path">Its program's full path.</param>
/// <param name="IsDefault">Whether Windows opens the file with it by default.</param>
public sealed record OpenWithApp(string Name, string Path, bool IsDefault)
{
    /// <summary><paramref name="apps"/> as Open with lists them: the default first, then the others by name, each program once.</summary>
    public static IReadOnlyList<OpenWithApp> Ordered(IEnumerable<OpenWithApp> apps)
    {
        var seen = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        return apps
            .OrderByDescending(app => app.IsDefault)
            .Where(app => seen.Add(app.Path))
            .OrderByDescending(app => app.IsDefault)
            .ThenBy(app => app.Name, StringComparer.CurrentCultureIgnoreCase)
            .ToArray();
    }
}

/// <summary>How a Result is run as administrator: the program, its arguments and the folder it runs in, with the "runas" verb.</summary>
public sealed record ElevatedLaunch(string File, string Arguments, string? Folder);

/// <summary>
/// Which Results can run as administrator (Ctrl+Shift+Enter), and how: files
/// that are programs, batch scripts, PowerShell scripts, consoles and Control
/// Panel items (.exe, .bat, .cmd, .ps1, .msc, .cpl), and Start's desktop apps,
/// whose entry starts a program. A Store app never does. Decided here, in the
/// Windows app, as the owner chose: it only chooses which actions a Result
/// offers, and never ranks, filters or remembers Results (ADR 0004).
/// </summary>
public static class RunAsAdministrator
{
    /// <summary>The file types Windows runs with the "runas" verb.</summary>
    private static readonly string[] RunAsTypes = [".exe", ".bat", ".cmd", ".msc", ".cpl"];

    /// <summary>A PowerShell script, run elevated through the command Windows registers to run it.</summary>
    private const string PowerShellScript = ".ps1";

    /// <summary>
    /// How <paramref name="result"/> runs as administrator, or null when it does
    /// not: a file of one of the types, in its own folder; a PowerShell script
    /// through <paramref name="powerShellCommand"/>, with "%1" replaced by its
    /// path, only when Windows registers one; a desktop app's program with its
    /// shortcut's arguments, in the program's folder.
    /// </summary>
    public static ElevatedLaunch? Launch(Result result, ShellApp? app, string? powerShellCommand)
    {
        switch (result.Kind)
        {
            case Kind.File:
                var path = result.Locator;
                var type = Extension(path);
                if (RunAsTypes.Contains(type, StringComparer.OrdinalIgnoreCase))
                {
                    return new ElevatedLaunch(path, "", FolderOf(path));
                }
                if (string.Equals(type, PowerShellScript, StringComparison.OrdinalIgnoreCase)
                    && !string.IsNullOrWhiteSpace(powerShellCommand))
                {
                    var (program, arguments) = Split(powerShellCommand.Replace("%1", path, StringComparison.Ordinal));
                    return new ElevatedLaunch(program, arguments, FolderOf(path));
                }
                return null;
            case Kind.App when ProgramOf(result, app) is { } programPath:
                return new ElevatedLaunch(programPath, app!.Arguments ?? "", FolderOf(programPath));
            default:
                return null;
        }
    }

    /// <summary>
    /// The program a desktop app's Start entry <paramref name="app"/> starts, if
    /// <paramref name="result"/> is that app and it is not a Store app; null otherwise.
    /// </summary>
    public static string? ProgramOf(Result result, ShellApp? app) =>
        result.Kind == Kind.App && app is { Target: { } target } && app.Aumid == result.Locator
        && !AppLocator.IsPackaged(app.Aumid) && LocalPath.DriveOf(target) is not null
        && string.Equals(Extension(target), ".exe", StringComparison.OrdinalIgnoreCase)
            ? target
            : null;

    /// <summary>The extension of a Windows path's last part, with its dot; empty when it has none.</summary>
    private static string Extension(string path)
    {
        var name = path[(path.LastIndexOfAny(['\\', '/']) + 1)..];
        var dot = name.LastIndexOf('.');
        return dot > 0 ? name[dot..] : "";
    }

    /// <summary>The folder a Windows path is in; null when it names none.</summary>
    private static string? FolderOf(string path)
    {
        var last = path.LastIndexOfAny(['\\', '/']);
        return last switch
        {
            < 0 => null,
            2 when path[1] == ':' => path[..3],
            _ => path[..last],
        };
    }

    /// <summary>A command line split into its program, unquoted, and the rest, as Windows reads it.</summary>
    private static (string Program, string Arguments) Split(string command)
    {
        command = command.Trim();
        if (command.StartsWith('"'))
        {
            var close = command.IndexOf('"', 1);
            if (close > 0)
            {
                return (command[1..close], command[(close + 1)..].Trim());
            }
        }
        var space = command.IndexOf(' ');
        return space < 0 ? (command, "") : (command[..space], command[(space + 1)..].Trim());
    }
}
