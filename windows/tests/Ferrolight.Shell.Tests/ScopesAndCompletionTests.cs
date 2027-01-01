using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// The Scope shown before the field, the field's text after it, Backspace and Tab, over
/// a real core, as the Mac's SearchModelTests for Scopes and Completion.
/// </summary>
public sealed class ScopesAndCompletionTests : IDisposable
{
    private readonly Boundary.Core _core = new();
    private readonly TempFolder _data = new("scopes");
    private readonly List<Result> _opened = [];
    private int _dismissed;
    private readonly SearchModel _model;

    public ScopesAndCompletionTests()
    {
        _core.ReplaceItems(Kind.App,
        [
            new Item("Calculator", @"C:\Windows\System32\calc.exe"),
            new Item("Terminal", "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"),
            new Item("Paint", @"C:\Windows\System32\mspaint.exe"),
        ]);
        _core.ReplaceItems(Kind.Settings, SettingsPages.Items);
        Assert.True(_core.SetDataDirectory(_data.Path));
        _model = new SearchModel(_core, _opened.Add, () => _dismissed++, _ => true);
    }

    public void Dispose()
    {
        _core.Dispose();
        _data.Dispose();
    }

    /// <summary>Chooses Terminal for "term", so the core then completes "ter" and suggests "term".</summary>
    private void ChooseTerminal()
    {
        _model.Edit("term");
        Assert.Equal("Terminal", _model.Selected?.Name);
        _model.OpenSelection();
    }

    [Fact]
    public void A_scope_ended_by_a_space_is_a_chip_and_the_field_holds_the_words_after_it()
    {
        _model.Edit("/settings blue");

        Assert.Equal(new ChosenScope("Settings pages", "/settings "), _model.Chip);
        Assert.Equal("blue", _model.FieldText);
        Assert.Equal("/settings blue", _model.Query);
        Assert.Equal("Bluetooth & devices", _model.Results[0].Name);
    }

    [Theory]
    [InlineData("/usr/local")]
    [InlineData("/a")]
    [InlineData("/")]
    public void A_path_or_several_scopes_make_no_chip(string query)
    {
        _model.Edit(query);

        Assert.Null(_model.Chip);
        Assert.Equal(query, _model.FieldText);
    }

    [Fact]
    public void A_space_after_letters_that_fit_several_scopes_takes_the_first()
    {
        _model.EditField("/f ");

        Assert.Equal("Files", _model.Chip?.Label);
        Assert.Equal("", _model.FieldText);
    }

    [Fact]
    public void A_slash_alone_offers_every_scope()
    {
        _model.EditField("/");

        Assert.Equal(
            ["Apps", "Files", "Folders", "Documents", "Images", "Videos", "Audio", "Settings pages", "Quicklinks", "Snippets", "Open windows", "Clipboard history"],
            _model.Results.Take(12).Select(r => r.Name));
        Assert.All(_model.Results.Take(12), r => Assert.Equal(Kind.Scope, r.Kind));
        Assert.Equal(0, _model.SelectedIndex);
    }

    [Fact]
    public void Letters_that_begin_a_scopes_name_offer_it_first_and_leave_the_text_alone()
    {
        _model.EditField("term");
        Assert.DoesNotContain(_model.Results, r => r.Kind == Kind.Scope);

        _model.EditField("clip");

        Assert.Null(_model.Chip);
        Assert.Equal("clip", _model.FieldText);
        Assert.Equal(("Clipboard history", Kind.Scope), (_model.Results[0].Name, _model.Results[0].Kind));
        Assert.Equal("board", _model.Completion);
    }

    [Fact]
    public void Tab_enters_the_scope_offered_and_backspace_puts_back_what_was_typed()
    {
        _model.EditField("clip");

        Assert.True(_model.EnterScope());

        Assert.Equal("Clipboard history", _model.Chip?.Label);
        Assert.Equal("", _model.FieldText);
        Assert.DoesNotContain(_model.Results, r => r.Kind == Kind.Scope);
        Assert.Equal(0, _dismissed);

        Assert.True(_model.RemoveScope());
        Assert.Null(_model.Chip);
        Assert.Equal("clip", _model.Query);

        Assert.True(_model.EnterScope());
        _model.EditField("inv");
        Assert.True(_model.RemoveScope());
        Assert.Equal("clip inv", _model.Query);
    }

    [Fact]
    public void Esc_in_a_scope_goes_back_to_what_was_typed_then_closes_the_panel()
    {
        _model.EditField("clip");
        _model.EnterScope();
        _model.EditField("inv");

        _model.Cancel();
        Assert.Equal("clip", _model.Query);
        Assert.Null(_model.Chip);
        Assert.Equal(0, _dismissed);

        _model.Cancel();
        Assert.Equal(1, _dismissed);
    }

    [Fact]
    public void Esc_closes_the_panel_when_the_scope_was_not_typed()
    {
        _model.EditField("clip");
        _model.EnterScope();
        _model.Edit("clip");
        Assert.False(_model.ShowsClipboardHistory);
        _model.ShowClipboardHistory();
        Assert.True(_model.ShowsClipboardHistory);

        _model.Cancel();

        Assert.Equal(1, _dismissed);
    }

    [Fact]
    public void A_result_that_fits_is_selected_under_the_scope_offered_and_enter_opens_it()
    {
        _core.ReplaceItems(Kind.App, [new Item("Clipchamp", @"C:\Clipchamp.exe")]);
        _model.EditField("clip");

        Assert.Equal("Clipchamp", _model.Selected?.Name);
        Assert.Equal("Clipboard history", _model.ScopeForTab?.Name);

        _model.OpenSelection();
        Assert.Equal("Clipchamp", Assert.Single(_opened).Name);
    }

    [Fact]
    public void With_nothing_better_found_the_scope_is_selected_and_enter_enters_it()
    {
        // Windows has a settings page named Clipboard, which Enter would open.
        _core.ReplaceItems(Kind.Settings, []);
        _model.EditField("clip");
        Assert.Equal(Kind.Scope, _model.Selected?.Kind);

        _model.OpenSelection();

        Assert.Equal("Clipboard history", _model.Chip?.Label);
        Assert.Equal(0, _dismissed);
        Assert.Empty(_opened);
    }

    [Fact]
    public void Tab_enters_the_scope_selected_with_the_arrows()
    {
        _model.EditField("/");
        _model.SelectNext();
        Assert.Equal("Files", _model.ScopeForTab?.Name);

        Assert.True(_model.EnterScope());

        Assert.Equal("Files", _model.Chip?.Label);
        _model.EditField("rep");
        Assert.True(_model.RemoveScope());
        // "/" only named the Scope, so the words stand alone.
        Assert.Equal("rep", _model.Query);
    }

    [Fact]
    public void Tab_enters_nothing_when_no_scope_is_offered()
    {
        _model.EditField("term");

        Assert.Null(_model.ScopeForTab);
        Assert.False(_model.EnterScope());
        Assert.Equal("term", _model.Query);
    }

    [Fact]
    public void Asked_again_after_the_selected_result_went_the_scope_is_not_selected_over_what_is_found()
    {
        _core.ReplaceItems(Kind.App, [new Item("Clipchamp", @"C:\Clipchamp.exe"), new Item("Clip Studio", @"C:\ClipStudio.exe")]);
        _model.EditField("clip");
        var selected = _model.Selected!.Name;

        _core.ReplaceItems(Kind.App, [selected == "Clipchamp" ? new Item("Clip Studio", @"C:\ClipStudio.exe") : new Item("Clipchamp", @"C:\Clipchamp.exe")]);
        _model.Refresh();

        Assert.Equal(Kind.App, _model.Selected?.Kind);
    }

    [Theory]
    [InlineData("/sett")]
    [InlineData("/settings")]
    public void Letters_that_choose_a_scope_stay_in_the_field_until_a_space(string query)
    {
        _model.EditField(query);

        Assert.Null(_model.Chip);
        Assert.Equal(query, _model.FieldText);
        Assert.Equal("Settings pages", _model.ScopeForTab?.Name);

        _model.EditField(query + " ");

        Assert.Equal(new ChosenScope("Settings pages", query + " "), _model.Chip);
        Assert.Equal("", _model.FieldText);
    }

    [Fact]
    public void Typing_another_space_after_a_scope_keeps_the_chip_and_the_empty_field()
    {
        _model.EditField("/ap ");
        Assert.Equal("Apps", _model.Chip?.Label);

        _model.EditField(" ");

        Assert.Equal("Apps", _model.Chip?.Label);
        Assert.Equal("", _model.FieldText);
        Assert.Equal("/ap  ", _model.Query);
    }

    [Fact]
    public void Backspace_after_a_scope_typed_with_a_slash_puts_its_letters_back()
    {
        _model.EditField("/ap ");

        Assert.True(_model.RemoveScope());

        Assert.Equal("/ap", _model.Query);
        Assert.Null(_model.Chip);
        Assert.Equal("/ap", _model.FieldText);
    }

    [Fact]
    public void Editing_the_field_keeps_the_chip()
    {
        _model.Edit("/app ");

        _model.EditField("pa");

        Assert.Equal("/app pa", _model.Query);
        Assert.Equal("Apps", _model.Chip?.Label);
        Assert.Equal("pa", _model.FieldText);
        Assert.Equal("Paint", _model.Results[0].Name);
    }

    [Fact]
    public void Editing_the_field_without_a_chip_types_the_whole_query()
    {
        _model.EditField("calc");

        Assert.Equal("calc", _model.Query);
        Assert.Equal("Calculator", _model.Results[0].Name);
    }

    [Fact]
    public void Removing_the_scope_keeps_the_words_typed_after_it()
    {
        _model.Edit("/settings blue");

        Assert.True(_model.RemoveScope());

        Assert.Null(_model.Chip);
        Assert.Equal("blue", _model.Query);
        Assert.Equal("blue", _model.FieldText);
    }

    [Fact]
    public void Removing_the_scope_does_nothing_without_a_chip()
    {
        _model.Edit("/usr");

        Assert.False(_model.RemoveScope());

        Assert.Equal("/usr", _model.Query);
    }

    [Fact]
    public void Choosing_a_scope_offered_enters_it_and_keeps_the_panel()
    {
        _model.Edit("/f");
        Assert.Equal(["Files", "Folders"], _model.Results.Take(2).Select(r => r.Name));
        Assert.All(_model.Results.Take(2), r => Assert.Equal(Kind.Scope, r.Kind));

        _model.OpenSelection();

        Assert.Equal("Files", _model.Chip?.Label);
        Assert.Equal("", _model.FieldText);
        Assert.Equal(0, _dismissed);
    }

    [Fact]
    public void Tab_types_the_completion_of_a_query_whose_first_result_was_chosen_before()
    {
        _model.Edit("ter");
        Assert.Equal("", _model.Completion);
        Assert.False(_model.AcceptCompletion());
        ChooseTerminal();

        _model.Edit("ter");
        Assert.Equal("minal", _model.Completion);

        Assert.True(_model.AcceptCompletion());

        Assert.Equal("terminal", _model.Query);
        Assert.Equal("", _model.Completion);
        Assert.Equal("Terminal", _model.Selected?.Name);
    }

    [Fact]
    public void The_completion_within_a_scope_finishes_the_words_after_the_chip()
    {
        ChooseTerminal();
        _model.Edit("/app ter");

        Assert.Equal("minal", _model.Completion);
        Assert.True(_model.AcceptCompletion());

        Assert.Equal("/app terminal", _model.Query);
        Assert.Equal("Apps", _model.Chip?.Label);
        Assert.Equal("terminal", _model.FieldText);
    }

    [Fact]
    public void A_past_query_is_suggested_and_the_history_can_be_paused_and_cleared()
    {
        ChooseTerminal();
        _model.Edit("te");
        Assert.Contains(_model.Results, r => r.Kind == Kind.Suggestion && r.Name == "term");

        Assert.False(_model.QueryHistoryPaused);
        Assert.True(_model.SetQueryHistoryPaused(true));
        Assert.True(_model.QueryHistoryPaused);

        Assert.True(_model.ClearQueryHistory());

        Assert.DoesNotContain(_model.Results, r => r.Kind == Kind.Suggestion);
        Assert.Equal("te", _model.Query);
    }

    [Fact]
    public void A_query_chosen_while_the_history_is_paused_is_not_suggested()
    {
        Assert.True(_model.SetQueryHistoryPaused(true));

        ChooseTerminal();
        _model.Edit("te");

        Assert.DoesNotContain(_model.Results, r => r.Kind == Kind.Suggestion);
    }

    [Fact]
    public void Clearing_the_history_while_it_is_paused_keeps_it_paused()
    {
        Assert.True(_model.SetQueryHistoryPaused(true));

        Assert.True(_model.ClearQueryHistory());

        Assert.True(_model.QueryHistoryPaused);
    }

    [Fact]
    public void Reopened_with_a_scope_the_whole_query_is_written_out_so_typing_replaces_it()
    {
        _model.Edit("/settings blue");
        var hidden = DateTimeOffset.Now;
        _model.PanelHidden(hidden);

        _model.PanelShowing(hidden + TimeSpan.FromSeconds(10));

        Assert.True(_model.ScopeIsWritten);
        Assert.Null(_model.Chip);
        Assert.Equal("/settings blue", _model.FieldText);
        Assert.Equal("Bluetooth & devices", _model.Results[0].Name);

        _model.EditField("calc");

        Assert.Equal("calc", _model.Query);
        Assert.False(_model.ScopeIsWritten);
    }

    [Fact]
    public void Reopened_with_a_scope_and_edited_it_becomes_a_chip_again()
    {
        _model.Edit("/settings blue");
        var hidden = DateTimeOffset.Now;
        _model.PanelHidden(hidden);
        _model.PanelShowing(hidden + TimeSpan.FromSeconds(10));

        _model.EditField("/settings bluet");

        Assert.False(_model.ScopeIsWritten);
        Assert.Equal("Settings pages", _model.Chip?.Label);
        Assert.Equal("bluet", _model.FieldText);
    }

    [Fact]
    public void A_scope_written_out_stays_written_out_when_the_core_is_asked_again()
    {
        _model.Edit("/settings blue");
        var hidden = DateTimeOffset.Now;
        _model.PanelHidden(hidden);
        _model.PanelShowing(hidden + TimeSpan.FromSeconds(10));

        _model.Refresh();

        Assert.True(_model.ScopeIsWritten);
        Assert.Equal("/settings blue", _model.FieldText);
    }

    [Fact]
    public void Reopened_at_exactly_a_minute_the_scope_is_kept_and_written_out()
    {
        _model.Edit("/settings blue");
        var hidden = DateTimeOffset.Now;
        _model.PanelHidden(hidden);

        _model.PanelShowing(hidden + SearchModel.KeepsQueryFor);

        Assert.Equal("/settings blue", _model.Query);
        Assert.True(_model.ScopeIsWritten);
    }

    [Fact]
    public void Shown_again_without_being_hidden_the_chip_stays_as_on_the_mac()
    {
        // As when Ferrolight is started again while its panel is shown.
        _model.Edit("/settings blue");

        _model.PanelShowing(DateTimeOffset.Now);

        Assert.False(_model.ScopeIsWritten);
        Assert.Equal("Settings pages", _model.Chip?.Label);
        Assert.Equal("blue", _model.FieldText);
    }

    [Fact]
    public void Shown_again_without_being_hidden_a_scope_written_out_stays_written_out()
    {
        _model.Edit("/settings blue");
        var hidden = DateTimeOffset.Now;
        _model.PanelHidden(hidden);
        _model.PanelShowing(hidden + TimeSpan.FromSeconds(10));

        _model.PanelShowing(hidden + TimeSpan.FromSeconds(20));

        Assert.True(_model.ScopeIsWritten);
        Assert.Equal("/settings blue", _model.FieldText);
    }

    [Fact]
    public void Reopened_after_a_minute_the_scope_is_gone_with_the_query()
    {
        _model.Edit("/settings blue");
        var hidden = DateTimeOffset.Now;
        _model.PanelHidden(hidden);

        _model.PanelShowing(hidden + TimeSpan.FromSeconds(61));

        Assert.Null(_model.Scope);
        Assert.False(_model.ScopeIsWritten);
        Assert.Equal("", _model.FieldText);
    }
}
