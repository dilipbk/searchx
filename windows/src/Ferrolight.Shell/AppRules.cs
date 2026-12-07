using System.Text.RegularExpressions;
using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>
/// One entry of Start's app list (<c>shell:AppsFolder</c>), as the shell reports it:
/// the name Start shows, its AppUserModelID (the entry's parsing name in the
/// folder), and, for a shortcut, the target it starts and the arguments it passes.
/// </summary>
public sealed record ShellApp(string Name, string Aumid, string? Target, string? Arguments);

/// <summary>
/// Which entries of Start's app list Ferrolight hands the core as apps (ADR 0004:
/// this senses what an app is, as the Mac lists only <c>.app</c> bundles; the core
/// ranks). Start's list also holds readmes, help files, links to web pages and
/// uninstallers that installers put in the Start menu; a person searching for an
/// app does not mean those, so they are left out. An app's locator is its
/// AppUserModelID, which stays the same across updates and opens the app the way
/// Start does, with its shortcut's arguments and working folder.
/// </summary>
public static partial class AppRules
{
    /// <summary>Targets that are documents rather than programs.</summary>
    private static readonly HashSet<string> DocumentExtensions = new(StringComparer.OrdinalIgnoreCase)
    {
        ".txt", ".md", ".rtf", ".pdf", ".chm", ".hlp", ".htm", ".html", ".mht", ".log", ".ini", ".xml", ".doc", ".docx", ".url", ".website",
    };

    /// <summary>Link schemes a browser opens: web pages, and local pages such as documentation.</summary>
    private static readonly HashSet<string> BrowserSchemes = new(StringComparer.OrdinalIgnoreCase) { "http", "https", "ftp", "file" };

    /// <summary>
    /// The apps among <paramref name="entries"/>, in the order given. An
    /// AppUserModelID is listed once; two shortcuts that start the same program
    /// with no arguments are one app, kept under the ID its maker gave it.
    /// </summary>
    public static IReadOnlyList<Item> Select(IEnumerable<ShellApp> entries)
    {
        var kept = new List<ShellApp>();
        var ids = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var byProgram = new Dictionary<string, int>(StringComparer.OrdinalIgnoreCase);
        foreach (var entry in entries)
        {
            var name = entry.Name.Trim();
            if (name.Length == 0 || entry.Aumid.Length == 0 || !IsApp(name, entry) || !ids.Add(entry.Aumid))
            {
                continue;
            }
            var app = entry with { Name = name };
            if (!string.IsNullOrEmpty(entry.Target) && string.IsNullOrWhiteSpace(entry.Arguments))
            {
                if (byProgram.TryGetValue(entry.Target, out var at))
                {
                    if (IsNamedId(app.Aumid) && !IsNamedId(kept[at].Aumid))
                    {
                        kept[at] = app;
                    }
                    continue;
                }
                byProgram[entry.Target] = kept.Count;
            }
            kept.Add(app);
        }
        return kept.Select(app => new Item(app.Name, app.Aumid)).ToArray();
    }

    /// <summary>Whether the entry named <paramref name="name"/> is an app a person would search for.</summary>
    private static bool IsApp(string name, ShellApp entry)
    {
        if (UninstallName().IsMatch(name))
        {
            return false;
        }
        // A shortcut is judged by what it starts; an entry with no target, by its ID.
        var subject = string.IsNullOrEmpty(entry.Target) ? entry.Aumid : entry.Target;
        if (UrlScheme().Match(subject) is { Success: true } url)
        {
            // A page a browser opens is not an app; a link another app handles (steam://) is.
            return !BrowserSchemes.Contains(url.Groups[1].Value);
        }
        var file = FileName(subject);
        if (DocumentExtensions.Contains(Extension(file)) || UninstallerFile().IsMatch(file))
        {
            return false;
        }
        if (file.Equals("msiexec.exe", StringComparison.OrdinalIgnoreCase) && entry.Arguments is string arguments && MsiRemoval().IsMatch(arguments))
        {
            return false;
        }
        return true;
    }

    /// <summary>
    /// An ID its maker chose, such as "Chrome" or a Store app's, rather than the one
    /// Windows makes up from the target's path ("{6D809377-…}\Thing\thing.exe").
    /// </summary>
    private static bool IsNamedId(string aumid) => !aumid.Contains('\\');

    /// <summary>The last part of a Windows path, whichever machine this runs on.</summary>
    private static string FileName(string path) => path[(path.LastIndexOfAny(['\\', '/']) + 1)..];

    private static string Extension(string file)
    {
        var dot = file.LastIndexOf('.');
        return dot < 0 ? "" : file[dot..];
    }

    [GeneratedRegex(@"^([A-Za-z][A-Za-z0-9+.\-]*)://")]
    private static partial Regex UrlScheme();

    [GeneratedRegex(@"^(uninstall|remove)(\s|$)", RegexOptions.IgnoreCase)]
    private static partial Regex UninstallName();

    [GeneratedRegex(@"^(unins\d*|uninstall[^\\/]*)\.exe$", RegexOptions.IgnoreCase)]
    private static partial Regex UninstallerFile();

    [GeneratedRegex(@"(^|\s)[/-](x|uninstall)(\s|$)", RegexOptions.IgnoreCase)]
    private static partial Regex MsiRemoval();
}
