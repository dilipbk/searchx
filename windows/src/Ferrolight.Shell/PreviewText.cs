using System.Globalization;
using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>What was read of an app, file or folder for its Preview: what the core decided, and what Windows calls its type, such as "PNG File"; null if not known.</summary>
public sealed record PreviewRead(Preview Preview, string? Type, (int Width, int Height)? Pixels = null);

/// <summary>
/// The words of the Preview (ADR 0012, ADR 0016): its name, the details under it, what
/// Narrator reads of it, and how much of a text is laid out at once.
/// </summary>
public static class PreviewText
{
    /// <summary>What an app's Preview says of it, without reading the disk: an app is named by Start, not by a path.</summary>
    public static readonly PreviewRead AppRead = new(new Preview(PreviewShows.Icon, "", null, null), "Application");

    /// <summary>The most characters of a text laid out at once: a few times what fits, and little enough to lay out within a keystroke.</summary>
    public const int MostOfAPiece = 2_000;

    /// <summary>The most lines a Quicklink's address takes under its name: about 350 characters, as on the Mac.</summary>
    public const int MostAddressLines = 8;

    /// <summary>The ways the Preview writes a copied colour, in order, with the name designers write each by.</summary>
    public static readonly IReadOnlyList<(string Label, ColourNotation Notation)> Notations =
        [("HEX", ColourNotation.Hex), ("RGB", ColourNotation.Rgb), ("HSL", ColourNotation.Hsl), ("OKLCH", ColourNotation.Oklch)];

    /// <summary>Beside a text while there is more of it to scroll to.</summary>
    public const string ScrollHint = "Alt+↓ Scroll";

    private static readonly string[] Units = ["KB", "MB", "GB", "TB", "PB", "EB"];

    /// <summary>Its name, in the words of its row: after its lead, such as "Search the web for", if it has one.</summary>
    public static string Name(Result result) => result.Lead.Length > 0 ? $"{result.Lead} {result.Name}" : ResultText.Title(result);

    /// <summary>
    /// The lines under the name: the type, an image's pixels and the size, then when it last changed,
    /// in <paramref name="zone"/>, as <paramref name="culture"/> writes dates.
    /// What is not known is left out; an app is an "Application".
    /// </summary>
    public static IReadOnlyList<string> Details(PreviewRead read, Result result, CultureInfo culture, TimeZoneInfo zone)
    {
        // Only what was copied is known to have been there.
        if (result.Kind == Kind.Clipboard && read.Preview.IsGone)
        {
            return ["File no longer there"];
        }
        var type = result.Kind == Kind.App ? "Application" : read.Type;
        var size = read.Preview.Size is ulong bytes ? Size(bytes, culture) : null;
        var pixels = read.Pixels is (int width, int height) ? $"{width} × {height}" : null;
        var first = string.Join(" · ", new[] { type, pixels, size }.Where(part => !string.IsNullOrEmpty(part)));
        var changed = read.Preview.Modified is DateTimeOffset modified
            ? "Modified " + TimeZoneInfo.ConvertTime(modified, zone).ToString("g", culture)
            : "";
        return new[] { first, changed }.Where(line => line.Length > 0).ToArray();
    }

    /// <summary>
    /// The lines under what <paramref name="shown"/> says it is: for a Quicklink,
    /// the whole address it opens, never the page (ADR 0019); otherwise the details, and
    /// for a clipboard entry where it was copied from, if known, and how long
    /// before <paramref name="now"/> ("Copied from Notepad · 1 min ago").
    /// </summary>
    public static IReadOnlyList<string> Lines(PreviewShown shown, CultureInfo culture, TimeZoneInfo zone, DateTimeOffset now)
    {
        if (shown.Result.Kind == Kind.Quicklink)
        {
            return [shown.Result.Locator];
        }
        var details = shown.Details is { } read ? Details(read, shown.Result, culture, zone) : [];
        if (shown.Result.Entry is not { } entry)
        {
            return details;
        }
        var ago = ResultText.TimeAgo(entry.CopiedAt, now);
        return [.. details, entry.SourceApp.Length > 0 ? $"Copied from {entry.SourceApp} · {ago}" : $"Copied {ago}"];
    }

    /// <summary>
    /// What a clipboard entry is, in a line: "Text · 1,284 characters", "Image ·
    /// 2560 × 1440 · 3.10 MB", the name of one file, or "3 items".
    /// </summary>
    public static string Heading(Copied copied, EntryType type, CultureInfo culture)
    {
        switch (copied.Content)
        {
            case ContentKind.Image:
                var pixels = copied is { ImageWidth: > 0, ImageHeight: > 0 } ? $"{copied.ImageWidth} × {copied.ImageHeight}" : "";
                var size = Size((ulong)(copied.Image?.Length ?? 0), culture);
                return string.Join(" · ", new[] { "Image", pixels, size }.Where(part => part.Length > 0));
            case ContentKind.Files:
                return copied.Paths is [var path] ? NameOf(path) : copied.Paths.Count.ToString("N0", culture) + " items";
            default:
                var name = type switch { EntryType.Link => "Link", EntryType.Email => "Email", EntryType.Code => "Code", _ => "Text" };
                var count = new StringInfo(copied.Text).LengthInTextElements;
                return $"{name} · {count.ToString("N0", culture)} {(count == 1 ? "character" : "characters")}";
        }
    }

    /// <summary>The last part of <paramref name="path"/>, or all of it for a drive.</summary>
    public static string NameOf(string path)
    {
        var trimmed = path.TrimEnd('\\', '/');
        var name = trimmed[(trimmed.LastIndexOfAny(['\\', '/']) + 1)..];
        return name.Length > 0 ? name : path;
    }

    /// <summary>
    /// The next piece of a text from <paramref name="start"/>, at most
    /// <see cref="MostOfAPiece"/> long, and where the one after it starts. It ends
    /// with a line, or else after a word, so that each is laid out on its own.
    /// </summary>
    public static (string Piece, int Next) Piece(string text, int start)
    {
        if (text.Length - start <= MostOfAPiece)
        {
            return (text[start..], text.Length);
        }
        var most = text.AsSpan(start, MostOfAPiece);
        // A line break of two characters is never cut in two.
        if (most[^1] == '\r')
        {
            most = most[..^1];
        }
        var line = most.LastIndexOfAny('\n', '\r');
        if (line >= 0)
        {
            var end = line > 0 && most[line] == '\n' && most[line - 1] == '\r' ? line - 1 : line;
            return (most[..end].ToString(), start + line + 1);
        }
        var length = most.LastIndexOfAny(' ', '\t') + 1;
        if (length == 0)
        {
            length = char.IsHighSurrogate(most[^1]) ? most.Length - 1 : most.Length;
        }
        // A line that ends just where the piece does is not begun again by its line break.
        var next = start + length;
        var lineBreak = text.AsSpan(next) is ['\r', '\n', ..] ? 2 : text[next] is '\n' or '\r' ? 1 : 0;
        return (most[..length].ToString(), next + lineBreak);
    }

    /// <summary>
    /// The parts of <paramref name="code"/> in the <paramref name="length"/> characters
    /// of a text from <paramref name="start"/>, each cut to them and counted from there.
    /// </summary>
    public static IEnumerable<CodePart> Parts(IReadOnlyList<CodePart> code, int start, int length)
    {
        // The first that ends after the start, looked for by halves.
        var (low, high) = (0, code.Count);
        while (low < high)
        {
            var middle = (low + high) / 2;
            if (code[middle].Start + code[middle].Length <= start)
            {
                low = middle + 1;
            }
            else
            {
                high = middle;
            }
        }
        for (var i = low; i < code.Count && code[i].Start < start + length; i++)
        {
            var from = Math.Max(code[i].Start, start);
            var to = Math.Min(code[i].Start + code[i].Length, start + length);
            yield return new CodePart(code[i].Kind, from - start, to - from);
        }
    }

    /// <summary>
    /// <paramref name="bytes"/> as Windows writes a size: bytes below a kilobyte,
    /// then kilobytes of 1,024 bytes and so on, in three figures, cut rather than rounded.
    /// </summary>
    public static string Size(ulong bytes, CultureInfo culture)
    {
        if (bytes < 1024)
        {
            return bytes == 1 ? "1 byte" : bytes.ToString("N0", culture) + " bytes";
        }
        var value = (decimal)bytes / 1024;
        var unit = 0;
        while (value >= 1024 && unit < Units.Length - 1)
        {
            value /= 1024;
            unit++;
        }
        var places = value >= 100 ? 0 : value >= 10 ? 1 : 2;
        var factor = places switch { 0 => 1m, 1 => 10m, _ => 100m };
        var cut = Math.Floor(value * factor) / factor;
        return cut.ToString("N" + places, culture) + " " + Units[unit];
    }

    /// <summary>What Narrator reads of the Preview, one element: "Preview of" and the name, with the details.</summary>
    public static string Spoken(string name, IReadOnlyList<string> details) =>
        string.Join(", ", details.SelectMany(line => line.Split(" · ")).Prepend($"Preview of {name}"));
}
