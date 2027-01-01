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
        Kind.WebSearch or Kind.Quicklink => "",
        Kind.Snippet => ScopeGlyphs.For("Snippets"),
        Kind.Window => ScopeGlyphs.For("Open windows"),
        _ => "",
    };

    /// <summary>The glyph for <paramref name="result"/>: its Kind's, or for a clipboard entry, its type's, and for a Scope offered, the Scope's.</summary>
    public static string For(Result result) => result switch
    {
        _ when ResultText.NamesGoneItem(result) => Failure,
        { Entry: { } entry } => EntryGlyphs.For(entry.Type),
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
        ResultAction.CopyPath or ResultAction.CopyText or ResultAction.CopyAsHex or ResultAction.CopyAsRgb or ResultAction.CopyAsHsl or ResultAction.CopyAsOklch => "\uE8C8",
        ResultAction.CopyName => "\uE8AC",
        ResultAction.OpenWith => "\uE7AC",
        ResultAction.RunAsAdministrator => "\uEA18",
        ResultAction.PasteWithFormatting => "\uE8D2",
        ResultAction.TogglePin => result.Entry?.Pinned == true ? "\uE77A" : "\uE718",
        ResultAction.Delete => "\uE74D",
        // OpenPane: a pane opening at the side, as the Preview does.
        ResultAction.TogglePreview => "\uE8A0",
        ResultAction.EditInSettings => "\uE70F",
        ResultAction.SaveAsSnippet => For(Kind.Snippet),
        // KeyboardClassic.
        ResultAction.SetKeys => "\uE765",
        // ChromeClose and ChromeMinimize, as in the corner of a window.
        ResultAction.CloseWindow => "\uE8BB",
        ResultAction.MinimizeWindow => "\uE921",
        _ => For(result),
    };

    /// <summary>The glyph beside what could not be done: Warning.</summary>
    public const string Failure = "\uE7BA";

    /// <summary>The glyph beside an app Open with lists.</summary>
    public const string OpenWithApp = "\uE71D";
}
