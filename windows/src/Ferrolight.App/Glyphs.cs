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

    /// <summary>The glyph for <paramref name="result"/>: its Kind's, or for a clipboard entry, what it holds.</summary>
    public static string For(Result result) => result.Entry?.Content switch
    {
        ContentKind.Text => "\uE8E4",
        ContentKind.RichText => "\uE8D2",
        ContentKind.Image => "\uEB9F",
        ContentKind.Files => "\uE8A5",
        _ => For(result.Kind),
    };
}
