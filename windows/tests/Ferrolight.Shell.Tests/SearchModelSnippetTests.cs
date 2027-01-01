using System.Globalization;
using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// Choosing a Snippet (ADR 0021), over a real core: filled in and pasted once the panel
/// is gone, with Enter or its hotkey, copied or changed from the list Ctrl+K opens. The
/// clipboard, pasting and Settings are stand-ins that record what they were asked.
/// </summary>
public sealed class SearchModelSnippetTests : IDisposable
{
    private readonly TempFolder _data = new("snippet-model");
    private readonly Boundary.Core _core = new();
    private readonly SearchModel _model;
    private readonly List<string> _events = [], _said = [];
    private string? _clipboard;
    private bool _takes = true;

    public SearchModelSnippetTests()
    {
        Assert.True(_core.SetDataDirectory(_data.Path));
        foreach (var snippet in new Snippet[] { new("Address", "12 Example Street\nKathmandu", "addr", "F9"), new("Log", "{isodate} {time}, {date}"), new("Reply", "> {clipboard}\n{date}", "", "F8") })
        {
            Assert.Equal(SetSettingOutcome.Saved, _core.ChangeSnippet(null, snippet));
        }
        _model = new SearchModel(
            _core, open: _ => _events.Add("open"), dismiss: () => _events.Add("dismiss"),
            copy: text =>
            {
                _events.Add($"copy {text}");
                return _takes;
            },
            actions: new SystemActions
            {
                PasteSnippet = text =>
                {
                    _events.Add($"paste {text}");
                    return _takes;
                },
                ClipboardText = () =>
                {
                    _events.Add("read");
                    return _clipboard;
                },
                EditSnippet = (name, atKeyword) => _events.Add($"edit {name}{(atKeyword ? " keyword" : "")}"),
                SaveAsSnippet = text => _events.Add($"save {text}"),
                Now = () => new DateTimeOffset(2027, 1, 1, 15, 5, 0, TimeSpan.Zero),
                Culture = () => CultureInfo.InvariantCulture,
            });
        _model.Copied += _said.Add;
        _model.Failed += () => _events.Add("failed");
    }

    public void Dispose()
    {
        _core.Dispose();
        _data.Dispose();
    }

    private string[] Used => _core.Search("", 5).Select(result => result.Name).ToArray();

    private void Choose(ResultAction action)
    {
        Assert.True(_model.ToggleActions());
        _model.ChooseEntry(_model.ActionList!.Actions.ToList().IndexOf(action));
    }

    [Fact]
    public void Enter_hides_the_panel_and_pastes_it_filled_in_and_that_is_learned_by_its_name()
    {
        _model.Edit("log");
        _model.OpenSelection();

        Assert.Equal(["dismiss", "paste 2027-01-01 15:05, 1 Jan 2027"], _events);
        Assert.Equal(["Log"], Used);
        Assert.True(_core.Search("log", 5)[0].Forgettable);
    }

    [Fact]
    public void The_clipboard_is_read_only_for_a_snippet_that_asks_for_it()
    {
        _clipboard = "copied {date}";
        _model.Edit("reply");
        _model.OpenSelection();

        Assert.Equal(["read", "dismiss", "paste > copied {date}\n1 Jan 2027"], _events);
    }

    [Theory]
    [InlineData(null)]
    [InlineData("")]
    public void With_no_text_on_the_clipboard_nothing_is_pasted_or_learned_and_its_row_says_so(string? clipboard)
    {
        _clipboard = clipboard;
        _model.Edit("reply");
        _model.OpenSelection();

        Assert.Equal(["read", "failed"], _events);
        Assert.Equal(new ActionFailure("No text on the clipboard", "This Snippet pastes what you copied last. Copy some text first"), _model.Failure);
        Assert.Equal("No text on the clipboard", ResultText.Saying(_model.Selected!, _model)?.Question);
        Assert.Empty(Used);

        Choose(ResultAction.CopyText);
        Assert.Equal(["read", "failed", "read", "failed"], _events);
        Assert.NotNull(_model.Failure);
    }

    [Fact]
    public void One_that_could_not_be_put_on_the_clipboard_says_so_in_the_panel_and_is_not_learned()
    {
        _takes = false;
        _model.Edit("address");
        _model.OpenSelection();
        Assert.Equal(["dismiss", "paste 12 Example Street\nKathmandu", "failed"], _events);
        Assert.Equal(ActionFailure.NotPasted, _model.Failure);

        _model.Press(_core.Pressed("F9")!);
        Assert.Equal("failed", _events[^1]);
        Assert.Equal(ActionFailure.NotPasted, _model.Failure);
        Assert.Equal("Address", Assert.Single(_model.Results).Name);

        Choose(ResultAction.CopyText);
        Assert.Equal("Couldn't copy Address", _model.Failure?.What);
        Assert.Empty(_said);
        Assert.Empty(Used);
    }

    [Fact]
    public void Its_hotkey_pastes_it_without_the_panel_and_leaves_the_query_kept()
    {
        _model.Edit("log");

        _model.Press(_core.Pressed("F9")!);

        Assert.Equal(["dismiss", "paste 12 Example Street\nKathmandu"], _events);
        Assert.Equal("log", _model.Query);
        Assert.Equal(["Address"], Used);
        Assert.False(_core.Search("address", 5)[0].Forgettable, "nothing was typed to learn from");
    }

    [Fact]
    public void Its_hotkey_with_no_text_on_the_clipboard_shows_it_alone_saying_so()
    {
        _model.Press(_core.Pressed("F8")!);

        Assert.Equal(["read", "failed"], _events);
        Assert.Equal("Reply", Assert.Single(_model.Results).Name);
        // As the panel does as it is shown.
        _model.PanelShowing(DateTimeOffset.Now);
        Assert.Equal("No text on the clipboard", _model.Failure?.What);
        Assert.Empty(Used);
    }

    [Fact]
    public void Copied_from_the_list_it_has_the_line_ends_of_windows_and_only_its_name_is_said()
    {
        _model.Edit("address");
        Choose(ResultAction.CopyText);

        Assert.Equal(["copy 12 Example Street\r\nKathmandu", "dismiss"], _events);
        Assert.Equal(["Address"], _said);
        Assert.Equal(["Address"], Used);
    }

    [Fact]
    public void Its_form_opens_in_settings_at_its_keyword_or_at_its_start()
    {
        _model.Edit("address");
        Choose(ResultAction.SetKeys);
        Choose(ResultAction.EditInSettings);

        Assert.Equal(["dismiss", "edit Address keyword", "dismiss", "edit Address"], _events);
    }

    [Fact]
    public void One_removed_since_it_was_listed_says_so()
    {
        _model.Edit("address");
        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeSnippet("Address", null));

        _model.OpenSelection();

        Assert.Equal(["failed"], _events);
        Assert.Equal(new ActionFailure("Couldn't find Address", "It was removed from Settings"), _model.Failure);
    }

    [Fact]
    public void The_preview_fills_in_the_date_and_leaves_the_clipboard_as_written_without_reading_it()
    {
        _model.Edit("reply");

        Assert.Equal("> {clipboard}\n1 Jan 2027", _model.SnippetText(_model.Selected!));
        Assert.Empty(_events);
    }

    [Fact]
    public void A_copied_text_is_saved_as_a_snippet_from_its_list()
    {
        Assert.Equal(OpenClipboardOutcome.Opened, _core.OpenClipboard(_data.Path, new byte[Boundary.Core.ClipboardKeyLength]));
        _core.RecordClipboard(new Copied(ContentKind.Text) { Text = "#F5A524", CopiedAt = DateTimeOffset.UtcNow }, out _);
        _model.Edit("/clipboard ");

        Choose(ResultAction.SaveAsSnippet);

        Assert.Equal(["dismiss", "save #F5A524"], _events);
    }

    [Fact]
    public void A_copied_text_deleted_since_it_was_listed_says_so_on_its_row()
    {
        Assert.Equal(OpenClipboardOutcome.Opened, _core.OpenClipboard(_data.Path, new byte[Boundary.Core.ClipboardKeyLength]));
        _core.RecordClipboard(new Copied(ContentKind.Text) { Text = "copied", CopiedAt = DateTimeOffset.UtcNow }, out var id);
        _model.Edit("/clipboard ");
        Assert.True(_core.DeleteClipboardEntry(id));

        Choose(ResultAction.SaveAsSnippet);

        Assert.Equal(["failed"], _events);
        Assert.Equal(ActionFailure.EntryNotSaved, _model.Failure);
    }
}
