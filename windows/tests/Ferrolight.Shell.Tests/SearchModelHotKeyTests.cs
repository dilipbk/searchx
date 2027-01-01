using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// What pressing the hotkey of an Item or a Quicklink does (ADR 0020), whatever app is
/// in front, as the Mac's SearchModelHotKeyTests. Opening, running and switching to an
/// app are stand-ins that record what they were asked.
/// </summary>
public sealed class SearchModelHotKeyTests : IDisposable
{
    private static readonly Result Gone = new(
        "Photoshop was not found", "Photoshop", Kind.App, Tier.None, Note: "It was moved or removed, or its drive is not connected", IsChoosable: false);

    private readonly Boundary.Core _core = new();
    private readonly SearchModel _model;
    private readonly List<string> _opened = [];
    private readonly List<SystemCommand> _ran = [];
    private readonly List<string> _switched = [];
    private readonly List<Result> _asked = [];
    private int _dismissed, _shown;
    private ActionFailure? _failing;
    private AppSwitch _does = AppSwitch.NoWindow;

    public SearchModelHotKeyTests()
    {
        _core.ReplaceItems(Kind.App, [new Item("Paint", "paint"), new Item("Notepad", "notepad")]);
        _core.ReplaceItems(Kind.Command, SystemCommands.Items);
        _model = new SearchModel(_core, Open, () => _dismissed++, _ => true, actions: new SystemActions
        {
            Run = command =>
            {
                Assert.Equal(1, _dismissed);
                _ran.Add(command);
            },
            SwitchTo = aumid =>
            {
                _switched.Add(aumid);
                return _does;
            },
            SetKeys = _asked.Add,
        });
        _model.ShownByHotKey += () => _shown++;
    }

    public void Dispose() => _core.Dispose();

    private void Open(Result result)
    {
        _opened.Add(result.Name);
        if (_failing is { } failure)
        {
            _model.Fail(failure);
        }
    }

    private Result Named(string name) => _core.Search(name, 5).First(result => result.Name == name);

    private string[] Used => _core.Search("", 5).Select(result => result.Name).ToArray();

    private string[] Listed => _model.Results.Select(result => result.Name).ToArray();

    [Fact]
    public void An_app_with_no_window_is_opened_as_a_use_of_it_and_the_query_kept_is_left_as_it_is()
    {
        _model.Edit("pai");

        _model.Press(Named("Notepad"));

        Assert.Equal(["notepad"], _switched);
        Assert.Equal(["Notepad"], _opened);
        Assert.Equal((1, 0), (_dismissed, _shown));
        Assert.Equal("pai", _model.Query);
        Assert.Equal("Paint", _model.Results[0].Name);
        Assert.Equal(["Notepad"], Used);
        Assert.False(Named("Notepad").Forgettable, "nothing was typed to learn from");
    }

    [Fact]
    public void A_running_app_is_brought_to_the_front_instead_of_opened_and_that_is_a_use_of_it()
    {
        _does = AppSwitch.BroughtToFront;
        _model.Press(Named("Notepad"));
        Assert.Empty(_opened);
        Assert.Equal(1, _dismissed);
        Assert.Equal(["Notepad"], Used);
    }

    [Fact]
    public void An_app_in_front_is_minimised_and_not_counted_as_a_use()
    {
        _does = AppSwitch.Minimised;
        _model.Press(Named("Notepad"));
        Assert.Empty(_opened);
        Assert.Equal(1, _dismissed);
        Assert.Empty(Used);
    }

    [Fact]
    public void Enter_opens_a_running_app_as_before()
    {
        _does = AppSwitch.BroughtToFront;
        _model.Edit("notepad");
        _model.OpenSelection();
        Assert.Equal(["Notepad"], _opened);
        Assert.Empty(_switched);
    }

    [Fact]
    public void A_command_runs_once_the_panel_is_gone()
    {
        _model.Press(Named("Sleep"));
        Assert.Equal([SystemCommand.Sleep], _ran);
        Assert.Equal(0, _shown);
    }

    [Fact]
    public void A_command_that_asks_is_shown_alone_asking_and_only_enter_runs_it()
    {
        _model.Edit("pai");
        var restart = Named("Restart");
        for (var press = 1; press <= 2; press++)
        {
            _model.Press(restart);
            Assert.Empty(_ran);
            Assert.Equal(press, _shown);
            Assert.Equal("", _model.Query);
            Assert.Equal(["Restart"], Listed);
            Assert.Equal("Restart", _model.Confirming?.Name);
            Assert.Equal(0, _model.SelectedIndex);
        }
        // As the panel does as it is shown.
        _model.PanelShowing(DateTimeOffset.Now);
        _model.Refresh();
        Assert.Equal("Restart", _model.Confirming?.Name);

        _model.OpenSelection();
        Assert.Equal([SystemCommand.Restart], _ran);
    }

    [Fact]
    public void Esc_on_what_a_hotkey_showed_goes_back_to_the_app_in_front()
    {
        _model.Press(Named("Restart"));
        _model.Cancel();
        Assert.Equal(1, _dismissed);
        Assert.Empty(_ran);
    }

    [Fact]
    public void An_item_that_is_gone_is_named_in_a_notice_until_something_is_typed()
    {
        _model.Press(Gone);
        Assert.Equal(1, _shown);
        _model.PanelShowing(DateTimeOffset.Now);
        _model.Refresh();
        Assert.Equal([Gone.Name], Listed);
        Assert.True(_model.ShowsAlone);
        _model.OpenSelection();
        Assert.False(_model.ToggleActions());
        Assert.Empty(_opened);
        Assert.Equal(0, _dismissed);

        _model.Edit("pai");
        Assert.Equal("Paint", Listed[0]);
        _model.Edit("");
        Assert.Empty(Listed);
    }

    [Fact]
    public void What_a_hotkey_showed_is_gone_the_next_time_the_panel_is_shown()
    {
        _model.Press(Gone);
        _model.PanelHidden(DateTimeOffset.Now);
        _model.PanelShowing(DateTimeOffset.Now);
        Assert.Empty(Listed);
    }

    [Fact]
    public void A_quicklink_that_waits_for_its_words_is_shown_with_its_keyword_in_the_field()
    {
        using var data = new TempFolder("hotkey-quicklink");
        Assert.True(_core.SetDataDirectory(data.Path));
        _model.PanelHidden(DateTimeOffset.Now.AddHours(-1));

        _model.Press(Named("Google"));
        _model.PanelShowing(DateTimeOffset.Now);

        Assert.Equal(1, _shown);
        Assert.Equal("g ", _model.FieldText);
        Assert.Empty(_opened);
        Assert.Equal(0, _dismissed);
    }

    [Fact]
    public void What_cannot_be_opened_is_shown_alone_saying_why_and_enter_tries_again()
    {
        _failing = ActionFailure.Gone("Couldn't open Notepad");
        _model.Edit("pai");
        _model.Press(Named("Notepad"));

        Assert.Equal(_failing, _model.Failure);
        Assert.Equal(["Notepad"], Listed);
        Assert.Equal(0, _model.SelectedIndex);
        Assert.Equal(0, _dismissed);
        Assert.Empty(Used);

        _failing = null;
        _model.OpenSelection();
        Assert.Equal(["Notepad", "Notepad"], _opened);
        Assert.Equal(1, _dismissed);
        Assert.Null(_model.Failure);
    }

    [Fact]
    public void A_command_that_fails_is_shown_alone_saying_why()
    {
        _model.Press(Named("Sleep"));
        _model.Fail(ActionFailure.Of(SystemCommand.Sleep));
        Assert.NotNull(_model.Failure);
        Assert.Equal(["Sleep"], Listed);
    }

    [Fact]
    public void Set_keyword_or_hotkey_hides_the_panel_and_asks_for_the_item()
    {
        _model.Edit("notepad");
        Assert.True(_model.Perform(ResultAction.SetKeys));
        Assert.Equal(["notepad"], _asked.Select(result => result.Locator));
        Assert.Equal(1, _dismissed);
        Assert.Empty(_opened);
    }
}
