using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// Open windows (ADR 0022), over a real core: listed, brought to the front, closed and
/// minimized. The windows are stand-ins; the self-check has real ones. How the core finds and
/// orders them is specified in Rust.
/// </summary>
public sealed class SearchModelWindowTests : IDisposable
{
    private static readonly DateTimeOffset Now = new(2027, 1, 1, 12, 0, 0, TimeSpan.Zero);

    private readonly Boundary.Core _core = new();
    private readonly SearchModel _model;
    private readonly List<string> _asked = [];

    /// <summary>The windows there are, which closing takes from.</summary>
    private List<OpenWindow> _open =
    [
        new(1, "Inbox - Mail", "Mail", "Mail"),
        new(2, "Budget 2027.xlsx", "Excel", "Excel"),
        new(3, "Trip budget", "Notes", "Notes", WindowPlace.Minimized),
        new(4, "Größe", "Edge", "MSEdge", WindowPlace.OnAnotherDesktop),
    ];

    /// <summary>What answers the last close.</summary>
    private Action<bool> _answerClose = _ => { };

    /// <summary>What answers the close of each window.</summary>
    private readonly Dictionary<ulong, Action<bool>> _answers = [];

    /// <summary>Whether Windows refuses to bring one to the front.</summary>
    private bool _keptBehind;

    public SearchModelWindowTests()
    {
        Give();
        _model = new SearchModel(
            _core, open: _ => _asked.Add("open"), dismiss: () =>
            {
                _asked.Add("dismiss");
                _model!.PanelHidden(Now);
            },
            copy: _ => true,
            actions: new SystemActions
            {
                ReadWindows = () =>
                {
                    _asked.Add("read");
                    Give();
                },
                BringForward = window =>
                {
                    _asked.Add($"forward {window.WindowId}");
                    return !_open.Any(open => open.Id == window.WindowId) ? ActionFailure.WindowGone(window.Name)
                        : _keptBehind ? ActionFailure.WindowKeptBehind(window.Name)
                        : null;
                },
                CloseWindow = (id, answered) =>
                {
                    _asked.Add($"close {id}");
                    _answerClose = _answers[id] = closed =>
                    {
                        if (closed)
                        {
                            _open.RemoveAll(window => window.Id == id);
                            Give();
                        }
                        answered(closed);
                    };
                },
                MinimizeWindow = (id, then) =>
                {
                    _asked.Add($"minimize {id}");
                    _open = _open.Select(window => window.Id == id ? window with { Place = WindowPlace.Minimized } : window).ToList();
                    Give();
                    then();
                },
            });
        _model.PanelShowing(Now);
        _model.ReadWindowsIfDue();
        _asked.Clear();
    }

    public void Dispose() => _core.Dispose();

    private void Give() => Assert.True(_core.SetWindows(_open, current: 1));

    /// <summary>What was asked for, but for reading the windows.</summary>
    private string[] Asked => _asked.Where(asked => asked != "read").ToArray();

    private ulong[] Ids => _model.Results.Select(result => result.WindowId).ToArray();

    [Fact]
    public void Their_scope_lists_them_the_one_before_the_current_first()
    {
        _model.ShowWindows();

        Assert.True(_model.ShowsWindows);
        Assert.Equal([2, 4, 3, 1], Ids);
        Assert.Equal(0, _model.SelectedIndex);
        Assert.Equal(["Budget 2027.xlsx", "Größe", "Trip budget", "Inbox"], _model.Results.Select(result => result.Name));
        Assert.Equal(["Excel", "Edge · On another desktop", "Notes · Minimized", "Mail"], _model.Results.Select(result => ResultText.Subtitle(result)));
        Assert.Equal("MSEdge", _model.Results[1].Locator);
        Assert.Contains("Trip budget, Notes · Minimized, Window", ResultText.Spoken(_model.Results[2], 2, 4));

        _model.Cancel();
        Assert.Equal(["dismiss"], Asked);
    }

    [Fact]
    public void With_none_open_their_scope_says_so()
    {
        _open.Clear();

        _model.ShowWindows();

        var notice = Assert.Single(_model.Results);
        Assert.Equal((Kind.Window, "No open windows", false, 0ul), (notice.Kind, notice.Name, notice.IsChoosable, notice.WindowId));
        Assert.False(_model.Perform(ResultAction.CloseWindow));
    }

    [Fact]
    public void Enter_brings_one_to_the_front_and_nothing_is_learned()
    {
        _model.Edit("budget");
        Assert.Equal([2, 3], Ids);
        _model.SelectNext();

        _model.OpenSelection();

        Assert.Equal(["forward 3", "dismiss"], Asked);
        _model.Edit("");
        Assert.Empty(_model.Results);
        _model.Edit("budget");
        Assert.Equal([2, 3], Ids);
        Assert.DoesNotContain(_model.Results, result => result.Forgettable);
    }

    [Fact]
    public void One_closed_since_it_was_listed_is_said_on_its_row()
    {
        _model.ShowWindows();
        _open.RemoveAll(window => window.Id == 2);

        _model.OpenSelection();

        Assert.Equal(["forward 2"], Asked);
        Assert.Equal(new ActionFailure("Couldn't find Budget 2027.xlsx", "It was closed"), _model.Failure);
    }

    [Fact]
    public void Several_are_closed_in_a_row_and_the_panel_stays()
    {
        _model.ShowWindows();
        _model.SelectNext();

        Assert.True(_model.Perform(ResultAction.CloseWindow));
        Assert.Equal([2, 4, 3, 1], Ids);
        _answerClose(true);
        Assert.Equal([2, 3, 1], Ids);
        Assert.Equal(3ul, _model.Selected?.WindowId);

        // Another selected while its app closes it stays selected.
        Assert.True(_model.Perform(ResultAction.CloseWindow));
        _model.SelectPrevious();
        _answerClose(true);
        Assert.Equal([2, 1], Ids);
        Assert.Equal(2ul, _model.Selected?.WindowId);
        Assert.Equal(["close 4", "close 3"], Asked);
    }

    [Fact]
    public void One_still_open_is_asking_something_so_it_comes_to_the_front()
    {
        _model.ShowWindows();

        Assert.True(_model.Perform(ResultAction.CloseWindow));
        _answerClose(false);

        Assert.Equal(["close 2", "forward 2", "dismiss"], Asked);
    }

    [Fact]
    public void An_answer_once_the_panel_is_hidden_or_shows_something_else_does_nothing()
    {
        _model.ShowWindows();
        Assert.True(_model.Perform(ResultAction.CloseWindow));
        _model.Edit("edge");
        _answerClose(false);
        Assert.Equal(["close 2"], Asked);

        _model.ShowWindows();
        Assert.True(_model.Perform(ResultAction.CloseWindow));
        _model.Cancel();
        _answerClose(false);
        Assert.Equal(["close 2", "close 2", "dismiss"], Asked);
    }

    [Fact]
    public void Minimizing_keeps_it_listed_and_selected()
    {
        _model.ShowWindows();

        Assert.True(_model.Perform(ResultAction.MinimizeWindow));

        Assert.Equal(["minimize 2"], Asked);
        Assert.Equal((2ul, "Excel · Minimized"), (_model.Selected!.WindowId, _model.Selected.Note));
    }

    [Fact]
    public void A_window_lists_switching_closing_and_minimizing_with_their_keys()
    {
        _model.ShowWindows();

        Assert.True(_model.ToggleActions());

        var list = _model.ActionList!;
        Assert.Equal(["Switch to window", "Close window", "Minimize window"], list.Actions.Select(action => action.Title(list.Result)));
        Assert.Equal(["Enter", "Ctrl+W", null], list.Actions.Select(action => action.Shortcut()));
        Assert.Equal("Switch", ResultActions.EnterWord(list.Result));
    }

    [Fact]
    public void Two_still_open_both_come_to_the_front_once_both_have_answered_and_the_first_ends_there()
    {
        _model.ShowWindows();
        Assert.True(_model.Perform(ResultAction.CloseWindow));
        _model.SelectNext();
        Assert.True(_model.Perform(ResultAction.CloseWindow));

        _answers[2](false);
        Assert.Equal(["close 2", "close 4"], Asked);
        _answers[4](false);

        Assert.Equal(["close 2", "close 4", "forward 4", "forward 2", "dismiss"], Asked);
    }

    [Fact]
    public void One_that_closed_slowly_while_another_was_awaited_goes_without_a_word()
    {
        _model.ShowWindows();
        Assert.True(_model.Perform(ResultAction.CloseWindow));
        _open.RemoveAll(window => window.Id == 2);

        _answerClose(false);

        Assert.Null(_model.Failure);
        Assert.Equal([4, 3, 1], Ids);
        Assert.Equal(["close 2", "forward 2"], Asked);
    }

    [Fact]
    public void One_windows_keeps_behind_is_said_on_its_row_and_the_panel_stays()
    {
        _keptBehind = true;
        _model.ShowWindows();
        _model.OpenSelection();

        Assert.Equal(new ActionFailure("Couldn't switch to Budget 2027.xlsx", "Windows kept it behind. Choose it in the taskbar"), _model.Failure);

        _model.SelectNext();
        Assert.True(_model.Perform(ResultAction.CloseWindow));
        _model.SelectPrevious();
        _answerClose(false);
        Assert.Equal("Couldn't switch to Größe", _model.Failure?.What);
        Assert.Equal(4ul, _model.Selected?.WindowId);
        Assert.DoesNotContain("dismiss", _asked);
    }

    [Fact]
    public void A_screen_reader_is_told_that_one_closed()
    {
        var told = new List<string>();
        _model.WindowClosed += told.Add;
        _model.ShowWindows();
        Assert.True(_model.Perform(ResultAction.CloseWindow));
        Assert.Empty(told);

        _answerClose(true);

        Assert.Equal(["Budget 2027.xlsx"], told);
    }

    [Fact]
    public void Their_scope_reads_them_before_it_lists_any_and_once_each_time_the_panel_is_shown()
    {
        _open.Insert(1, new OpenWindow(5, "New", "Notes", "Notes"));
        _model.ShowWindows();
        _model.PanelShowing(Now);
        _model.ReadWindowsIfDue();
        Assert.Equal(["read"], _asked);
        Assert.Equal([5, 2, 4, 3, 1], Ids);

        // Shown again with it kept: read anew, the first selected, and nothing moves after.
        _model.SelectNext();
        _model.PanelHidden(Now);
        _open.RemoveAll(window => window.Id == 5);
        _model.PanelShowing(Now);
        Assert.Equal([2, 4, 3, 1], Ids);
        Assert.Equal(0, _model.SelectedIndex);
        _model.ReadWindowsIfDue();
        Assert.Equal(["read", "read"], _asked);
    }

    [Fact]
    public void Read_once_the_panel_is_drawn_they_move_nothing_that_is_listed()
    {
        _model.Edit("budget");
        _model.PanelHidden(Now);
        _model.PanelShowing(Now);
        _open.Add(new OpenWindow(6, "Budget 2028", "Notes", "Notes"));

        _model.ReadWindowsIfDue();

        Assert.Equal([2, 3], Ids);
        _model.Edit("budget ");
        Assert.Equal([2, 6, 3], Ids);
    }
}
