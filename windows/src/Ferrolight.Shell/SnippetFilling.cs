using System.Globalization;
using System.Text.RegularExpressions;
using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>
/// What a Snippet's placeholders are filled in with (ADR 0021): the date and the time
/// as Windows writes them for the person, which the core does not know.
/// </summary>
public static partial class SnippetFilling
{
    /// <summary>What to fill in at <paramref name="now"/>, as <paramref name="culture"/> writes it, with the clipboard's text if it is asked for.</summary>
    public static Filling At(DateTimeOffset now, CultureInfo culture, string? clipboard = null) => new(
        Spaced(now.ToString(DatePattern(culture.DateTimeFormat), culture)),
        Spaced(now.ToString("t", culture)),
        now.ToString("yyyy-MM-dd", CultureInfo.InvariantCulture),
        clipboard);

    /// <summary><paramref name="written"/> with a plain space for the narrow one some languages have before AM and PM, which many apps and forms do not take.</summary>
    private static string Spaced(string written) => written.Replace('\u202F', ' ');

    /// <summary>
    /// The person's own long date with no day of the week, a short month and a day of
    /// no leading zero: "1 Jan 2027", or "Jan 1, 2027". Windows has no such format of
    /// its own; a long date without a day, month or year gives their short date.
    /// </summary>
    private static string DatePattern(DateTimeFormatInfo format)
    {
        var pattern = Weekday().Replace(format.LongDatePattern, "").Trim().Replace("MMMM", "MMM");
        pattern = PaddedDay().Replace(pattern, "d");
        return pattern.Contains('d') && pattern.Contains('M') && pattern.Contains('y') ? pattern : format.ShortDatePattern;
    }

    /// <summary>The day of the week, with what parts it from the rest: what follows one that comes first, and what comes before any other.</summary>
    [GeneratedRegex(@"^d{3,}[\s,.]*|[\s,(]*d{3,}\)?")]
    private static partial Regex Weekday();

    [GeneratedRegex("(?<!d)dd(?!d)")]
    private static partial Regex PaddedDay();
}
