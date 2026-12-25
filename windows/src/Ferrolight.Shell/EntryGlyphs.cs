using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>
/// The Segoe Fluent Icons glyph of each type of clipboard entry, drawn when it
/// has no picture of its own. What a Scope lists too has that Scope's glyph.
/// </summary>
public static class EntryGlyphs
{
    public static string For(EntryType type) => type switch
    {
        // Link
        EntryType.Link => "\uE71B",
        // Mail
        EntryType.Email => "\uE715",
        // Color; its row draws the colour itself.
        EntryType.Colour => "\uE790",
        // Code
        EntryType.Code => "\uE943",
        EntryType.Image => ScopeGlyphs.For("Images"),
        EntryType.Video => ScopeGlyphs.For("Videos"),
        EntryType.Audio => ScopeGlyphs.For("Audio"),
        EntryType.Document => ScopeGlyphs.For("Documents"),
        EntryType.Folder => ScopeGlyphs.For("Folders"),
        // ZipFolder
        EntryType.Archive => "\uF012",
        EntryType.App => ScopeGlyphs.For("Apps"),
        EntryType.File => ScopeGlyphs.For("Files"),
        // AlignLeft
        _ => "\uE8E4",
    };
}
