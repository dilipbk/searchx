using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>
/// What a row says beyond its name, and what Narrator reads out for it. As on
/// the Mac, the line under the name is the note of an answer, a Suggestion or
/// the web search (its search engine); apps and settings pages have none.
/// </summary>
public static class RowText
{
    /// <summary>The line under <paramref name="result"/>'s name, or null when it has none.</summary>
    public static string? Subtitle(Result result) => result.Kind switch
    {
        Kind.Answer or Kind.Suggestion or Kind.WebSearch or Kind.Clipboard when result.Note.Length > 0 => result.Note,
        _ => null,
    };

    /// <summary>
    /// What Narrator reads when <paramref name="result"/>, at <paramref name="index"/>
    /// of <paramref name="count"/> rows, is selected: its lead and name, the line
    /// under them, its Kind's label and where it is in the list.
    /// </summary>
    public static string Spoken(Result result, int index, int count)
    {
        var title = result.Lead.Length > 0 ? $"{result.Lead} {result.Name}" : result.Name;
        var subtitle = Subtitle(result) is string line ? $", {line}" : "";
        return $"{title}{subtitle}, {KindLabel.For(result.Kind)}, {index + 1} of {count}";
    }
}
