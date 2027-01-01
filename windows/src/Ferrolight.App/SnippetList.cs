using Ferrolight.Boundary;
using Ferrolight.Shell;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation;
using Microsoft.UI.Xaml.Controls;

namespace Ferrolight.App;

/// <summary>
/// The Snippets in the settings window (ADR 0021), as on the Mac, each with its name,
/// text, Keyword and hotkey. One is removed at once, and Undo is in its place until the
/// list changes or the window closes.
/// </summary>
internal sealed class SnippetList : FormList
{
    private readonly TextBox _name, _text, _keyword;
    /// <summary>The name last saved here, as the list is in the order of names.</summary>
    private string? _saved;

    public SnippetList(SettingsModel model)
        : base(model, SettingKeys.Snippets, "No Snippets yet. Add one here, or save something from the clipboard history.", AddButton(model))
    {
        _name = Field("Such as Address");
        _text = Field("");
        _text.AcceptsReturn = true;
        _text.TextWrapping = TextWrapping.Wrap;
        // About six lines; the rest scrolls, so the form fits the window.
        _text.Height = 124;
        ScrollViewer.SetVerticalScrollBarVisibility(_text, ScrollBarVisibility.Auto);
        _keyword = Field("Such as addr");
        MakeForm(
            SettingsWindow.Row("Name", _name),
            SettingsWindow.Row("Text", new StackPanel
            {
                Spacing = 4,
                Children = { _text, Ui.Words("{date}, {time}, {isodate} and {clipboard} are filled in when you paste it. settings.toml keeps the text as it is, so don't put passwords here.", secondary: true, size: 12) },
            }),
            SettingsWindow.Row("Keyword", _keyword));
        // Its row names what the text is in, not the field itself.
        AutomationProperties.SetName(_text, "Text");
    }

    private static Button AddButton(SettingsModel model)
    {
        var add = new Button { Content = "Add snippet…" };
        add.Click += (_, _) => model.AddSnippet();
        return add;
    }

    /// <summary>The text typed; the field ends its lines with a carriage return alone.</summary>
    private string Text => _text.Text.ReplaceLineEndings("\n");

    /// <summary>What the form holds, null while it is not shown; for the checks.</summary>
    internal Snippet? Typed => IsFormShown ? new Snippet(_name.Text, Text, _keyword.Text, Model.FormHotKey) : null;

    /// <summary>The Snippets, with the one just removed where it was.</summary>
    private List<(Snippet Snippet, bool IsRemoved)> Listed
    {
        get
        {
            var listed = Model.Settings.Snippets.Select(snippet => (snippet, false)).ToList();
            if (Model.RemovedSnippet is { } removed)
            {
                listed.Insert(removed.At, (removed.Snippet, true));
            }
            return listed;
        }
    }

    protected override IReadOnlyList<ListRow> Rows => Listed.Select(listed => listed.IsRemoved
        ? new ListRow(Glyphs.For(Kind.Snippet), listed.Snippet.Name, "", "", IsRemoved: true)
        : new ListRow(Glyphs.For(Kind.Snippet), listed.Snippet.Name,
            Details(listed.Snippet.Keyword, listed.Snippet.Hotkey, string.Join(' ', listed.Snippet.Text.Split((char[]?)null, StringSplitOptions.RemoveEmptyEntries))),
            Model.ItemHotKeyProblem(listed.Snippet.Hotkey) ?? "")).ToArray();

    protected override object? Editing => Model.SnippetEdit;

    protected override int EditingAt => Model.SnippetEdit?.SavedName is string name
        ? Listed.FindIndex(listed => !listed.IsRemoved && listed.Snippet.Name == name)
        : Listed.Count;

    protected override TextBox First => Model.SnippetEdit?.AtKeyword == true ? _keyword : _name;

    protected override int RowAfter(int formAt) =>
        Listed.FindIndex(listed => !listed.IsRemoved && listed.Snippet.Name == _saved) is var at and >= 0 ? at : formAt;

    protected override void Fill()
    {
        _saved = null;
        var snippet = Model.SnippetEdit!.Snippet;
        (_name.Text, _text.Text, _keyword.Text) = (snippet.Name, snippet.Text, snippet.Keyword);
    }

    protected override void Edit(int at) => Model.EditSnippet(Listed[at].Snippet.Name);

    protected override void Remove(int at) => Model.RemoveSnippet(Listed[at].Snippet.Name);

    protected override void Undo() => Model.UndoRemoveSnippet();

    protected override void Save()
    {
        _saved = _name.Text.Trim();
        Model.SaveSnippet(new Snippet(_name.Text, Text, _keyword.Text));
    }

    protected override void Cancel()
    {
        // After a save the core refused, it goes back to the row it was opened from.
        _saved = null;
        Model.CancelSnippet();
    }
}
