using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// The Scope shown as a chip, the field's text after it, Backspace and Tab, over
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
    [InlineData("/f ")]
    [InlineData("/a")]
    [InlineData("/")]
    public void A_path_or_several_scopes_make_no_chip(string query)
    {
        _model.Edit(query);

        Assert.Null(_model.Chip);
        Assert.Equal(query, _model.FieldText);
    }

    [Fact]
    public void A_slash_alone_offers_every_scope()
    {
        _model.EditField("/");

        Assert.Equal(
            ["/app", "/file", "/folder", "/doc", "/image", "/video", "/audio", "/settings", "/clipboard"],
            _model.Results.Take(9).Select(r => r.Name));
        Assert.All(_model.Results.Take(9), r => Assert.Equal(Kind.Suggestion, r.Kind));
    }

    [Theory]
    [InlineData("/sett")]
    [InlineData("/settings")]
    public void Letters_that_choose_a_scope_make_a_chip_before_any_space(string query)
    {
        _model.EditField(query);

        Assert.Equal(new ChosenScope("Settings pages", query), _model.Chip);
        Assert.Equal("", _model.FieldText);
    }

    [Fact]
    public void Typing_a_space_after_a_scope_keeps_the_chip_and_the_empty_field()
    {
        _model.EditField("/ap");
        Assert.Equal("Apps", _model.Chip?.Label);

        _model.EditField(" ");

        Assert.Equal("Apps", _model.Chip?.Label);
        Assert.Equal("", _model.FieldText);
        Assert.Equal("/ap ", _model.Query);
    }

    [Fact]
    public void A_letter_that_fits_no_scope_after_a_chip_writes_the_query_out()
    {
        // "/u" chooses Audio, but "/us" is the start of a path.
        _model.EditField("/u");
        Assert.Equal("Audio", _model.Chip?.Label);

        _model.EditField("s");

        Assert.Null(_model.Chip);
        Assert.Equal("/us", _model.Query);
        Assert.Equal("/us", _model.FieldText);
    }

    [Fact]
    public void Backspace_on_a_chip_no_space_ended_takes_back_its_last_letter()
    {
        _model.EditField("/ap");

        Assert.True(_model.RemoveScope());

        Assert.Equal("/a", _model.Query);
        Assert.Null(_model.Chip);
        Assert.Equal("/a", _model.FieldText);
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
    public void Choosing_a_scope_offered_as_a_suggestion_makes_it_a_chip_and_keeps_the_panel()
    {
        _model.Edit("/f");
        Assert.Equal(["/file", "/folder"], _model.Results.Take(2).Select(r => r.Name));
        Assert.All(_model.Results.Take(2), r => Assert.Equal(Kind.Suggestion, r.Kind));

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
