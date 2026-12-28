using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// The self-check's idle bar (#129): hidden and idle, the app uses under 0.1%
/// of one core. Windows charges processor time in whole ticks of 15.625 ms, so
/// the window is long enough that a stray tick or two stays under the bar,
/// while steady work still goes past it.
/// </summary>
public class IdleReadingTests
{
    private static TimeSpan Ticks(int count) => IdleReading.Tick * count;

    [Fact]
    public void A_window_starts_only_once_the_shell_has_settled_after_the_list_was_read()
    {
        Assert.Equal(TimeSpan.FromSeconds(10), IdleReading.ShellSettles);
        Assert.Equal(TimeSpan.FromSeconds(9), IdleReading.WaitBefore(TimeSpan.FromSeconds(1)));
        Assert.Equal(TimeSpan.Zero, IdleReading.WaitBefore(IdleReading.ShellSettles));
        Assert.Equal(TimeSpan.Zero, IdleReading.WaitBefore(TimeSpan.FromSeconds(33)));
    }

    [Fact]
    public void A_tick_is_Windows_default_clock_interval()
    {
        Assert.Equal(TimeSpan.FromMilliseconds(15.625), IdleReading.Tick);
    }

    [Fact]
    public void The_window_is_the_shortest_whole_number_of_seconds_in_which_two_ticks_stay_under_the_bar()
    {
        Assert.Equal(TimeSpan.FromSeconds(32), IdleReading.Window);
        Assert.True(new IdleReading(Ticks(2), IdleReading.Window).Passes);
        Assert.False(new IdleReading(Ticks(2), IdleReading.Window - TimeSpan.FromSeconds(1)).Passes);
    }

    [Theory]
    [InlineData(0)]
    [InlineData(1)]
    [InlineData(2)]
    public void A_stray_tick_or_two_passes(int ticks)
    {
        Assert.True(new IdleReading(Ticks(ticks), IdleReading.Window).Passes);
    }

    [Fact]
    public void The_reading_that_failed_on_arm64_passes()
    {
        // Run 48571205468: 31 ms, two ticks, with nothing else wrong.
        Assert.True(new IdleReading(TimeSpan.FromTicks(312_500), IdleReading.Window).Passes);
    }

    [Fact]
    public void Three_ticks_fail()
    {
        Assert.False(new IdleReading(Ticks(3), IdleReading.Window).Passes);
    }

    [Fact]
    public void Work_at_the_bar_or_above_fails()
    {
        Assert.False(new IdleReading(IdleReading.Window / 1000, IdleReading.Window).Passes);
        Assert.False(new IdleReading(IdleReading.Window / 500, IdleReading.Window).Passes);
        // #121's larger reading.
        Assert.False(new IdleReading(TimeSpan.FromMilliseconds(125), IdleReading.Window).Passes);
    }

    [Fact]
    public void A_reading_past_the_bar_is_taken_again_while_Store_apps_are_installed()
    {
        // Windows installed Store apps on a CI runner: 320 steps of it reported in 32 s, 438 ms used hearing of them.
        var busy = new IdleReading(TimeSpan.FromMilliseconds(438), IdleReading.Window);
        Assert.False(busy.Counts(listReadings: 0, packageEvents: 320));
        // With nothing reported the time is the app's own, and the check fails.
        Assert.True(busy.Counts(listReadings: 0, packageEvents: 0));

        var idle = new IdleReading(Ticks(1), IdleReading.Window);
        Assert.True(idle.Counts(listReadings: 0, packageEvents: 3));
        Assert.False(idle.Counts(listReadings: 1, packageEvents: 0));
    }

    [Fact]
    public void A_reading_is_counted_in_whole_ticks()
    {
        Assert.Equal(0, new IdleReading(TimeSpan.Zero, IdleReading.Window).WholeTicks);
        Assert.Equal(1, new IdleReading(Ticks(1), IdleReading.Window).WholeTicks);
        Assert.Equal(2, new IdleReading(TimeSpan.FromMilliseconds(31), IdleReading.Window).WholeTicks);
        Assert.Equal(8, new IdleReading(TimeSpan.FromMilliseconds(125), IdleReading.Window).WholeTicks);
    }

    [Fact]
    public void The_check_says_the_time_its_ticks_and_its_share_of_one_core()
    {
        Assert.Equal(
            "hidden and idle, the app used 31 ms of processor (2 ticks of 15.6 ms) in 32 s (0.098% of one core; under 0.1% passes)",
            new IdleReading(Ticks(2), IdleReading.Window).Check);
        Assert.Equal(
            "hidden and idle, the app used 16 ms of processor (1 tick of 15.6 ms) in 32 s (0.049% of one core; under 0.1% passes)",
            new IdleReading(Ticks(1), IdleReading.Window).Check);
    }

    [Fact]
    public void Time_not_used_by_a_thread_still_running_was_used_by_threads_that_ended()
    {
        // In the failing run every thread still running read 0 ms, so all 31 ms went to threads that ended.
        Assert.Equal(Ticks(2), IdleReading.UsedByEndedThreads(Ticks(2), [TimeSpan.Zero, TimeSpan.Zero]));
        Assert.Equal(Ticks(1), IdleReading.UsedByEndedThreads(Ticks(2), [Ticks(1)]));
        Assert.Equal(TimeSpan.Zero, IdleReading.UsedByEndedThreads(Ticks(1), [Ticks(1)]));
    }

    [Fact]
    public void Threads_read_a_moment_apart_from_the_process_never_make_the_ended_threads_time_negative()
    {
        Assert.Equal(TimeSpan.Zero, IdleReading.UsedByEndedThreads(Ticks(1), [Ticks(2)]));
    }
}
