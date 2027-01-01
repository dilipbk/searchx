using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>
/// What a Result says beyond its name, and what Narrator reads out for it. As on
/// the Mac, the line under the name is the note of an answer, a Suggestion or
/// the web search (its search engine), a Quicklink (its site), a Snippet (the start of its text) or an open window (its app), "Command" for a Scope offered, and the folder a file or folder is in:
/// inside the user folder from there, as <c>Documents\Taxes</c>, and elsewhere
/// as its full path (ADR 0010; Windows people do not read the Mac's `~`); for a
/// clipboard entry, the app it was copied from and how long ago ("Notepad · 5
/// min ago"), after "Pinned" if it is; apps and settings pages have none. An
/// Item's Keyword comes before it ("ps · App", ADR 0020), and then an app, a
/// settings page and a Command say what they are. The
/// Kind is read to Narrator but no longer drawn: the icon shows it.
/// </summary>
public static class ResultText
{
    /// <summary>
    /// The line under <paramref name="result"/>'s name, or null when it has none;
    /// a clipboard entry's says how long before <paramref name="now"/> (by default
    /// the time now) it was copied, and a file's or folder's is written from
    /// inside <paramref name="userFolder"/> when it is in a folder of it.
    /// </summary>
    public static string? Subtitle(Result result, DateTimeOffset? now = null, string? userFolder = null) =>
        AfterKeyword(result, Place(result, now, userFolder), " · ");

    private static string? Place(Result result, DateTimeOffset? now, string? userFolder) => result switch
    {
        _ when NamesGoneItem(result) => result.Note,
        { Kind: Kind.Clipboard, Entry: { } entry } => ClipboardSubtitle(entry, now ?? DateTimeOffset.Now),
        { Kind: Kind.Answer or Kind.Suggestion or Kind.WebSearch or Kind.Quicklink or Kind.Snippet or Kind.Window or Kind.Clipboard, Note.Length: > 0 } => result.Note,
        { Kind: Kind.Scope } => KindLabel.For(Kind.Scope),
        { Kind: Kind.File or Kind.Folder } => ShownFolder(result.Locator, userFolder),
        _ => null,
    };

    /// <summary>The Keyword of <paramref name="result"/>, if it has one, before <paramref name="place"/>, or before its Kind for one that has no place of its own.</summary>
    private static string? AfterKeyword(Result result, string? place, string separator)
    {
        if (result.Keyword.Length == 0)
        {
            return place;
        }
        var after = place ?? KindLabel.For(result.Kind);
        return after.Length > 0 ? result.Keyword + separator + after : result.Keyword;
    }

    /// <summary>Whether <paramref name="result"/> is a notice that names an Item its hotkey did not find, which has no icon or place any more.</summary>
    public static bool NamesGoneItem(Result result) => !result.IsChoosable
        && result.Kind is Kind.App or Kind.File or Kind.Folder or Kind.Settings or Kind.Command or Kind.Quicklink;

    /// <summary>A Result's name, with the words typed for a Quicklink after it ("Google  rust tauri").</summary>
    public static string Title(Result result) => result.Words.Length > 0 ? $"{result.Name}  {result.Words}" : result.Name;

    /// <summary>
    /// The folder that holds what is at <paramref name="path"/>, as the line under
    /// its name shows it: inside a folder of <paramref name="userFolder"/>, from
    /// there, as <c>Documents\Taxes</c>; anywhere else, the user folder itself
    /// included, whole, as <c>D:\Work</c>. Null where <see cref="FolderOf"/> is.
    /// </summary>
    public static string? ShownFolder(string path, string? userFolder)
    {
        if (FolderOf(path) is not string folder)
        {
            return null;
        }
        var home = userFolder?.TrimEnd('\\');
        return !string.IsNullOrEmpty(home) && folder.StartsWith(home + "\\", StringComparison.OrdinalIgnoreCase)
            ? folder[(home.Length + 1)..]
            : folder;
    }

    /// <summary>
    /// The line under a clipboard entry: "Pinned" if it is, the app it was copied
    /// from if known, and how long before <paramref name="now"/> it was copied,
    /// joined by " · ", as on the Mac.
    /// </summary>
    public static string ClipboardSubtitle(ClipboardEntry entry, DateTimeOffset now)
    {
        List<string> parts = [];
        if (entry.Pinned)
        {
            parts.Add("Pinned");
        }
        if (entry.SourceApp.Length > 0)
        {
            parts.Add(entry.SourceApp);
        }
        parts.Add(TimeAgo(entry.CopiedAt, now));
        return string.Join(" · ", parts);
    }

    /// <summary>
    /// How long before <paramref name="now"/> <paramref name="time"/> was, in the
    /// Mac's words: "just now" within a minute (or for a time after now), then
    /// "5 min ago", "1 hour ago", "3 hours ago", "yesterday" from 24 hours and
    /// "4 days ago" from 48.
    /// </summary>
    public static string TimeAgo(DateTimeOffset time, DateTimeOffset now)
    {
        var minutes = (long)Math.Floor((now - time).TotalMinutes);
        if (minutes < 1)
        {
            return "just now";
        }
        if (minutes < 60)
        {
            return $"{minutes} min ago";
        }
        var hours = minutes / 60;
        if (hours < 24)
        {
            return hours == 1 ? "1 hour ago" : $"{hours} hours ago";
        }
        var days = hours / 24;
        return days == 1 ? "yesterday" : $"{days} days ago";
    }

    /// <summary>
    /// The line under <paramref name="result"/>'s name in two parts, so a line too
    /// long for its row is cut in its middle, as the Mac cuts a path: the head,
    /// cut at its end when it must be, then the tail, kept. For a file or folder
    /// the tail is the last folder of its folder line, with the separator before
    /// it, so the folder that tells two of one name apart stays in sight (#77);
    /// at a drive's root, and for any other line, the tail is empty. Null when
    /// <see cref="Subtitle"/> is.
    /// </summary>
    public static (string Head, string Tail)? SubtitleParts(Result result, DateTimeOffset? now = null, string? userFolder = null)
    {
        if (Subtitle(result, now, userFolder) is not string line)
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

    /// <summary>
    /// Where what is at <paramref name="path"/> is, as Narrator reads it: by the
    /// folders it is in, never as a path, which Narrator reads out backslash by
    /// backslash (#91). Inside <paramref name="userFolder"/>, from there ("in
    /// Documents, Taxes", or "in the user folder" at its top), as the Mac reads
    /// <c>~/Documents/Taxes</c>; elsewhere, the folders then the drive ("in Work,
    /// Projects, on drive D", "on drive D" at its top) or the computer of a
    /// network path. Null where <see cref="FolderOf"/> is.
    /// </summary>
    public static string? SpokenFolder(string path, string? userFolder)
    {
        if (FolderOf(path) is not string folder)
        {
            return null;
        }
        var home = userFolder?.TrimEnd('\\');
        if (!string.IsNullOrEmpty(home))
        {
            if (folder.Equals(home, StringComparison.OrdinalIgnoreCase))
            {
                return "in the user folder";
            }
            if (folder.StartsWith(home + "\\", StringComparison.OrdinalIgnoreCase))
            {
                return $"in {Folders(folder[(home.Length + 1)..])}";
            }
        }
        string place, inside;
        if (folder.StartsWith(@"\\", StringComparison.Ordinal))
        {
            var rest = folder[2..];
            var separator = rest.IndexOf('\\');
            (place, inside) = separator < 0 ? (rest, "") : (rest[..separator], rest[(separator + 1)..]);
        }
        else if (folder.Length >= 2 && folder[1] == ':')
        {
            (place, inside) = ($"drive {char.ToUpperInvariant(folder[0])}", folder[2..]);
        }
        else
        {
            return folder;
        }
        return Folders(inside) is { Length: > 0 } folders ? $"in {folders}, on {place}" : $"on {place}";
    }

    /// <summary>The folders of <paramref name="relative"/>, a path inside another, joined by ", ".</summary>
    private static string Folders(string relative) => string.Join(", ", relative.Split('\\', StringSplitOptions.RemoveEmptyEntries));

    /// <summary>The key that forgets what learning did for a Result, as the Mac's "⇧⌘⌫ Forget".</summary>
    public const string ForgetHint = "Ctrl+Shift+Delete Forget";

    /// <summary>
    /// The Key Hint for <paramref name="result"/>, whose <paramref name="actions"/>
    /// are what Ctrl+K lists for it (ADR 0004: they follow from the core's Kind),
    /// as on the Mac: what Enter does ("Enter Open"); "Ctrl+K Actions" when the
    /// list holds more than that; and, where the core marked it forgettable (a
    /// Pick for this Query, an Item listed with nothing typed, or a past Query
    /// offered as a Suggestion), <see cref="ForgetHint"/>; joined by " · ". Null
    /// for a notice that cannot be chosen. A Scope offered names Tab, which enters
    /// it from the field whether or not it is selected ("Tab Search in it").
    /// </summary>
    public static string? KeyHint(Result result, IReadOnlyList<ResultAction> actions)
    {
        if (actions is not [ResultAction.Choose, ..])
        {
            return null;
        }
        if (result.Kind == Kind.Scope)
        {
            return $"Tab {ResultActions.EnterWord(result)}";
        }
        List<string> keys = [$"Enter {ResultActions.EnterWord(result)}"];
        if (actions.Count > 1)
        {
            keys.Add("Ctrl+K Actions");
        }
        if (result.Forgettable)
        {
            keys.Add(ForgetHint);
        }
        return string.Join(" · ", keys);
    }

    /// <summary>
    /// The Key Hint the row of <paramref name="result"/> shows: only while it is
    /// <paramref name="selected"/>, or it is the Scope Tab would enter
    /// (<paramref name="tabEnters"/>); not while Ctrl is held and the rows show
    /// their shortcuts in its place (<paramref name="shortcutsShown"/>), nor while
    /// a Command asks before it runs (<paramref name="asking"/>) and says what
    /// Enter does under its question. Null otherwise.
    /// </summary>
    public static string? RowKeyHint(Result result, IReadOnlyList<ResultAction> actions, bool selected, bool shortcutsShown, bool asking, bool tabEnters = false) =>
        (selected || tabEnters) && !shortcutsShown && !asking ? KeyHint(result, actions) : null;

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
    public static string Announcement(Result result, int index, int results, bool answerInField, string? userFolder = null) =>
        answerInField && index == 0
            ? SpokenInField(result)
            : Spoken(result, RowPosition(index, answerInField), InlineAnswer.Rows(results, answerInField), userFolder: userFolder);

    /// <summary>What Narrator reads for the answer drawn in the field after the Query: the answer, its note, its Kind's label, where it is, and what Enter does.</summary>
    public static string SpokenInField(Result answer)
    {
        var note = answer.Note.Length > 0 ? $", {answer.Note}" : "";
        return $"{answer.Name}{note}, {KindLabel.For(answer.Kind)}, after the Query, Enter copies it";
    }

    /// <summary>
    /// What Narrator reads when <paramref name="result"/>, at <paramref name="index"/>
    /// of <paramref name="count"/> rows, is selected: its lead and name, the line
    /// under them, its Kind's label, where it is in the list, and the keys it
    /// takes: where learning put it, the key that forgets that; for a clipboard
    /// entry, the keys that paste it with its formatting, pin and delete it. For
    /// a file or folder, the line under the name is read as
    /// <see cref="SpokenFolder"/> says, not as its path.
    /// </summary>
    public static string Spoken(Result result, int index, int count, DateTimeOffset? now = null, string? userFolder = null)
    {
        var title = result.Lead.Length > 0 ? $"{result.Lead} {result.Name}" : Title(result);
        var line = result.Kind switch
        {
            Kind.File or Kind.Folder when !NamesGoneItem(result) => AfterKeyword(result, SpokenFolder(result.Locator, userFolder), ", "),
            // The line under it is its Kind's label, which is read anyway.
            Kind.Scope => null,
            _ => Subtitle(result, now),
        };
        var subtitle = line is not null ? $", {line}" : "";
        var keys = result.Forgettable ? ", Ctrl+Shift+Delete forgets it" : "";
        if (result.Kind == Kind.Scope)
        {
            keys = ", Tab searches in it";
        }
        if (result.Entry is { } entry)
        {
            var formatted = entry.Content == ContentKind.RichText ? ", Alt+Enter pastes it with its formatting" : "";
            keys = $"{formatted}, Ctrl+P {(entry.Pinned ? "unpins" : "pins")} it, Ctrl+Delete deletes it";
        }
        var kind = KindLabel.For(result.Kind);
        // Said once where the line under the name ends with it.
        var label = line?.EndsWith(" · " + kind, StringComparison.Ordinal) == true ? "" : $", {kind}";
        return $"{title}{subtitle}{label}, {index + 1} of {count}{keys}";
    }

    /// <summary>
    /// What the row of <paramref name="result"/> shows in place of its name and the
    /// line under it while it is the Command <paramref name="confirming"/>, asking
    /// before it runs: its question and what Enter and Esc do. Null otherwise.
    /// </summary>
    public static CommandConfirmation? Asking(Result result, Result? confirming) =>
        confirming is not null && confirming.IsSame(result) && SystemCommands.From(result) is SystemCommand command
            ? command.Confirmation()
            : null;

    /// <summary>
    /// The two lines the row of <paramref name="result"/> shows in place of its name
    /// and the line under it: what a Command asks before it runs, or, on the
    /// selected row, what could not be done with it and why. Null otherwise.
    /// </summary>
    public static CommandConfirmation? Saying(Result result, SearchModel model) =>
        model.Failure is { } failure && model.Selected?.IsSame(result) == true
            ? new CommandConfirmation(failure.What, failure.Why)
            : Asking(result, model.Confirming);

    /// <summary>What Narrator reads when a Command asks before it runs, or something failed.</summary>
    public static string SpokenAsking(CommandConfirmation asking) => $"{asking.Question}, {asking.Hint}";

    /// <summary>What Narrator reads when <paramref name="action"/>, at <paramref name="index"/> of <paramref name="count"/> in the list Ctrl+K opened, is selected: its words, its keys, and where it is.</summary>
    public static string SpokenAction(ResultAction action, Result result, int index, int count, bool showsPreview = false)
    {
        var keys = action.Shortcut() is string shortcut ? $", {shortcut}" : "";
        return $"{action.Title(result, showsPreview)}{keys}, {index + 1} of {count}";
    }

    /// <summary>What Narrator reads when <paramref name="app"/>, at <paramref name="index"/> of <paramref name="count"/> apps Open with lists, is selected.</summary>
    public static string SpokenApp(OpenWithApp app, int index, int count) =>
        $"{app.Name}{(app.IsDefault ? ", default" : "")}, {index + 1} of {count}";
}
