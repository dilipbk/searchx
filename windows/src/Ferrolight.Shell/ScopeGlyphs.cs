namespace Ferrolight.Shell;

/// <summary>
/// The Segoe Fluent Icons glyph of each Scope, by the name the core gives it:
/// Microsoft's own for what it searches, two pages for the clipboard history,
/// as Windows draws Copy. The same is drawn for the Scope offered as a row and,
/// once entered, before the field.
/// </summary>
public static class ScopeGlyphs
{
    /// <summary>The glyph for a Scope this interface does not know yet: the magnifying glass.</summary>
    public const string Unknown = "\uE721";

    public static string For(string label) => label switch
    {
        // AllApps
        "Apps" => "\uE71D",
        // Page
        "Files" => "\uE7C3",
        // Folder
        "Folders" => "\uE8B7",
        // KnowledgeArticle, a page with text; Document is drawn as Page is.
        "Documents" => "\uF000",
        // Photo2
        "Images" => "\uEB9F",
        // Movies
        "Videos" => "\uE8B2",
        // MusicNote
        "Audio" => "\uEC4F",
        // Settings
        "Settings pages" => "\uE713",
        // Globe, as on a Quicklink's row
        "Quicklinks" => "\uE774",
        // QuickNote, a note and a pen, as on a Snippet's row
        "Snippets" => "\uE70B",
        // TaskView, as on the row of a window with no icon
        "Open windows" => "\uE7C4",
        // Copy
        "Clipboard history" => "\uE8C8",
        _ => Unknown,
    };
}
