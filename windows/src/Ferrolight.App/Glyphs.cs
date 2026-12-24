using Ferrolight.Shell;
using Ferrolight.Boundary;

namespace Ferrolight.App;

/// <summary>
/// The icon drawn for a row until a Result has one of its own: a Segoe Fluent
/// Icons glyph per Kind. Settings pages keep it; an app shows it until its own
/// icon is fetched. The snapshot mode uses only these, so its pictures are the
/// same on every machine.
/// </summary>
internal static class Glyphs
{
    public static string For(Kind kind) => kind switch
    {
        Kind.App => "",
        Kind.File => "",
        Kind.Folder => "",
        Kind.Answer => "",
        Kind.Clipboard => "",
        Kind.Settings => "",
        Kind.Suggestion => "",
        Kind.Command => "",
        Kind.WebSearch => "",
        _ => "",
    };

    /// <summary>The glyph for <paramref name="result"/>: its Kind's, or for a clipboard entry, what it holds, and for a Scope offered, the Scope's.</summary>
    public static string For(Result result) => result.Entry?.Content switch
    {
        ContentKind.Text => "\uE8E4",
        ContentKind.RichText => "\uE8D2",
        ContentKind.Image => "\uEB9F",
        ContentKind.Files => "\uE8A5",
        _ when result.Kind == Kind.Scope => ScopeGlyphs.For(result.Name),
        _ when SystemCommands.From(result) is SystemCommand command => For(command),
        _ => For(result.Kind),
    };

    /// <summary>Each Command's own glyph: a lock, a moon, a circling arrow, power, a bin, and brightness for dark mode.</summary>
    public static string For(SystemCommand command) => command switch
    {
        SystemCommand.Lock => "\uE72E",
        SystemCommand.Sleep => "\uE708",
        SystemCommand.Restart => "\uE72C",
        SystemCommand.ShutDown => "\uE7E8",
        SystemCommand.EmptyRecycleBin => "\uE74D",
        SystemCommand.ToggleDarkMode => "\uE706",
        _ => For(Kind.Command),
    };

    /// <summary>The glyph beside an action in the list Ctrl+K opens: what Enter does takes the Result's own.</summary>
    public static string For(ResultAction action, Result result) => action switch
    {
        ResultAction.RevealInExplorer => "\uE838",
        ResultAction.CopyPath => "\uE8C8",
        ResultAction.CopyName => "\uE8AC",
        ResultAction.OpenWith => "\uE7AC",
        ResultAction.RunAsAdministrator => "\uEA18",
        ResultAction.PasteWithFormatting => "\uE8D2",
        ResultAction.TogglePin => result.Entry?.Pinned == true ? "\uE77A" : "\uE718",
        ResultAction.Delete => "\uE74D",
        // OpenPane: a pane opening at the side, as the Preview does.
        ResultAction.TogglePreview => "\uE8A0",
        _ => For(result),
    };

    /// <summary>The glyph beside what could not be done: Warning.</summary>
    public const string Failure = "\uE7BA";

    /// <summary>The glyph beside an app Open with lists.</summary>
    public const string OpenWithApp = "\uE71D";
}
