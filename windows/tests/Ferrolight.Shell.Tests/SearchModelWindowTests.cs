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
                BringForward = id =>
                {
                    _asked.Add($"forward {id}");
                    return _open.Any(window => window.Id == id);
                },
                CloseWindow = (id, answered) =>
                {
                    _asked.Add($"close {id}");
                    _answerClose = closed =>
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
    }

    public void Dispose() => _core.Dispose();

    private void Give() => Assert.True(_core.SetWindows(_open, current: 1));

    private ulong[] Ids => _model.Results.Select(result => result.WindowId).ToArray();

    [Fact]
    public void Their_scope_lists_them_the_one_before_the_current_first()
    {
        _model.ShowWindows();

        Assert.True(_model.ShowsWindows);
        Assert.Equal([2, 3, 4, 1], Ids);
        Assert.Equal(0, _model.SelectedIndex);
        Assert.Equal(["Budget 2027.xlsx", "Trip budget", "Größe", "Inbox"], _model.Results.Select(result => result.Name));
        Assert.Equal(["Excel", "Notes · Minimized", "Edge · On another desktop", "Mail"], _model.Results.Select(result => ResultText.Subtitle(result)));
        Assert.Equal("MSEdge", _model.Results[2].Locator);
        Assert.Contains("Trip budget, Notes · Minimized, Window", ResultText.Spoken(_model.Results[1], 1, 4));

        _model.Cancel();
        Assert.Equal(["dismiss"], _asked);
    }

    [Fact]
    public void With_none_open_their_scope_says_so()
    {
        Assert.True(_core.SetWindows([]));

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

        Assert.Equal(["forward 3", "dismiss"], _asked);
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

        Assert.Equal(["forward 2"], _asked);
        Assert.Equal(new ActionFailure("Couldn't find Budget 2027.xlsx", "It was closed"), _model.Failure);
    }

    [Fact]
    public void Several_are_closed_in_a_row_and_the_panel_stays()
    {
        _model.ShowWindows();
        _model.SelectNext();

        Assert.True(_model.Perform(ResultAction.CloseWindow));
        Assert.Equal([2, 3, 4, 1], Ids);
        _answerClose(true);
        Assert.Equal([2, 4, 1], Ids);
        Assert.Equal(4ul, _model.Selected?.WindowId);

        // Another selected while its app closes it stays selected.
        Assert.True(_model.Perform(ResultAction.CloseWindow));
        _model.SelectPrevious();
        _answerClose(true);
        Assert.Equal([2, 1], Ids);
        Assert.Equal(2ul, _model.Selected?.WindowId);
        Assert.Equal(["close 3", "close 4"], _asked);
    }

    [Fact]
    public void One_still_open_is_asking_something_so_it_comes_to_the_front()
    {
        _model.ShowWindows();

        Assert.True(_model.Perform(ResultAction.CloseWindow));
        _answerClose(false);

        Assert.Equal(["close 2", "forward 2", "dismiss"], _asked);
    }

    [Fact]
    public void An_answer_once_the_panel_is_hidden_or_shows_something_else_does_nothing()
    {
        _model.ShowWindows();
        Assert.True(_model.Perform(ResultAction.CloseWindow));
        _model.Edit("edge");
        _answerClose(false);
        Assert.Equal(["close 2"], _asked);

        _model.ShowWindows();
        Assert.True(_model.Perform(ResultAction.CloseWindow));
        _model.Cancel();
        _answerClose(false);
        Assert.Equal(["close 2", "close 2", "dismiss"], _asked);
    }

    [Fact]
    public void Minimizing_keeps_it_listed_and_selected()
    {
        _model.ShowWindows();

        Assert.True(_model.Perform(ResultAction.MinimizeWindow));

        Assert.Equal(["minimize 2"], _asked);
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
    public void Read_anew_they_are_listed_at_once_but_nothing_moves_under_what_is_typed()
    {
        _model.ShowWindows();
        _model.SelectNext();
        Give();
        _model.WindowsRead();
        Assert.Equal(1, _model.SelectedIndex);

        _open.Insert(1, new OpenWindow(5, "New", "Notes", "Notes"));
        Give();
        _model.WindowsRead();
        Assert.Equal(5ul, Ids[0]);
        Assert.Equal(0, _model.SelectedIndex);

        _model.Edit("budget");
        _open.Add(new OpenWindow(6, "Budget 2028", "Notes", "Notes"));
        Give();
        _model.WindowsRead();
        Assert.Equal([2, 3], Ids);
        _model.Edit("budget ");
        Assert.Equal([2, 6, 3], Ids);

        // Kept from before, it is brought up to date.
        _model.PanelHidden(Now);
        _model.PanelShowing(Now);
        _open.RemoveAll(window => window.Id == 2);
        Give();
        _model.WindowsRead();
        Assert.Equal([6, 3], Ids);
    }
}
