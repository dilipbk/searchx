using System.Globalization;
using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>What was read of an app, file or folder for its Preview: what the core decided, and what Windows calls its type, such as "PNG File"; null if not known.</summary>
public sealed record PreviewRead(Preview Preview, string? Type);

/// <summary>
/// The words of the Preview (ADR 0012): its name, the details under it, what
/// Narrator reads of it, and how much of a text is drawn.
/// </summary>
public static class PreviewText
{
    /// <summary>The most of a text that is drawn: more than fits, and little enough to lay out within a keystroke.</summary>
    public const int MostLines = 40, MostCharacters = 2_000;

    /// <summary>What an app's Preview says of it, without reading the disk: an app is named by Start, not by a path.</summary>
    public static readonly PreviewRead AppRead = new(new Preview(PreviewShows.Icon, "", null, null), "Application");

    private static readonly string[] Units = ["KB", "MB", "GB", "TB", "PB", "EB"];

    /// <summary>Its name, in the words of its row: after its lead, such as "Search the web for", if it has one.</summary>
    public static string Name(Result result) => result.Lead.Length > 0 ? $"{result.Lead} {result.Name}" : result.Name;

    /// <summary>
    /// The lines under the name: the type and size, then when it last changed,
    /// in <paramref name="zone"/>, as <paramref name="culture"/> writes dates.
    /// What is not known is left out; an app is an "Application".
    /// </summary>
    public static IReadOnlyList<string> Details(PreviewRead read, Result result, CultureInfo culture, TimeZoneInfo zone)
    {
        var type = result.Kind == Kind.App ? "Application" : read.Type;
        var size = read.Preview.Size is ulong bytes ? Size(bytes, culture) : null;
        var first = string.Join(" · ", new[] { type, size }.Where(part => !string.IsNullOrEmpty(part)));
        var changed = read.Preview.Modified is DateTimeOffset modified
            ? "Modified " + TimeZoneInfo.ConvertTime(modified, zone).ToString("g", culture)
            : "";
        return new[] { first, changed }.Where(line => line.Length > 0).ToArray();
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

    /// <summary>The start of <paramref name="text"/>: as much of it as is ever drawn, never cutting a character in two.</summary>
    public static string Start(string text)
    {
        var end = Math.Min(text.Length, MostCharacters);
        if (end < text.Length && end > 0 && char.IsHighSurrogate(text[end - 1]))
        {
            end--;
        }
        var lines = 1;
        for (var i = 0; i < end; i++)
        {
            if (text[i] is '\n' or '\r')
            {
                if (lines == MostLines)
                {
                    return text[..i];
                }
                lines++;
                if (text[i] == '\r' && i + 1 < text.Length && text[i + 1] == '\n')
                {
                    i++;
                }
            }
        }
        return text[..end];
    }
}
