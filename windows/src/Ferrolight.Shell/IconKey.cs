using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>Where a Result's icon comes from.</summary>
public enum IconSource
{
    /// <summary>An app in Start's list, by its AppUserModelID.</summary>
    App,
    /// <summary>The icon Windows shows for every file of a type, by extension ("" for none); no file is touched.</summary>
    FileType,
    /// <summary>The icon Windows shows for a folder.</summary>
    Folder,
    /// <summary>A file or folder that carries an icon of its own, by its path.</summary>
    OwnIcon,
}

/// <summary>
/// Which icon a Result shows, so Results that show the same icon share one fetch and
/// one cached picture. As on the Mac, a file shows its type's icon, fetched once
/// per type, unless it is of a type that carries its own icon (a program, a
/// shortcut, an icon); a folder shows the folder icon, unless it is one of the
/// person's own folders such as Downloads, which Windows draws with their own.
/// An internet shortcut (.url) always shows its type's icon: the icon it names
/// can be on another computer, and reading it there would be a network request
/// that sends the person's credentials (ADR 0006).
/// </summary>
public readonly record struct IconKey(IconSource Source, string Value)
{
    /// <summary>
    /// File types whose every file has an icon of its own, compared without regard to case.
    /// A shortcut's own icon is fetched only from a file on this computer; see <c>Icons</c>.
    /// </summary>
    public static readonly IReadOnlyList<string> OwnIconTypes = [".exe", ".lnk", ".ico", ".cur", ".ani"];

    public static IconKey App(string appUserModelId) => new(IconSource.App, appUserModelId);

    public static IconKey FileType(string extension) => new(IconSource.FileType, extension);

    public static IconKey Folder => new(IconSource.Folder, "");

    public static IconKey OwnIcon(string path) => new(IconSource.OwnIcon, path);

    /// <summary>
    /// The icon for <paramref name="result"/>, or null for a Result with no icon to
    /// fetch. <paramref name="knownFolders"/> are the paths of the person's own
    /// folders, compared as the set compares them.
    /// </summary>
    public static IconKey? For(Result result, IReadOnlySet<string> knownFolders) => result.Kind switch
    {
        Kind.App => App(result.Locator),
        Kind.Folder when knownFolders.Contains(result.Locator) => OwnIcon(result.Locator),
        Kind.Folder => Folder,
        Kind.File when Extension(result.Locator) is var extension
            && OwnIconTypes.Contains(extension, StringComparer.OrdinalIgnoreCase) => OwnIcon(result.Locator),
        Kind.File => FileType(Extension(result.Locator)),
        _ => null,
    };

    /// <summary>
    /// The extension of the file at <paramref name="path"/>, in lower case with its
    /// dot, or "" when its name has none: no dot after its first character, or
    /// nothing after its last dot.
    /// </summary>
    public static string Extension(string path)
    {
        var name = path[(path.LastIndexOfAny(['\\', '/']) + 1)..];
        var dot = name.LastIndexOf('.');
        return dot <= 0 || dot == name.Length - 1 ? "" : name[dot..].ToLowerInvariant();
    }
}
