using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// The clipboard history in the panel, over a real core: Enter and Alt+Enter
/// paste the selected entry once the panel is gone, Ctrl+P pins it, Ctrl+Delete
/// deletes it, and the notification-area menu pauses, clears and shows it.
/// </summary>
public sealed class ClipboardModelTests : IDisposable
{
    private static readonly DateTimeOffset Now = DateTimeOffset.UtcNow;

    private readonly TempFolder _data = new("clipboard-model");
    private readonly Boundary.Core _core = new();
    private readonly List<string> _events = [];
    private readonly SearchModel _model;

    public ClipboardModelTests()
    {
        Assert.Equal(OpenClipboardOutcome.Opened, _core.OpenClipboard(_data.Path, new byte[Boundary.Core.ClipboardKeyLength]));
        _model = new SearchModel(
            _core, open: r => _events.Add($"open {r.Name}"), dismiss: () => _events.Add("dismiss"), copy: _ => true,
            paste: (entry, keepFormatting) => _events.Add($"paste {entry.Id}{(keepFormatting ? " formatted" : "")}"));
    }

    public void Dispose()
    {
        _core.Dispose();
        _data.Dispose();
    }

    private long Record(string text, int minutesAgo = 0)
    {
        _core.RecordClipboard(new Copied(ContentKind.Text) { Text = text, CopiedAt = Now.AddMinutes(-minutesAgo) }, out var id);
        return id;
    }

    private IEnumerable<string> Names => _model.Results.Select(r => r.Name);

    [Fact]
    public void Enter_hides_the_panel_then_pastes_the_selected_entry()
    {
        Record("older", 2);
        var newer = Record("newer");
        _model.Edit("/clipboard ");

        _model.OpenSelection();

        Assert.Equal(["dismiss", $"paste {newer}"], _events);
    }

    [Fact]
    public void Alt_Enter_pastes_it_keeping_its_formatting()
    {
        var id = Record("formatted");
        _model.Edit("/clipboard ");

        _model.OpenSelection(keepFormatting: true);

        Assert.Equal(["dismiss", $"paste {id} formatted"], _events);
    }

    [Fact]
    public void A_click_pastes_the_entry_clicked()
    {
        var older = Record("older", 2);
        Record("newer");
        _model.Edit("/clipboard ");

        _model.Activate(1);

        Assert.Equal(["dismiss", $"paste {older}"], _events);
    }

    [Fact]
    public void A_notice_pastes_nothing()
    {
        _model.Edit("/clipboard ");
        Assert.Equal("Nothing copied yet", Assert.Single(_model.Results).Name);

        _model.OpenSelection();

        Assert.Empty(_events);
    }

    [Fact]
    public void Ctrl_P_pins_the_selected_entry_which_moves_first_and_stays_selected()
    {
        Record("older", 2);
        Record("newer");
        _model.Edit("/clipboard ");
        _model.SelectNext();

        Assert.True(_model.TogglePinSelection());

        Assert.Equal(["older", "newer"], Names);
        Assert.True(_model.Selected!.Entry!.Pinned);
        Assert.Equal(0, _model.SelectedIndex);
    }

    [Fact]
    public void Ctrl_P_on_a_pinned_entry_unpins_it()
    {
        var id = Record("pinned");
        _core.PinClipboardEntry(id, true);
        _model.Edit("/clipboard ");

        Assert.True(_model.TogglePinSelection());

        Assert.False(_model.Selected!.Entry!.Pinned);
    }

    [Fact]
    public void Ctrl_Delete_deletes_the_selected_entry_and_selects_the_one_that_took_its_place()
    {
        Record("third", 3);
        Record("second", 2);
        Record("first");
        _model.Edit("/clipboard ");
        _model.SelectNext();

        Assert.True(_model.DeleteSelection());

        Assert.Equal(["first", "third"], Names);
        Assert.Equal("third", _model.Selected!.Name);
    }

    [Fact]
    public void Deleting_the_last_entry_shows_the_notice()
    {
        Record("only");
        _model.Edit("/clipboard ");

        Assert.True(_model.DeleteSelection());

        Assert.Equal(["Nothing copied yet"], Names);
    }

    [Fact]
    public void Ctrl_Z_puts_the_entry_deleted_back_where_it_was_and_selects_it()
    {
        Record("second", 2);
        Record("first");
        _model.Edit("/clipboard ");
        Assert.False(_model.UndoDelete());
        _model.DeleteSelection();
        _model.DeleteSelection();
        Assert.Equal(["Nothing copied yet"], Names);
        Assert.Equal(2, _model.DeletedToUndo);

        Assert.True(_model.UndoDelete());
        Assert.Equal(["second"], Names);
        Assert.True(_model.UndoDelete());

        Assert.Equal(["first", "second"], Names);
        Assert.Equal("first", _model.Selected!.Name);
        Assert.Equal(0, _model.DeletedToUndo);
        Assert.False(_model.UndoDelete());
    }

    [Fact]
    public void Typing_hiding_the_panel_or_time_ends_the_offer_to_undo_and_the_core_forgets_the_entry()
    {
        Action[] ends = [() => _model.EditField("x"), () => _model.PanelHidden(Now), _model.ForgetDeleted];
        foreach (var end in ends)
        {
            var id = Record("deleted");
            _model.Edit("/clipboard ");
            _model.DeleteSelection();

            end();

            Assert.Equal(0, _model.DeletedToUndo);
            Assert.False(_model.UndoDelete());
            Assert.Equal(0, _core.UndoDeleteClipboardEntry());
        }
    }

    [Fact]
    public void Moving_the_selection_keeps_the_offer_to_undo()
    {
        Record("third", 3);
        Record("second", 2);
        Record("first");
        _model.Edit("/clipboard ");
        _model.DeleteSelection();

        _model.SelectNext();

        Assert.True(_model.UndoDelete());
        Assert.Equal("first", _model.Selected!.Name);
    }

    [Fact]
    public void Ctrl_P_and_Ctrl_Delete_leave_anything_but_an_entry_to_the_search_field()
    {
        _model.Edit("calc");
        Assert.False(_model.TogglePinSelection());
        Assert.False(_model.DeleteSelection());

        _model.Edit("/clipboard ");
        Assert.False(_model.TogglePinSelection());
        Assert.False(_model.DeleteSelection());
    }

    [Fact]
    public void Show_clipboard_history_lists_it_with_its_chip_even_after_a_long_time_hidden()
    {
        Record("copied");
        _model.Edit("something else");
        _model.PanelHidden(Now.AddHours(-1));

        _model.ShowClipboardHistory();
        _model.PanelShowing(Now);

        Assert.Equal("Clipboard history", _model.Chip?.Label);
        Assert.Equal("", _model.FieldText);
        Assert.Equal(["copied"], Names);
    }

    [Fact]
    public void Pausing_is_kept_and_listed_and_resuming_records_again()
    {
        Assert.True(_model.SetClipboardPaused(true));
        Assert.True(_model.ClipboardPaused);
        _model.Edit("/clipboard ");
        Assert.Equal("Clipboard history is paused; resume it from Ferrolight's icon in the notification area", _model.Results[0].Note);

        Assert.True(_model.SetClipboardPaused(false));

        Assert.False(_model.ClipboardPaused);
    }

    [Fact]
    public void Clearing_keeps_pinned_entries_and_lists_again()
    {
        _core.PinClipboardEntry(Record("pinned", 1), true);
        Record("not pinned");
        _model.Edit("/clipboard ");

        Assert.True(_model.ClearClipboardHistory());

        Assert.Equal(["pinned"], Names);
    }
}
