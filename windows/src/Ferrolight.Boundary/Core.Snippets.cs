using System.Text;
using Ferrolight.Boundary.Interop;

namespace Ferrolight.Boundary;

/// <summary>
/// A Snippet of the settings (ADR 0021): the name shown and searched for, which no
/// other has, the text it pastes with its placeholders as written, its line ends each
/// one line feed, the one word that finds it at once and the keys that paste it into
/// any app, each empty for none.
/// </summary>
public sealed record Snippet(string Name, string Text, string Keyword = "", string Hotkey = "")
{
    /// <summary>Its name alone: its text is never written to a log.</summary>
    public override string ToString() => $"Snippet {Name}";
}

/// <summary>
/// What the placeholders of a Snippet are filled in with: the date and the time as
/// Windows writes them, the date as "2027-01-01", and the text on the clipboard, null
/// to leave <c>{clipboard}</c> as written.
/// </summary>
public sealed record Filling(string Date, string Time, string IsoDate, string? Clipboard = null);

/// <summary>A Snippet's text, filled in, and whether it has <c>{clipboard}</c> in it, filled in or not.</summary>
public sealed record FilledSnippet(string Text, bool AsksForClipboard);

/// <summary>The Snippets: listed, changed, and filled in to paste.</summary>
public sealed unsafe partial class Core
{
    /// <summary>The Snippets, in the order of their names. None without a data folder.</summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public IReadOnlyList<Snippet> Snippets() =>
        WithSettings<IReadOnlyList<Snippet>>([], settings =>
        {
            var snippets = new List<Snippet>();
            var count = Native.ferrolight_settings_snippet_count(settings);
            for (nuint i = 0; i < count; i++)
            {
                FerrolightSnippet snippet;
                if (Native.ferrolight_settings_snippet(settings, i, &snippet))
                {
                    snippets.Add(new Snippet(
                        Utf8.Read(snippet.name, snippet.name_len),
                        Utf8.Read(snippet.text, snippet.text_len),
                        Utf8.Read(snippet.keyword, snippet.keyword_len),
                        Utf8.Read(snippet.hotkey, snippet.hotkey_len)));
                }
            }
            return snippets;
        });

    /// <summary>
    /// Changes the one of <see cref="Snippets"/> called <paramref name="name"/> to
    /// <paramref name="snippet"/>, or removes it for null; with no name, adds
    /// <paramref name="snippet"/>. Its text may have any line ends. When it is refused,
    /// <see cref="SettingsRefusal"/> says why. Writes a small file.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public SetSettingOutcome ChangeSnippet(string? name, Snippet? snippet)
    {
        var was = Encoding.UTF8.GetBytes(name ?? "");
        var called = Encoding.UTF8.GetBytes(snippet?.Name ?? "");
        var text = Encoding.UTF8.GetBytes(snippet?.Text ?? "");
        var keyword = Encoding.UTF8.GetBytes(snippet?.Keyword ?? "");
        var hotkey = Encoding.UTF8.GetBytes(snippet?.Hotkey ?? "");
        using var core = Hold();
        fixed (byte* wasStart = was)
        fixed (byte* calledStart = called)
        fixed (byte* textStart = text)
        fixed (byte* keywordStart = keyword)
        fixed (byte* hotkeyStart = hotkey)
        {
            var given = new FerrolightSnippet
            {
                name = calledStart,
                name_len = (nuint)called.Length,
                text = textStart,
                text_len = (nuint)text.Length,
                keyword = keywordStart,
                keyword_len = (nuint)keyword.Length,
                hotkey = hotkeyStart,
                hotkey_len = (nuint)hotkey.Length,
            };
            return (SetSettingOutcome)Native.ferrolight_core_change_snippet(core.Pointer, wasStart, (nuint)was.Length, snippet is null ? null : &given);
        }
    }

    /// <summary>
    /// The text of the Snippet called <paramref name="name"/> with its placeholders
    /// filled in; null if there is no such Snippet. Ask first with no clipboard text,
    /// and read the clipboard only when it asks for it. Never write the text to a log.
    /// </summary>
    /// <exception cref="ObjectDisposedException">The core was disposed.</exception>
    public FilledSnippet? FillSnippet(string name, Filling filling)
    {
        var called = Encoding.UTF8.GetBytes(name);
        var date = Encoding.UTF8.GetBytes(filling.Date);
        var time = Encoding.UTF8.GetBytes(filling.Time);
        var isoDate = Encoding.UTF8.GetBytes(filling.IsoDate);
        // A byte more than its text, as an empty array is pinned at null, which would leave {clipboard} as written.
        var clipboard = filling.Clipboard is { } copied ? Encoding.UTF8.GetBytes(copied + "\0") : null;
        FerrolightSnippetText* filled;
        using (var core = Hold())
        fixed (byte* calledStart = called)
        fixed (byte* dateStart = date)
        fixed (byte* timeStart = time)
        fixed (byte* isoDateStart = isoDate)
        fixed (byte* clipboardStart = clipboard)
        {
            var given = new FerrolightFilling
            {
                date = dateStart,
                date_len = (nuint)date.Length,
                time = timeStart,
                time_len = (nuint)time.Length,
                iso_date = isoDateStart,
                iso_date_len = (nuint)isoDate.Length,
                clipboard = clipboardStart,
                clipboard_len = clipboard is null ? 0 : (nuint)clipboard.Length - 1,
            };
            filled = Native.ferrolight_core_fill_snippet(core.Pointer, calledStart, (nuint)called.Length, &given);
        }
        if (filled == null)
        {
            return null;
        }
        try
        {
            nuint length;
            var text = Native.ferrolight_snippet_text(filled, &length);
            return new FilledSnippet(Utf8.Read(text, length), Native.ferrolight_snippet_text_asks_for_clipboard(filled));
        }
        finally
        {
            Native.ferrolight_snippet_text_free(filled);
        }
    }
}
