using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>
/// What a row says beyond its name, and what Narrator reads out for it. As on
/// the Mac, the line under the name is the note of an answer, a Suggestion or
/// the web search (its search engine), and the folder a file or folder is in,
/// as its full path (Windows people do not read the Mac's `~`); apps and
/// settings pages have none.
/// </summary>
public static class RowText
{
    /// <summary>The line under <paramref name="result"/>'s name, or null when it has none.</summary>
    public static string? Subtitle(Result result) => result.Kind switch
    {
        Kind.Answer or Kind.Suggestion or Kind.WebSearch or Kind.Clipboard when result.Note.Length > 0 => result.Note,
        Kind.File or Kind.Folder => FolderOf(result.Locator),
        _ => null,
    };

    /// <summary>
    /// The line under <paramref name="result"/>'s name in two parts, so a line too
    /// long for its row is cut in its middle, as the Mac cuts a path: the head,
    /// cut at its end when it must be, then the tail, kept. For a file or folder
    /// the tail is the last folder of its folder line, with the separator before
    /// it, so the folder that tells two of one name apart stays in sight (#77);
    /// at a drive's root, and for any other line, the tail is empty. Null when
    /// <see cref="Subtitle"/> is.
    /// </summary>
    public static (string Head, string Tail)? SubtitleParts(Result result)
    {
        if (Subtitle(result) is not string line)
        {
            return null;
        }
        if (result.Kind is not (Kind.File or Kind.Folder) || line.EndsWith('\\'))
        {
            return (line, "");
        }
        var separator = line.LastIndexOf('\\');
        return separator < 0 ? (line, "") : (line[..separator], line[separator..]);
    }

    /// <summary>The folder that holds what is at <paramref name="path"/>, such as <c>D:\</c> for <c>D:\notes.txt</c>; null if none.</summary>
    public static string? FolderOf(string path)
    {
        var separator = path.LastIndexOf('\\');
        if (separator <= 0)
        {
            return null;
        }
        var folder = path[..separator];
        return folder.EndsWith(':') ? folder + "\\" : folder;
    }

    /// <summary>The key that forgets what learning did for a row, as the Mac's "⇧⌘⌫ Forget".</summary>
    public const string ForgetHint = "Ctrl+Shift+Delete Forget";

    /// <summary>
    /// Whether the row of <paramref name="result"/> shows <see cref="ForgetHint"/>:
    /// only while it is <paramref name="selected"/>, and only where the core marked
    /// it forgettable (a Pick for this Query, an Item listed with nothing typed, or
    /// a past Query offered as a Suggestion).
    /// </summary>
    public static bool ShowsForgetHint(Result result, bool selected) => selected && result.Forgettable;

    /// <summary>
    /// Where the Result at <paramref name="index"/> of the Results is among the rows,
    /// counted from 0: the answer drawn in the field, when it is, has no row.
    /// </summary>
    public static int RowPosition(int index, bool answerInField) => answerInField ? index - 1 : index;

    /// <summary>
    /// What Narrator reads when the Result at <paramref name="index"/> of
    /// <paramref name="results"/> Results is selected: the answer drawn in the
    /// field (<paramref name="answerInField"/>, at 0) as after the Query, and any
    /// other as a row, counted among the rows alone.
    /// </summary>
    public static string Announcement(Result result, int index, int results, bool answerInField) =>
        answerInField && index == 0
            ? SpokenInField(result)
            : Spoken(result, RowPosition(index, answerInField), InlineAnswer.Rows(results, answerInField));

    /// <summary>What Narrator reads for the answer drawn in the field after the Query: the answer, its note, its Kind's label, where it is, and what Enter does.</summary>
    public static string SpokenInField(Result answer)
    {
        var note = answer.Note.Length > 0 ? $", {answer.Note}" : "";
        return $"{answer.Name}{note}, {KindLabel.For(answer.Kind)}, after the Query, Enter copies it";
    }

    /// <summary>
    /// What Narrator reads when <paramref name="result"/>, at <paramref name="index"/>
    /// of <paramref name="count"/> rows, is selected: its lead and name, the line
    /// under them, its Kind's label, where it is in the list, and, where learning
    /// put it, the key that forgets that.
    /// </summary>
    public static string Spoken(Result result, int index, int count)
    {
        var title = result.Lead.Length > 0 ? $"{result.Lead} {result.Name}" : result.Name;
        var subtitle = Subtitle(result) is string line ? $", {line}" : "";
        var forget = result.Forgettable ? ", Ctrl+Shift+Delete forgets it" : "";
        return $"{title}{subtitle}, {KindLabel.For(result.Kind)}, {index + 1} of {count}{forget}";
    }
}
