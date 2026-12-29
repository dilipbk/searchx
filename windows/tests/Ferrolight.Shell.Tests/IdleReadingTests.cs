using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// The self-check's idle bar (#129): hidden and idle, the app uses under 0.1%
/// of one core, and a reading in which it had something to do is taken again.
/// </summary>
public class IdleReadingTests
{
    private static TimeSpan Milliseconds(double count) => TimeSpan.FromMilliseconds(count);

    private static IdleReading Used(double milliseconds) => new(TimeSpan.FromMilliseconds(milliseconds), IdleReading.Window);

    [Fact]
    public void A_window_starts_only_once_the_shell_has_settled_after_the_list_was_read()
    {
        Assert.Equal(TimeSpan.FromSeconds(10), IdleReading.ShellSettles);
        Assert.Equal(TimeSpan.FromSeconds(9), IdleReading.WaitBefore(TimeSpan.FromSeconds(1)));
        Assert.Equal(TimeSpan.Zero, IdleReading.WaitBefore(IdleReading.ShellSettles));
        Assert.Equal(TimeSpan.Zero, IdleReading.WaitBefore(TimeSpan.FromSeconds(33)));
    }

    [Fact]
    public void What_other_programs_wake_the_app_for_passes()
    {
        // The most measured on a CI runner in a window with nothing else going on was 22 ms.
        Assert.True(Used(0).Passes);
        Assert.True(Used(22).Passes);
        Assert.True(Used(31.9).Passes);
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
        Assert.False(Used(438).Counts(listReadings: 0, packageEvents: 320, saved: false, savedBefore: false));
        // With nothing reported the time is the app's own, and the check fails.
        Assert.True(Used(438).Counts(listReadings: 0, packageEvents: 0, saved: false, savedBefore: false));

        Assert.True(Used(16).Counts(listReadings: 0, packageEvents: 3, saved: false, savedBefore: false));
        Assert.False(Used(16).Counts(listReadings: 1, packageEvents: 0, saved: false, savedBefore: false));
    }

    [Fact]
    public void A_reading_past_the_bar_is_taken_again_once_when_the_index_was_saved_in_it()
    {
        Assert.False(Used(45).Counts(listReadings: 0, packageEvents: 0, saved: true, savedBefore: false));
        // Saved in the window before too, the time is the app's own, and the check fails.
        Assert.True(Used(45).Counts(listReadings: 0, packageEvents: 0, saved: true, savedBefore: true));
        Assert.True(Used(16).Counts(listReadings: 0, packageEvents: 0, saved: true, savedBefore: false));
    }

    [Fact]
    public void The_check_says_the_time_and_its_share_of_one_core()
    {
        Assert.Equal(
            "hidden and idle, the app used 12.8 ms of processor in 32 s (0.040% of one core; under 0.1% passes)",
            Used(12.8).Check);
    }

    [Fact]
    public void Time_not_used_by_a_thread_still_running_was_used_by_threads_that_ended()
    {
        Assert.Equal(Milliseconds(2), IdleReading.UsedByEndedThreads(Milliseconds(2), [TimeSpan.Zero, TimeSpan.Zero]));
        Assert.Equal(Milliseconds(1), IdleReading.UsedByEndedThreads(Milliseconds(2), [Milliseconds(1)]));
        Assert.Equal(TimeSpan.Zero, IdleReading.UsedByEndedThreads(Milliseconds(1), [Milliseconds(1)]));
    }

    [Fact]
    public void Threads_read_a_moment_apart_from_the_process_never_make_the_ended_threads_time_negative()
    {
        Assert.Equal(TimeSpan.Zero, IdleReading.UsedByEndedThreads(Milliseconds(1), [Milliseconds(2)]));
    }
}
