using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>The label shown on a Result for its Kind: the same words as on the Mac.</summary>
public static class KindLabel
{
    public static string For(Kind kind) => kind switch
    {
        Kind.App => "App",
        Kind.File => "File",
        Kind.Folder => "Folder",
        Kind.Answer => "Answer",
        Kind.Clipboard => "Clipboard",
        Kind.Settings => "Settings",
        Kind.Suggestion => "Suggestion",
        Kind.Command => "Command",
        Kind.WebSearch => "Web",
        Kind.Quicklink => "Quicklink",
        Kind.Snippet => "Snippet",
        Kind.Window => "Window",
        // "Scope" is never said in the interface (rule W9).
        Kind.Scope => "Command",
        _ => "",
    };
}
