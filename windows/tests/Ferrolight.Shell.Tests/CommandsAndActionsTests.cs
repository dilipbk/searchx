using Ferrolight.Boundary;
using Ferrolight.Tests;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// Commands, the list Ctrl+K opens and Ctrl+1 to Ctrl+9, over a real core with
/// a folder of files indexed, as the Mac's SearchModelTests for its piece 7.
/// </summary>
public sealed class CommandsAndActionsTests : IDisposable
{
    private static readonly ShellApp Cmd = new("Command Prompt", @"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\cmd.exe", @"C:\Windows\System32\cmd.exe", "/k");
    private static readonly ShellApp Calculator = new("Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", null, null);

    private readonly TempFolder _home = new("actions-home");
    private readonly TempFolder _data = new("actions-data");
    private readonly Boundary.Core _core = new();
    private readonly List<Result> _opened = [];
    private readonly List<string> _copied = [];
    private readonly List<SystemCommand> _ran = [];
    private readonly List<string> _revealed = [];
    private readonly List<(string Path, OpenWithApp App)> _openedWith = [];
    private readonly List<ElevatedLaunch> _elevated = [];
    private bool _copies = true;
    /// <summary>What opening and every action but a Command says went wrong; null while they work.</summary>
    private ActionFailure? _failing;
    private int _dismissed;
    private readonly SearchModel _model;
    private readonly string _notes, _setup;

    private static readonly OpenWithApp[] Editors =
    [
        new("WordPad", @"C:\Program Files\Windows NT\Accessories\wordpad.exe", false),
        new("Notepad", @"C:\Windows\System32\notepad.exe", true),
    ];

    public CommandsAndActionsTests()
    {
        _notes = Write("quarterly notes.txt");
        _setup = Write("quarterly setup.cmd");
        Assert.Equal(IndexFolderOutcome.Started, _core.IndexFolders(_home.Path, _data.Path));
        WaitUntilWatching();
        _core.ReplaceItems(Kind.App, [new Item(Cmd.Name, Cmd.Aumid), new Item(Calculator.Name, Calculator.Aumid)]);
        _core.ReplaceItems(Kind.Settings, SettingsPages.Items);
        _core.ReplaceItems(Kind.Command, SystemCommands.Items);
        var actions = new SystemActions
        {
            Run = _ran.Add,
            Reveal = path => { _revealed.Add(path); MayFail(); },
            AppsToOpen = path => path.EndsWith(".txt", StringComparison.Ordinal) ? Editors : [],
            OpenWith = (path, app) => { _openedWith.Add((path, app)); MayFail(); },
            RunAsAdministrator = launch => { _elevated.Add(launch); MayFail(); },
            AppFor = aumid => new[] { Cmd, Calculator }.FirstOrDefault(app => app.Aumid == aumid),
        };
        _model = new SearchModel(_core, result => { _opened.Add(result); MayFail(); }, () => _dismissed++, Copy, actions: actions);
    }

    public void Dispose()
    {
        _core.Dispose();
        _home.Dispose();
        _data.Dispose();
    }

    private void MayFail()
    {
        if (_failing is { } failure)
        {
            _model.Fail(failure);
        }
    }

    private bool Copy(string text)
    {
        _copied.Add(text);
        return _copies;
    }

    private string Write(string name)
    {
        var path = _home.At(name);
        File.WriteAllText(path, "");
        return path;
    }

    private void WaitUntilWatching()
    {
        var deadline = DateTime.UtcNow.AddSeconds(30);
        while (_core.IndexStatus().State != IndexState.Watching)
        {
            Assert.True(DateTime.UtcNow < deadline, "the folder was not indexed in 30 s");
            Thread.Sleep(20);
        }
    }

    private void SelectNamed(string name)
    {
        var index = _model.Results.ToList().FindIndex(result => result.Name == name);
        Assert.True(index >= 0, $"{name} is not listed");
        _model.Select(index);
    }

    // Commands.

    [Fact]
    public void A_rows_key_hint_follows_the_actions_ctrl_k_lists_for_it()
    {
        // A desktop app, by what its Start entry starts, lists more than Enter does; so does a Store app, which can copy its name.
        _model.Edit("command prompt");
        SelectNamed(Cmd.Name);
        var cmd = _model.Selected!;
        Assert.Contains(ResultAction.RunAsAdministrator, _model.ActionsFor(cmd));
        Assert.Equal("Enter Open · Ctrl+K Actions", ResultText.KeyHint(cmd, _model.ActionsFor(cmd)));
        _model.ToggleActions();
        Assert.Equal(_model.ActionList!.Actions, _model.ActionsFor(cmd));
    }

    [Fact]
    public void Enter_on_a_command_that_runs_at_once_records_it_dismisses_then_runs_it()
    {
        _model.Edit("lock");
        Assert.Equal("Lock", _model.Selected!.Name);

        _model.OpenSelection();

        Assert.Equal([SystemCommand.Lock], _ran);
        Assert.Equal(1, _dismissed);
        Assert.Empty(_opened);
        _model.Edit("lock");
        Assert.True(_model.Results[0].Forgettable);
    }

    [Fact]
    public void A_command_that_asks_first_only_asks_and_runs_on_a_second_enter()
    {
        _model.Edit("restart");

        _model.OpenSelection();
        Assert.Empty(_ran);
        Assert.Equal(0, _dismissed);
        Assert.Equal("Restart", _model.Confirming?.Name);

        _model.OpenSelection();
        Assert.Equal([SystemCommand.Restart], _ran);
        Assert.Null(_model.Confirming);
        Assert.Equal(1, _dismissed);
    }

    [Fact]
    public void Esc_while_asking_stops_asking_and_keeps_the_panel()
    {
        _model.Edit("empty recycle");
        _model.OpenSelection();

        _model.Cancel();

        Assert.Null(_model.Confirming);
        Assert.Equal(0, _dismissed);
        _model.OpenSelection();
        Assert.Empty(_ran);
        Assert.NotNull(_model.Confirming);
    }

    [Fact]
    public void Moving_away_typing_or_hiding_the_panel_stops_asking()
    {
        _model.Edit("s");
        SelectNamed("Shut down");
        _model.OpenSelection();
        Assert.NotNull(_model.Confirming);

        _model.SelectNext();
        Assert.Null(_model.Confirming);
        _model.SelectPrevious();
        Assert.Null(_model.Confirming);

        _model.OpenSelection();
        _model.Edit("sh");
        Assert.Null(_model.Confirming);

        SelectNamed("Shut down");
        _model.OpenSelection();
        _model.PanelHidden(DateTimeOffset.Now);
        Assert.Null(_model.Confirming);
        Assert.Empty(_ran);
    }

    // What failed, said on the row that failed (rulebook, E8).

    private static readonly ActionFailure Gone = ActionFailure.Gone("Couldn't open quarterly notes.txt");

    [Fact]
    public void A_file_that_is_gone_keeps_the_panel_and_the_query_says_so_on_its_row_and_learns_nothing()
    {
        _failing = Gone;
        _model.Edit("quarterly notes");

        _model.OpenSelection();

        Assert.Equal(0, _dismissed);
        Assert.Equal("quarterly notes", _model.Query);
        Assert.Equal(Gone, _model.Failure);
        Assert.Equal(new CommandConfirmation("Couldn't open quarterly notes.txt", "It was moved or deleted"),
            ResultText.Saying(_model.Results[0], _model));
        Assert.All(_model.Results.Skip(1), other => Assert.Null(ResultText.Saying(other, _model)));
        _model.Edit("quarterly notes");
        Assert.False(_model.Results[0].Forgettable);
    }

    [Fact]
    public void Enter_on_a_row_that_failed_tries_again_and_hides_the_panel_once_it_works()
    {
        _failing = Gone;
        _model.Edit("quarterly notes");
        _model.OpenSelection();
        _failing = null;

        _model.OpenSelection();

        Assert.Null(_model.Failure);
        Assert.Equal(2, _opened.Count);
        Assert.Equal(1, _dismissed);
    }

    [Fact]
    public void Typing_moving_away_or_hiding_the_panel_takes_the_failure_away()
    {
        _failing = Gone;
        _model.Edit("quarterly");
        _model.OpenSelection();
        _model.SelectNext();
        Assert.Null(_model.Failure);

        _model.SelectPrevious();
        _model.OpenSelection();
        Assert.NotNull(_model.Failure);
        _model.Edit("quarterly n");
        Assert.Null(_model.Failure);

        _model.OpenSelection();
        Assert.NotNull(_model.Failure);
        _model.PanelHidden(DateTimeOffset.Now);
        Assert.Null(_model.Failure);
    }

    [Theory]
    [InlineData(ResultAction.RevealInExplorer)]
    [InlineData(ResultAction.RunAsAdministrator)]
    [InlineData(ResultAction.OpenWith)]
    public void Any_action_that_fails_keeps_the_panel_and_learns_nothing(ResultAction action)
    {
        _failing = Gone;
        var query = action == ResultAction.OpenWith ? "quarterly notes" : "quarterly setup";
        _model.Edit(query);

        Assert.True(_model.Perform(action));
        if (action == ResultAction.OpenWith)
        {
            _model.OpenSelection();
        }

        Assert.Equal(Gone, _model.Failure);
        Assert.Null(_model.ActionList);
        Assert.Equal(0, _dismissed);
        _model.Edit(query);
        Assert.False(_model.Results[0].Forgettable);
    }

    [Theory]
    [InlineData("lock")]
    [InlineData("")]
    public void A_command_that_fails_once_the_panel_is_hidden_is_said_on_its_row_when_the_panel_comes_back(string query)
    {
        _model.Edit("lock");
        _model.OpenSelection();
        var hidden = DateTimeOffset.Now;
        _model.PanelHidden(hidden);
        _model.PanelShowing(hidden);
        // With nothing typed, the Command is listed because it was chosen before.
        _model.Edit(query);
        SelectNamed("Lock");
        var failed = 0;
        _model.Failed += () => failed++;
        _model.OpenSelection();
        _model.PanelHidden(hidden);
        var failure = ActionFailure.Of(SystemCommand.Lock);

        _model.Fail(failure);
        // However late: the row that failed is kept to say so.
        _model.PanelShowing(hidden.AddMinutes(5));

        Assert.Equal(1, failed);
        Assert.Equal(query, _model.Query);
        Assert.Equal("Lock", _model.Selected?.Name);
        Assert.Equal(failure, _model.Failure);
    }

    [Fact]
    public void A_failure_is_not_said_once_something_else_was_typed()
    {
        _model.Edit("lock");
        _model.OpenSelection();
        _model.Edit("sleep");

        _model.Fail(ActionFailure.Of(SystemCommand.Lock));

        Assert.Null(_model.Failure);
    }

    [Fact]
    public void Each_command_says_what_failed_and_where_else_to_do_it()
    {
        foreach (var command in Enum.GetValues<SystemCommand>())
        {
            var failure = ActionFailure.Of(command);
            Assert.StartsWith("Couldn't ", failure.What, StringComparison.Ordinal);
            Assert.StartsWith("Windows could not do it. Try ", failure.Why, StringComparison.Ordinal);
        }
        Assert.Equal("Couldn't empty the Recycle Bin", ActionFailure.Of(SystemCommand.EmptyRecycleBin).What);
    }

    [Fact]
    public void An_address_no_app_opens_is_said_by_its_scheme_and_never_with_the_words_in_it() =>
        Assert.Equal(new ActionFailure("Couldn't open Notes", "No app on this PC opens obsidian: addresses"),
            ActionFailure.NoApp("Couldn't open Notes", "obsidian://search?query=salary"));

    // The list Ctrl+K opens.

    [Fact]
    public void Ctrl_k_lists_what_can_be_done_with_a_file_its_first_entry_selected_and_closes_again()
    {
        _model.Edit("quarterly notes");

        Assert.True(_model.ToggleActions());

        var list = _model.ActionList!;
        Assert.Equal(_notes, list.Result.Locator);
        Assert.Equal(
            [ResultAction.Choose, ResultAction.RevealInExplorer, ResultAction.CopyPath, ResultAction.CopyName, ResultAction.OpenWith, ResultAction.SetKeys, ResultAction.TogglePreview],
            list.Actions);
        Assert.Equal(["Notepad", "WordPad"], list.Apps.Select(app => app.Name));
        Assert.Equal(0, list.SelectedIndex);

        Assert.True(_model.ToggleActions());
        Assert.Null(_model.ActionList);
    }

    [Fact]
    public void The_arrows_move_in_the_list_and_stay_at_its_ends()
    {
        _model.Edit("quarterly notes");
        _model.ToggleActions();

        _model.SelectPrevious();
        Assert.Equal(0, _model.ActionList!.SelectedIndex);
        for (var i = 0; i < 9; i++)
        {
            _model.SelectNext();
        }
        Assert.Equal(6, _model.ActionList!.SelectedIndex);
        Assert.Equal(0, _model.SelectedIndex);
    }

    [Fact]
    public void Open_with_is_left_out_when_windows_offers_no_app_for_the_file()
    {
        _model.Edit("quarterly setup");
        _model.ToggleActions();
        Assert.DoesNotContain(ResultAction.OpenWith, _model.ActionList!.Actions);
        Assert.Contains(ResultAction.RunAsAdministrator, _model.ActionList!.Actions);
    }

    [Fact]
    public void Open_with_lists_the_apps_esc_goes_back_and_enter_opens_with_the_one_chosen()
    {
        _model.Edit("quarterly notes");
        _model.ToggleActions();
        _model.SelectEntry(4);

        _model.OpenSelection();
        Assert.True(_model.ActionList!.IsOpenWith);
        Assert.Equal(0, _model.ActionList!.SelectedIndex);

        _model.Cancel();
        Assert.False(_model.ActionList!.IsOpenWith);
        Assert.Equal(4, _model.ActionList!.SelectedIndex);

        _model.OpenSelection();
        _model.SelectNext();
        _model.OpenSelection();

        Assert.Equal([(_notes, Editors[0])], _openedWith);
        Assert.Null(_model.ActionList);
        Assert.Equal(1, _dismissed);
        _model.Edit("quarterly notes");
        Assert.True(_model.Results[0].Forgettable);
    }

    [Fact]
    public void Esc_closes_the_list_and_keeps_the_panel()
    {
        _model.Edit("quarterly notes");
        _model.ToggleActions();
        _model.Cancel();
        Assert.Null(_model.ActionList);
        Assert.Equal(0, _dismissed);
    }

    [Fact]
    public void Its_first_entry_does_what_enter_does()
    {
        _model.Edit("quarterly notes");
        _model.ToggleActions();
        _model.OpenSelection();
        Assert.Equal(_notes, Assert.Single(_opened).Locator);
        Assert.Null(_model.ActionList);
    }

    [Fact]
    public void Reveal_records_the_pick_reveals_the_path_and_dismisses()
    {
        _model.Edit("quarterly notes");

        Assert.True(_model.Perform(ResultAction.RevealInExplorer));

        Assert.Equal([_notes], _revealed);
        Assert.Equal(1, _dismissed);
        _model.Edit("quarterly notes");
        Assert.True(_model.Results[0].Forgettable);
    }

    [Fact]
    public void Copy_path_and_copy_name_put_them_on_the_clipboard()
    {
        var told = new List<string>();
        _model.Copied += told.Add;
        _model.Edit("quarterly notes");
        Assert.True(_model.Perform(ResultAction.CopyPath));
        _model.Edit("quarterly notes");
        _model.ToggleActions();
        _model.SelectEntry(3);
        _model.OpenSelection();

        Assert.Equal([_notes, "quarterly notes.txt"], _copied);
        Assert.Equal(_copied, told);
        Assert.Equal(2, _dismissed);
    }

    [Fact]
    public void A_path_that_could_not_be_copied_keeps_the_panel_and_learns_nothing()
    {
        _copies = false;
        _model.Edit("quarterly notes");

        _model.Perform(ResultAction.CopyPath);

        Assert.Equal(ActionFailure.NotCopied(_notes), _model.Failure);
        Assert.Equal(0, _dismissed);
        _model.Edit("quarterly notes");
        Assert.False(_model.Results[0].Forgettable);
    }

    [Fact]
    public void Run_as_administrator_runs_the_script_in_its_folder_and_records_the_pick()
    {
        _model.Edit("quarterly setup");

        Assert.True(_model.Perform(ResultAction.RunAsAdministrator));

        Assert.Equal([new ElevatedLaunch(_setup, "", _home.Path)], _elevated);
        Assert.Equal(1, _dismissed);
    }

    [Fact]
    public void A_key_for_an_action_the_result_does_not_have_does_nothing()
    {
        _model.Edit("quarterly notes");
        Assert.False(_model.Perform(ResultAction.RunAsAdministrator));
        _model.Edit("calculator");
        Assert.False(_model.Perform(ResultAction.RevealInExplorer));
        Assert.False(_model.Perform(ResultAction.CopyPath));
        Assert.Empty(_elevated);
        Assert.Empty(_revealed);
        Assert.Empty(_copied);
        Assert.Equal(0, _dismissed);
    }

    [Fact]
    public void A_desktop_app_reveals_and_elevates_its_program()
    {
        _model.Edit("command prompt");
        _model.ToggleActions();
        Assert.Equal(
            [ResultAction.Choose, ResultAction.RevealInExplorer, ResultAction.CopyPath, ResultAction.CopyName, ResultAction.RunAsAdministrator, ResultAction.SetKeys, ResultAction.TogglePreview],
            _model.ActionList!.Actions);

        _model.Perform(ResultAction.RunAsAdministrator);

        Assert.Equal([new ElevatedLaunch(@"C:\Windows\System32\cmd.exe", "/k", @"C:\Windows\System32")], _elevated);
    }

    [Fact]
    public void A_command_lists_run_and_its_keyword_or_hotkey_and_running_it_from_the_list_still_asks_first()
    {
        _model.Edit("restart");
        _model.ToggleActions();
        Assert.Equal([ResultAction.Choose, ResultAction.SetKeys], _model.ActionList!.Actions);

        _model.OpenSelection();

        Assert.Null(_model.ActionList);
        Assert.NotNull(_model.Confirming);
        Assert.Empty(_ran);
    }

    [Fact]
    public void Opening_the_list_stops_a_command_asking()
    {
        _model.Edit("restart");
        _model.OpenSelection();
        _model.ToggleActions();
        Assert.Null(_model.Confirming);
    }

    [Fact]
    public void Typing_or_hiding_the_panel_closes_the_list()
    {
        _model.Edit("quarterly notes");
        _model.ToggleActions();
        _model.Edit("quarterly note");
        Assert.Null(_model.ActionList);

        _model.ToggleActions();
        _model.PanelHidden(DateTimeOffset.Now);
        Assert.Null(_model.ActionList);
    }

    [Fact]
    public void Nothing_that_can_be_chosen_selected_opens_no_list()
    {
        _model.Edit("=");
        Assert.False(_model.ToggleActions());
        Assert.Null(_model.ActionList);
    }

    // Ctrl+1 to Ctrl+9.

    [Fact]
    public void Ctrl_and_a_number_opens_that_row()
    {
        _model.Edit("s");
        var third = _model.Results[2];

        Assert.True(_model.ActivateRow(3, firstIsInField: false));

        Assert.True(third.IsSame(_model.Selected!));
    }

    [Fact]
    public void With_an_answer_in_the_field_the_rows_are_counted_after_it()
    {
        Assert.Equal(1, RowShortcuts.ResultIndex(1, resultCount: 3, firstIsInField: true));
        Assert.Equal(0, RowShortcuts.ResultIndex(1, resultCount: 3, firstIsInField: false));
        Assert.Null(RowShortcuts.ResultIndex(3, resultCount: 3, firstIsInField: true));
        Assert.Null(RowShortcuts.ResultIndex(10, resultCount: 20, firstIsInField: false));
        Assert.Null(RowShortcuts.ResultIndex(0, resultCount: 20, firstIsInField: false));
    }

    [Fact]
    public void Only_the_first_nine_rows_are_numbered()
    {
        Assert.Equal("Ctrl+1", RowShortcuts.Label(0));
        Assert.Equal("Ctrl+9", RowShortcuts.Label(8));
        Assert.Null(RowShortcuts.Label(9));
    }

    [Fact]
    public void A_row_past_the_last_opens_nothing_and_neither_does_a_number_while_the_list_is_open()
    {
        _model.Edit("lock");
        Assert.False(_model.ActivateRow(9, firstIsInField: false));
        _model.ToggleActions();
        Assert.False(_model.ActivateRow(1, firstIsInField: false));
        Assert.Empty(_ran);
    }

    [Fact]
    public void The_numbers_are_shown_until_the_panel_is_hidden()
    {
        var changes = 0;
        _model.Changed += () => changes++;
        _model.ShowsRowShortcuts = true;
        Assert.Equal(1, changes);
        _model.ShowsRowShortcuts = true;
        Assert.Equal(1, changes);
        _model.PanelHidden(DateTimeOffset.Now);
        Assert.False(_model.ShowsRowShortcuts);
    }
}
