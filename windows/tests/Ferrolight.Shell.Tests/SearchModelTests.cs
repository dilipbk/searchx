using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>What the panel shows and what its keys do, over a real core, as the Mac's SearchModelTests.</summary>
public sealed class SearchModelTests : IDisposable
{
    private readonly Boundary.Core _core = new();
    private readonly List<Result> _opened = [];
    private readonly List<string> _copied = [];
    /// <summary>Whether the clipboard takes what is copied; another app may hold it.</summary>
    private bool _copies = true;
    private int _dismissed;
    /// <summary>The Quicklinks shown in Settings, by the address saved there, each with how often the panel had been dismissed by then.</summary>
    private readonly List<(string Address, int Dismissed)> _edited = [];
    private readonly SearchModel _model;

    public SearchModelTests()
    {
        _core.ReplaceItems(Kind.App,
        [
            new Item("Calculator", @"C:\Windows\System32\calc.exe"),
            new Item("Calendar", "microsoft.windowscommunicationsapps_8wekyb3d8bbwe!microsoft.windowslive.calendar"),
            new Item("Camera", "Microsoft.WindowsCamera_8wekyb3d8bbwe!App"),
            new Item("Paint", @"C:\Windows\System32\mspaint.exe"),
        ]);
        _core.ReplaceItems(Kind.Settings, SettingsPages.Items);
        _model = new SearchModel(_core, _opened.Add, () => _dismissed++, Copy, actions: new SystemActions { EditQuicklink = address => _edited.Add((address, _dismissed)) });
    }

    public void Dispose()
    {
        _core.Dispose();
        _data.Dispose();
    }

    /// <summary>Where the core keeps what it saves, such as the Calculation History, for the tests that give it a data folder.</summary>
    private readonly TempFolder _data = new("model");

    /// <summary>The clipboard: notes what was copied, and takes it unless <see cref="_copies"/> says another app holds it.</summary>
    private bool Copy(string text)
    {
        _copied.Add(text);
        return _copies;
    }

    /// <summary>A data folder that can never be made, inside a file, so nothing the core learns can be saved there.</summary>
    private string UnwritableDataFolder()
    {
        var file = _data.At("not-a-folder");
        File.WriteAllText(file, "");
        return Path.Combine(file, "Ferrolight");
    }

    [Fact]
    public void Typing_lists_the_cores_results_in_its_order_and_selects_the_first()
    {
        _model.Edit("calc");

        Assert.Equal("calc", _model.Query);
        Assert.Equal("Calculator", _model.Results[0].Name);
        Assert.Equal(0, _model.SelectedIndex);
        Assert.Same(_model.Results[0], _model.Selected);
    }

    [Fact]
    public void Each_edit_tells_whoever_draws_the_panel()
    {
        var changes = 0;
        _model.Changed += () => changes++;
        _model.Edit("c");
        _model.Edit("ca");
        Assert.Equal(2, changes);
    }

    [Fact]
    public void A_query_that_matches_nothing_here_offers_only_the_web()
    {
        _model.Edit("zzqqxx");
        var only = Assert.Single(_model.Results);
        Assert.Equal(Kind.WebSearch, only.Kind);
    }

    [Fact]
    public void The_core_is_asked_for_at_most_fifty_results()
    {
        _core.ReplaceItems(Kind.App, Enumerable.Range(0, 80).Select(i => new Item($"Tool {i}", $@"C:\Tools\tool{i}.exe")).ToList());
        _model.Edit("tool");
        Assert.Equal(SearchModel.ResultLimit, _model.Results.Count(r => r.Kind == Kind.App));
        Assert.Equal(50, SearchModel.ResultLimit);
    }

    [Fact]
    public void The_arrows_move_the_selection_and_stop_at_the_ends()
    {
        _model.Edit("ca");
        var last = _model.Results.Count - 1;
        Assert.True(last >= 2);

        _model.SelectPrevious();
        Assert.Equal(0, _model.SelectedIndex);
        _model.SelectNext();
        Assert.Equal(1, _model.SelectedIndex);
        for (var i = 0; i < last + 3; i++)
        {
            _model.SelectNext();
        }
        Assert.Equal(last, _model.SelectedIndex);
    }

    [Fact]
    public void With_no_results_nothing_is_selected_and_the_keys_do_nothing()
    {
        using var nothing = new Boundary.Core();
        var empty = new SearchModel(nothing, _opened.Add, () => _dismissed++, Copy);
        Assert.Null(empty.SelectedIndex);
        empty.SelectNext();
        empty.OpenSelection();
        Assert.Null(empty.SelectedIndex);
        Assert.Empty(_opened);
        Assert.Equal(0, _dismissed);
    }

    [Fact]
    public void Enter_records_the_pick_opens_the_item_then_dismisses()
    {
        _model.Edit("ca");
        var second = _model.Results[1];
        _model.SelectNext();

        _model.OpenSelection();

        Assert.Equal(second, Assert.Single(_opened));
        Assert.Equal(1, _dismissed);
        // The core learned it: the same Query now puts it first.
        _model.Edit("ca");
        Assert.Equal(second.Name, _model.Results[0].Name);
    }

    [Fact]
    public void A_settings_page_opens_by_its_ms_settings_address()
    {
        _model.Edit("bluetooth");
        var page = _model.Results[0];
        Assert.Equal(Kind.Settings, page.Kind);
        Assert.Equal("Bluetooth & devices", page.Name);

        _model.OpenSelection();

        Assert.Equal("ms-settings:bluetooth", Assert.Single(_opened).Locator);
        Assert.Equal(1, _dismissed);
    }

    [Fact]
    public void The_web_search_opens_without_teaching_the_core_anything()
    {
        _model.Edit("zzqqxx");
        _model.OpenSelection();

        Assert.Equal(Kind.WebSearch, Assert.Single(_opened).Kind);
        Assert.Equal(1, _dismissed);
    }

    [Fact]
    public void A_quicklink_opens_its_address_with_the_words_typed_for_it()
    {
        _model.Edit("g rust tauri");
        _model.OpenSelection();

        Assert.Equal("https://www.google.com/search?q=rust%20tauri", Assert.Single(_opened).Locator);
        Assert.Equal(1, _dismissed);
    }

    [Fact]
    public void A_quicklink_chosen_before_its_words_puts_its_keyword_in_the_field_and_the_panel_stays()
    {
        _model.Edit("google");
        Assert.Equal(Kind.Quicklink, _model.Selected?.Kind);

        _model.OpenSelection();

        Assert.Equal("g ", _model.FieldText);
        Assert.Empty(_opened);
        Assert.Equal(0, _dismissed);
    }

    [Fact]
    public void A_quicklink_s_address_is_copied_with_the_words_typed_for_it()
    {
        _model.Edit("g rust tauri");

        Assert.True(_model.Perform(ResultAction.CopyPath));

        Assert.Equal(["https://www.google.com/search?q=rust%20tauri"], _copied);
        Assert.Equal(1, _dismissed);
    }

    [Theory]
    [InlineData("g rust tauri")]
    [InlineData("google")]
    public void Editing_a_quicklink_hides_the_panel_then_shows_the_one_saved(string query)
    {
        _model.Edit(query);

        Assert.True(_model.Perform(ResultAction.EditInSettings));

        Assert.Equal([("https://www.google.com/search?q={query}", 1)], _edited);
        Assert.Empty(_opened);
        Assert.Null(_model.ActionList);
    }

    /// <summary>
    /// What Windows would open as a program or a file is never handed to it, though
    /// settings.toml names it (ADR 0019): the core leaves it out, so choosing what
    /// its name or Keyword finds opens only a web search. The one beside it works.
    /// </summary>
    [Theory]
    [InlineData(@"C:\\Windows\\System32\\calc.exe")]
    [InlineData("C:/Windows/System32/calc.exe")]
    [InlineData(@"D:")]
    [InlineData("d:report.docx")]
    [InlineData(@"\\\\server\\share\\calc.exe")]
    [InlineData(@"%windir%\\System32\\calc.exe")]
    [InlineData("calc.exe")]
    [InlineData("file:///C:/Windows/System32/calc.exe")]
    [InlineData("shell:AppsFolder")]
    [InlineData("javascript:alert(1)")]
    [InlineData("search-ms:query=x")]
    [InlineData("ms-msdt:/id")]
    public void A_path_a_drive_or_a_refused_scheme_in_the_settings_file_is_never_opened(string address)
    {
        File.WriteAllText(_data.At("settings.toml"),
            $"[[web.quicklinks]]\nname = \"Zebra crossing\"\nkeyword = \"zc\"\naddress = \"{address}\"\n\n"
            + "[[web.quicklinks]]\nname = \"Zebra docs\"\nkeyword = \"zd\"\naddress = \"https://docs.example/\"\n");
        Assert.True(_core.SetDataDirectory(_data.Path));
        Assert.Contains(_core.SettingsProblems(), problem => problem.Key.StartsWith("web.quicklinks", StringComparison.Ordinal));

        foreach (var query in new[] { "zc", "zc x", "zebra", "zebra crossing", "/ql ", "/ql zebra", "zd" })
        {
            _model.Edit(query);
            for (var row = 0; row < _model.Results.Count; row++)
            {
                _model.Edit(query);
                _model.Activate(row);
            }
        }

        Assert.Contains(_opened, result => result is { Kind: Kind.Quicklink, Locator: "https://docs.example/" });
        Assert.All(_opened.Where(result => result.Kind != Kind.App && result.Kind != Kind.Settings),
            result => Assert.StartsWith("https://", result.Locator));
    }

    [Fact]
    public void A_past_query_offered_as_a_suggestion_is_put_in_the_field()
    {
        // Choosing an app teaches the core the Query, which it then offers as a Suggestion.
        _model.Edit("calc");
        _model.OpenSelection();
        _model.Edit("cal");
        var index = _model.Results.ToList().FindIndex(r => r.Kind == Kind.Suggestion);
        Assert.True(index >= 0, "the core offers the past Query");
        var suggestion = _model.Results[index];
        _model.Select(index);

        _model.OpenSelection();

        Assert.Equal(suggestion.Locator, _model.Query);
        Assert.Single(_opened);
        Assert.Equal(1, _dismissed);
    }

    [Fact]
    public void Enter_on_an_answer_copies_it_keeps_the_calculation_then_dismisses()
    {
        Assert.True(_core.SetDataDirectory(_data.Path));
        var reported = 0;
        _model.NotSaved += () => reported++;
        // Told while the panel still has the keyboard.
        var told = new List<(string Text, int Dismissed)>();
        _model.Copied += text => told.Add((text, _dismissed));
        _model.Edit("120 + 15%");
        Assert.Equal(Kind.Answer, _model.Selected!.Kind);

        _model.OpenSelection();

        Assert.Equal(["138"], _copied);
        Assert.Equal([("138", 0)], told);
        Assert.Empty(_opened);
        Assert.Equal(1, _dismissed);
        Assert.Equal(0, reported);
        Assert.Null(_model.Failure);
        var recalled = _core.Search("=", 10)[0];
        Assert.Equal("138", recalled.Name);
        Assert.Equal("120 + 15% =", recalled.Lead);
    }

    [Fact]
    public void An_answer_the_clipboard_would_not_take_is_reported_not_kept_and_the_panel_stays()
    {
        Assert.True(_core.SetDataDirectory(_data.Path));
        _copies = false;
        _model.Copied += _ => Assert.Fail("nothing was copied");
        _model.Edit("120 + 15%");

        _model.OpenSelection();

        Assert.Equal(["138"], _copied);
        Assert.Equal(new ActionFailure("Couldn't copy 138", "The clipboard did not take it. Try again"), _model.Failure);
        Assert.Equal(0, _dismissed);
        Assert.Equal("120 + 15%", _model.Query);
        // Nothing was copied, so = has no calculation to recall: only the notice of how they are kept.
        Assert.False(Assert.Single(_core.Search("=", 10)).IsChoosable);
    }

    [Fact]
    public void A_calculation_the_core_could_not_keep_is_reported_and_the_panel_still_hides()
    {
        Assert.True(_core.SetDataDirectory(UnwritableDataFolder()));
        var notSaved = 0;
        _model.NotSaved += () => notSaved++;
        _model.Edit("2+2");

        _model.OpenSelection();

        Assert.Equal(["4"], _copied);
        Assert.Equal(1, notSaved);
        Assert.Equal(1, _dismissed);
    }

    [Fact]
    public void Down_moves_from_the_answer_into_the_results_and_up_returns_to_it()
    {
        _core.ReplaceItems(Kind.App, [new Item("Budget 120 + 15%", @"C:\Program Files\Budget\budget.exe")]);
        _model.Edit("120 + 15%");
        Assert.Equal([Kind.Answer, Kind.App], _model.Results.Select(r => r.Kind));
        Assert.Equal(0, _model.SelectedIndex);

        _model.SelectNext();
        Assert.Equal(1, _model.SelectedIndex);

        _model.SelectPrevious();
        Assert.Equal(0, _model.SelectedIndex);

        _model.SelectPrevious();
        Assert.Equal(0, _model.SelectedIndex);
    }

    [Fact]
    public void With_only_an_answer_the_arrows_stay_on_it()
    {
        _model.Edit("2+2");
        Assert.Equal(Kind.Answer, Assert.Single(_model.Results).Kind);

        _model.SelectNext();
        Assert.Equal(0, _model.SelectedIndex);
        _model.SelectPrevious();
        Assert.Equal(0, _model.SelectedIndex);
    }

    [Fact]
    public void Clicking_an_answer_copies_it_as_Enter_does()
    {
        _model.Edit("2+2");

        _model.Activate(0);

        Assert.Equal(["4"], _copied);
        Assert.Equal(1, _dismissed);
    }

    [Fact]
    public void A_recalled_calculation_copies_its_answer_again()
    {
        Assert.True(_core.SetDataDirectory(_data.Path));
        Assert.True(_core.RecordCalculation("1 + 1", "2"));
        _model.Edit("=");

        _model.OpenSelection();

        Assert.Equal(["2"], _copied);
        Assert.Equal(1, _dismissed);
    }

    [Fact]
    public void The_notice_shown_while_no_calculation_is_kept_cannot_be_chosen()
    {
        Assert.True(_core.SetDataDirectory(_data.Path));
        _model.Edit("=");
        Assert.False(_model.Selected!.IsChoosable);

        _model.OpenSelection();
        _model.Activate(0);

        Assert.Empty(_copied);
        Assert.Equal(0, _dismissed);
        Assert.Equal("=", _model.Query);
    }

    [Fact]
    public void Showing_the_calculation_history_types_the_equals_sign_and_keeps_it_when_shown()
    {
        Assert.True(_core.SetDataDirectory(_data.Path));
        Assert.True(_core.RecordCalculation("1 + 1", "2"));
        _model.Edit("calc");
        // Hidden long ago: the panel would open cleared, but the history asked for is shown.
        _model.PanelHidden(DateTimeOffset.Now - TimeSpan.FromHours(1));

        _model.ShowCalculationHistory();
        _model.PanelShowing(DateTimeOffset.Now);

        Assert.Equal(SearchModel.CalculationHistoryQuery, _model.Query);
        Assert.Equal("2", _model.Selected!.Name);
    }

    [Fact]
    public void Clearing_the_calculation_history_lists_the_notice_in_its_place()
    {
        Assert.True(_core.SetDataDirectory(_data.Path));
        Assert.True(_core.RecordCalculation("1 + 1", "2"));
        _model.ShowCalculationHistory();

        Assert.True(_model.ClearCalculationHistory());

        Assert.False(Assert.Single(_model.Results).IsChoosable);
    }

    [Fact]
    public void Clicking_a_row_selects_and_opens_it()
    {
        _model.Edit("ca");
        var third = _model.Results[2];
        _model.Activate(2);
        Assert.Equal(third, Assert.Single(_opened));
        Assert.Equal(1, _dismissed);

        _model.Activate(99);
        Assert.Single(_opened);
    }

    [Fact]
    public void Pointing_at_a_row_selects_it_within_the_list()
    {
        _model.Edit("ca");
        _model.Select(2);
        Assert.Equal(2, _model.SelectedIndex);
        _model.Select(99);
        Assert.Equal(_model.Results.Count - 1, _model.SelectedIndex);
        _model.Select(-4);
        Assert.Equal(0, _model.SelectedIndex);
    }

    [Fact]
    public void Esc_dismisses_without_opening()
    {
        _model.Edit("calc");
        _model.Cancel();
        Assert.Empty(_opened);
        Assert.Equal(1, _dismissed);
    }

    [Fact]
    public void Refreshing_keeps_the_selected_result_selected()
    {
        _model.Edit("ca");
        _model.SelectNext();
        var selected = _model.Selected!;

        _model.Refresh();

        Assert.True(selected.IsSame(_model.Selected!));
    }

    [Fact]
    public void Refreshing_lists_an_app_installed_since_the_query_was_typed()
    {
        _model.Edit("zebra");
        Assert.DoesNotContain(_model.Results, r => r.Kind == Kind.App);
        var changes = 0;
        _model.Changed += () => changes++;

        _core.ReplaceItems(Kind.App, [new Item("Zebra Notes", "Vendor.ZebraNotes")]);
        _model.Refresh();

        Assert.Equal("Zebra Notes", _model.Selected?.Name);
        Assert.Equal(1, changes);
    }

    [Fact]
    public void Refreshing_selects_the_first_result_when_the_selected_one_is_gone()
    {
        _model.Edit("ca");
        _model.SelectNext();

        _core.ReplaceItems(Kind.App, []);
        _model.Refresh();

        Assert.Equal(_model.Results.Count > 0 ? 0 : null, _model.SelectedIndex);
    }

    [Fact]
    public void Reopened_within_a_minute_the_query_is_kept()
    {
        var hidden = new DateTimeOffset(2026, 12, 4, 12, 0, 0, TimeSpan.Zero);
        _model.Edit("calc");
        _model.PanelHidden(hidden);
        _model.PanelShowing(hidden + TimeSpan.FromSeconds(59));
        Assert.Equal("calc", _model.Query);
    }

    [Fact]
    public void Reopened_after_a_minute_the_query_is_cleared()
    {
        var hidden = new DateTimeOffset(2026, 12, 4, 12, 0, 0, TimeSpan.Zero);
        _model.Edit("calc");
        _model.PanelHidden(hidden);
        _model.PanelShowing(hidden + TimeSpan.FromSeconds(61));
        Assert.Equal("", _model.Query);
        Assert.Equal(TimeSpan.FromSeconds(60), SearchModel.KeepsQueryFor);
    }

    [Fact]
    public void Shown_with_nothing_typed_the_panel_lists_what_was_opened_before()
    {
        _model.Edit("paint");
        _model.OpenSelection();

        var model = new SearchModel(_core, _ => { }, () => { }, _ => true);
        model.PanelShowing(new DateTimeOffset(2026, 12, 7, 12, 0, 0, TimeSpan.Zero));

        Assert.Equal("", model.Query);
        Assert.Equal("Paint", model.Results[0].Name);
        Assert.Null(model.SelectedIndex);
    }

    [Fact]
    public void Forgetting_the_selected_pick_keeps_it_selected_wherever_it_now_ranks()
    {
        _model.Edit("ca");
        _model.Select(_model.Results.ToList().FindLastIndex(r => r.Kind == Kind.App));
        var picked = _model.Selected!;
        _model.OpenSelection();
        _model.Edit("ca");
        Assert.True(_model.Selected!.IsSame(picked));
        Assert.True(_model.Selected.Forgettable);
        var changes = 0;
        _model.Changed += () => changes++;

        Assert.True(_model.ForgetSelection());

        Assert.True(_model.Selected!.IsSame(picked));
        Assert.False(_model.Selected.Forgettable);
        Assert.Equal(1, changes);
    }

    [Fact]
    public void With_nothing_typed_forgetting_takes_the_item_off_the_list_and_selects_the_one_in_its_place()
    {
        _model.Edit("paint");
        _model.OpenSelection();
        _model.Edit("calc");
        _model.OpenSelection();
        _model.Edit("");
        _model.SelectNext();
        var first = _model.Selected!;
        Assert.True(first.Forgettable);

        Assert.True(_model.ForgetSelection());

        Assert.DoesNotContain(_model.Results, r => r.IsSame(first));
        Assert.Equal(0, _model.SelectedIndex);
    }

    [Fact]
    public void With_nothing_typed_the_apps_opened_most_are_listed_with_none_selected()
    {
        _model.Edit("paint");
        _model.OpenSelection();

        _model.Edit("");

        Assert.Equal(["Paint"], _model.Results.Select(r => r.Name));
        Assert.Null(_model.SelectedIndex);
        _model.OpenSelection();
        Assert.Equal(["Paint"], _opened.Select(r => r.Name));
        Assert.Equal(1, _dismissed);
    }

    [Fact]
    public void With_nothing_typed_the_down_arrow_selects_the_first_and_enter_opens_it()
    {
        _model.Edit("paint");
        _model.OpenSelection();
        _model.Edit("");

        _model.SelectNext();

        Assert.Equal("Paint", _model.Selected!.Name);
        _model.OpenSelection();
        Assert.Equal(["Paint", "Paint"], _opened.Select(r => r.Name));
    }

    [Fact]
    public void With_nothing_typed_the_up_arrow_selects_nothing()
    {
        _model.Edit("paint");
        _model.OpenSelection();
        _model.Edit("");

        _model.SelectPrevious();

        Assert.Null(_model.SelectedIndex);
    }

    [Fact]
    public void With_nothing_typed_nothing_is_selected_after_the_list_is_asked_for_again()
    {
        _model.Edit("paint");
        _model.OpenSelection();
        _model.Edit("");

        _model.Refresh();

        Assert.Null(_model.SelectedIndex);
        _model.SelectNext();
        _model.Refresh();
        Assert.Equal("Paint", _model.Selected!.Name);
    }

    [Fact]
    public void Typing_after_nothing_typed_selects_the_first_result_again()
    {
        _model.Edit("paint");
        _model.OpenSelection();
        _model.Edit("");

        _model.Edit("cal");

        Assert.Equal(0, _model.SelectedIndex);
    }

    [Fact]
    public void With_nothing_typed_and_nothing_selected_there_is_nothing_to_act_on_or_forget()
    {
        _model.Edit("paint");
        _model.OpenSelection();
        _model.Edit("");

        Assert.False(_model.ToggleActions());
        Assert.False(_model.ForgetSelection());
        Assert.Equal(["Paint"], _model.Results.Select(r => r.Name));
    }

    [Fact]
    public void Shown_again_with_nothing_typed_the_panel_opens_with_nothing_selected()
    {
        var hidden = new DateTimeOffset(2026, 12, 7, 12, 0, 0, TimeSpan.Zero);
        _model.Edit("paint");
        _model.OpenSelection();
        _model.Edit("");
        _model.SelectNext();
        _model.PanelHidden(hidden);

        _model.PanelShowing(hidden + TimeSpan.FromSeconds(10));

        Assert.Equal(["Paint"], _model.Results.Select(r => r.Name));
        Assert.Null(_model.SelectedIndex);
    }

    [Fact]
    public void A_result_nothing_learned_put_there_is_not_forgotten()
    {
        _model.Edit("ca");
        var results = _model.Results;

        Assert.False(_model.ForgetSelection());

        Assert.Same(results, _model.Results);
    }

    [Fact]
    public void Forgetting_everything_learned_ranks_as_on_the_first_day_and_redraws()
    {
        _model.Edit("ca");
        var firstDay = _model.Results;
        _model.Select(_model.Results.ToList().FindLastIndex(r => r.Kind == Kind.App));
        _model.OpenSelection();
        _model.Edit("ca");
        Assert.True(_model.Selected!.Forgettable);
        var changes = 0;
        _model.Changed += () => changes++;

        _model.ForgetEverythingLearned();

        Assert.Equal(firstDay, _model.Results);
        Assert.Equal(1, changes);
        _model.Edit("");
        Assert.DoesNotContain(_model.Results, r => r.Kind == Kind.App);
    }

    [Fact]
    public void Reopened_within_a_minute_the_kept_query_is_asked_again_so_what_was_just_chosen_is_first()
    {
        var hidden = new DateTimeOffset(2026, 12, 7, 12, 0, 0, TimeSpan.Zero);
        _model.Edit("ca");
        _model.Select(_model.Results.ToList().FindLastIndex(r => r.Kind == Kind.App));
        var picked = _model.Selected!;
        _model.OpenSelection();
        _model.PanelHidden(hidden);

        _model.PanelShowing(hidden + TimeSpan.FromSeconds(10));

        Assert.Equal("ca", _model.Query);
        Assert.True(_model.Results[0].IsSame(picked));
        Assert.True(_model.Results[0].Forgettable);
        Assert.True(_model.Selected!.IsSame(picked));
    }
    [Fact]
    public void Shown_again_with_nothing_new_the_same_list_is_kept_so_the_rows_are_not_made_again()
    {
        _model.Edit("paint");
        _model.OpenSelection();
        var hidden = new DateTimeOffset(2026, 12, 7, 12, 0, 0, TimeSpan.Zero);
        _model.Edit("");
        var listed = _model.Results;
        _model.PanelHidden(hidden);

        _model.PanelShowing(hidden + TimeSpan.FromSeconds(1));

        Assert.Same(listed, _model.Results);
        _model.Refresh();
        Assert.Same(listed, _model.Results);
    }

    [Fact]
    public void Forgetting_a_selected_suggestion_takes_its_query_out_of_the_query_history()
    {
        _model.Edit("calc");
        _model.OpenSelection();
        _model.Edit("ca");
        var at = _model.Results.ToList().FindIndex(r => r.Kind == Kind.Suggestion);
        _model.Select(at);
        Assert.Equal("calc", _model.Selected!.Name);
        Assert.True(_model.Selected.Forgettable);

        Assert.True(_model.ForgetSelection());

        Assert.DoesNotContain(_model.Results, r => r.Kind == Kind.Suggestion);
        Assert.Equal(at, _model.SelectedIndex);
    }

    [Fact]
    public void A_choice_the_core_could_not_keep_is_reported()
    {
        Assert.True(_core.SetDataDirectory(UnwritableDataFolder()));
        var reported = 0;
        _model.NotSaved += () => reported++;
        _model.Edit("calc");

        _model.OpenSelection();

        Assert.Equal(1, reported);
    }

    [Fact]
    public void A_choice_the_core_kept_is_not_reported()
    {
        var reported = 0;
        _model.NotSaved += () => reported++;
        _model.Edit("calc");

        _model.OpenSelection();

        Assert.Equal(0, reported);
    }

    [Fact]
    public void The_preview_is_off_at_first_and_shows_nothing()
    {
        _model.Edit("calc");

        Assert.False(_model.ShowsPreview);
        Assert.Null(_model.PreviewedResult);
    }

    [Fact]
    public void Turned_on_the_preview_is_about_the_selected_result_and_the_core_keeps_it()
    {
        _model.Edit("calc");
        var changes = 0;
        _model.Changed += () => changes++;

        _model.TogglePreview();

        Assert.True(_model.ShowsPreview);
        Assert.True(_core.ShowsPreview);
        Assert.Equal(1, changes);
        Assert.Equal("Calculator", _model.PreviewedResult?.Name);
        _model.SelectNext();
        Assert.Same(_model.Selected, _model.PreviewedResult);

        _model.TogglePreview();
        Assert.False(_core.ShowsPreview);
        Assert.Null(_model.PreviewedResult);
    }

    [Fact]
    public void With_nothing_selected_the_preview_is_about_nothing()
    {
        _core.ShowsPreview = true;
        var model = new SearchModel(_core, _opened.Add, () => _dismissed++, Copy);

        Assert.True(model.ShowsPreview);
        model.Edit("");
        Assert.Null(model.Selected);
        Assert.Null(model.PreviewedResult);
    }

    [Fact]
    public void While_the_list_ctrl_k_opened_is_shown_the_preview_stays_on_the_result_it_is_about()
    {
        _model.Edit("calc");
        _model.TogglePreview();
        var calculator = _model.Selected;
        _model.ToggleActions();

        Assert.Same(calculator, _model.PreviewedResult);
        Assert.Equal(ResultAction.TogglePreview, _model.ActionList!.Actions[^1]);
    }

    [Fact]
    public void Hide_preview_in_the_list_ctrl_k_opened_hides_it_and_closes_the_list()
    {
        _model.Edit("calc");
        _model.TogglePreview();
        _model.ToggleActions();
        var list = _model.ActionList!;

        _model.ChooseEntry(list.Count - 1);

        Assert.False(_model.ShowsPreview);
        Assert.Null(_model.ActionList);
        Assert.Empty(_opened);
        Assert.Equal(0, _dismissed);
    }

    [Fact]
    public void Alt_p_turns_the_preview_on_with_the_list_open_and_closes_it()
    {
        _model.Edit("calc");
        _model.ToggleActions();

        _model.TogglePreview();

        Assert.True(_model.ShowsPreview);
        Assert.Null(_model.ActionList);
    }

    [Fact]
    public void Shown_again_the_panel_follows_a_preview_turned_on_elsewhere()
    {
        _model.Edit("calc");
        _core.ShowsPreview = true;

        _model.PanelShowing(DateTimeOffset.Now);

        Assert.True(_model.ShowsPreview);
    }
}
