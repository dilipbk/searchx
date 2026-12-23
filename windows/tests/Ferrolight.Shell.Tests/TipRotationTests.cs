using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// When the Preview shows a Tip, and when the next one comes (ADR 0013): the
/// core says which Tip is next; the panel asks for one when it opens with the
/// Preview on and nothing selected, and every 7 seconds while it stays so. With
/// Windows' animations off it changes only at the next opening, with no fade.
/// Run here on a clock of its own.
/// </summary>
public sealed class TipRotationTests
{
    private readonly ManualClock _clock = new();
    private readonly List<Tip> _given = [];
    private readonly TipRotation _tips;
    private int _changes;
    private int _next;

    public TipRotationTests()
    {
        _tips = new TipRotation(Next, _clock.After);
        _tips.Changed += () => _changes++;
    }

    private Tip Next()
    {
        var tip = new Tip($"Tip {_next}", $"Text {_next}", (TipSign)(_next % 13));
        _next++;
        _given.Add(tip);
        return tip;
    }

    [Fact]
    public void Opening_with_nothing_selected_asks_the_core_for_a_tip_shown_at_once()
    {
        _tips.Update(wanted: true);

        Assert.Equal("Tip 0", _tips.Shown?.Title);
        Assert.False(_tips.ChangesInMotion);
        Assert.Single(_given);
        Assert.Equal(1, _changes);
    }

    [Fact]
    public void Drawn_again_in_the_same_state_it_asks_nothing_more()
    {
        _tips.Update(wanted: true);
        _tips.Update(wanted: true);

        Assert.Single(_given);
        Assert.Equal(1, _changes);
    }

    [Fact]
    public void Every_seven_seconds_the_next_tip_changes_in_motion()
    {
        _tips.Update(wanted: true);

        _clock.Advance(TimeSpan.FromSeconds(6.9));
        Assert.Equal("Tip 0", _tips.Shown?.Title);
        _clock.Advance(TimeSpan.FromSeconds(0.1));
        Assert.Equal("Tip 1", _tips.Shown?.Title);
        Assert.True(_tips.ChangesInMotion);
        _clock.Advance(TimeSpan.FromSeconds(7));
        Assert.Equal("Tip 2", _tips.Shown?.Title);
        Assert.Equal(3, _changes);
        Assert.Equal(TimeSpan.FromSeconds(7), TipRotation.Period);
    }

    [Fact]
    public void Selecting_a_result_takes_the_tip_away_at_once_and_stops_the_clock()
    {
        _tips.Update(wanted: true);

        _tips.Update(wanted: false);

        Assert.Null(_tips.Shown);
        Assert.Equal(0, _clock.Waiting);
        _clock.Advance(TimeSpan.FromSeconds(30));
        Assert.Single(_given);
    }

    [Fact]
    public void Nothing_selected_again_brings_back_the_same_tip_and_its_seven_seconds_start_again()
    {
        _tips.Update(wanted: true);
        _clock.Advance(TimeSpan.FromSeconds(5));
        _tips.Update(wanted: false);

        _tips.Update(wanted: true);

        Assert.Equal("Tip 0", _tips.Shown?.Title);
        Assert.False(_tips.ChangesInMotion);
        Assert.Single(_given);
        _clock.Advance(TimeSpan.FromSeconds(6.9));
        Assert.Equal("Tip 0", _tips.Shown?.Title);
        _clock.Advance(TimeSpan.FromSeconds(0.1));
        Assert.Equal("Tip 1", _tips.Shown?.Title);
    }

    [Fact]
    public void Each_opening_goes_on_to_the_next_tip()
    {
        _tips.Update(wanted: true);
        _tips.PanelHidden();

        Assert.Null(_tips.Shown);
        Assert.Equal(0, _clock.Waiting);
        _tips.Update(wanted: true);

        Assert.Equal("Tip 1", _tips.Shown?.Title);
        Assert.False(_tips.ChangesInMotion);
    }

    [Fact]
    public void Opened_with_a_result_selected_no_tip_is_asked_for()
    {
        _tips.Update(wanted: false);

        Assert.Null(_tips.Shown);
        Assert.Empty(_given);
        Assert.Equal(0, _changes);
    }

    [Fact]
    public void With_animations_off_the_tip_stays_until_the_next_opening()
    {
        _tips.AnimationsOn = () => false;
        _tips.Update(wanted: true);

        Assert.Equal("Tip 0", _tips.Shown?.Title);
        Assert.Equal(0, _clock.Waiting);
        _clock.Advance(TimeSpan.FromMinutes(1));
        Assert.Equal("Tip 0", _tips.Shown?.Title);

        _tips.PanelHidden();
        _tips.Update(wanted: true);
        Assert.Equal("Tip 1", _tips.Shown?.Title);
        Assert.False(_tips.ChangesInMotion);
    }

    [Fact]
    public void Animations_turned_off_while_it_shows_stop_the_change_at_the_next_tick()
    {
        _tips.Update(wanted: true);
        _tips.AnimationsOn = () => false;

        _clock.Advance(TimeSpan.FromSeconds(7));

        Assert.Equal("Tip 0", _tips.Shown?.Title);
        Assert.Equal(0, _clock.Waiting);
    }

    [Fact]
    public void A_core_that_gives_no_tip_leaves_the_place_empty()
    {
        var tips = new TipRotation(() => throw new InvalidOperationException("The core gave no Tip."), _clock.After);

        tips.Update(wanted: true);

        Assert.Null(tips.Shown);
        Assert.Equal(0, _clock.Waiting);
    }

    /// <summary>A clock moved by hand, for the timers the rotation sets.</summary>
    private sealed class ManualClock
    {
        private readonly List<Timer> _timers = [];
        private TimeSpan _now;

        public int Waiting => _timers.Count(timer => !timer.Stopped);

        public IDisposable After(TimeSpan delay, Action act)
        {
            var timer = new Timer(_now + delay, act);
            _timers.Add(timer);
            return timer;
        }

        public void Advance(TimeSpan time)
        {
            var until = _now + time;
            while (_timers.Where(timer => !timer.Stopped && timer.At <= until).OrderBy(timer => timer.At).FirstOrDefault() is { } due)
            {
                _now = due.At;
                due.Dispose();
                due.Act();
            }
            _now = until;
        }

        private sealed class Timer(TimeSpan at, Action act) : IDisposable
        {
            public TimeSpan At { get; } = at;
            public Action Act { get; } = act;
            public bool Stopped { get; private set; }

            public void Dispose() => Stopped = true;
        }
    }
}

/// <summary>The rotation over a real core: its Tips, in Windows' words, in its order.</summary>
public sealed class TipRotationCoreTests : IDisposable
{
    private readonly Boundary.Core _core = new();

    public void Dispose() => _core.Dispose();

    [Fact]
    public void The_first_opening_shows_the_cores_first_tip_and_the_next_opening_the_one_after()
    {
        var model = new SearchModel(_core, _ => { }, () => { }, _ => true);
        var tips = new TipRotation(model.NextTip, (_, _) => new Timer(_ => { }));

        tips.Update(wanted: true);
        Assert.Equal(new Tip("Narrow with /", "Type / to see what you can search alone, then press Tab. Typing clip, app or file works too.", TipSign.Slash), tips.Shown);
        tips.PanelHidden();
        tips.Update(wanted: true);
        Assert.Equal(TipSign.EqualsSign, tips.Shown?.Sign);
    }
}
