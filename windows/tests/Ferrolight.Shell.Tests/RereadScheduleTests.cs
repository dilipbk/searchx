using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// When Start's app list is read again after a change (#121): once the changes
/// settle, then again further apart, as Windows can take many seconds to list a
/// shortcut just added or removed. A new change starts over.
/// </summary>
public class RereadScheduleTests
{
    private static RereadSchedule Make() => new([1000, 4000, 10000]);

    [Fact]
    public void Nothing_is_due_until_a_change_arrives()
    {
        var schedule = Make();
        Assert.Null(schedule.WaitFor(0));
        Assert.False(schedule.TakeDue(100_000));
        Assert.Null(schedule.QuietAt);
    }

    [Fact]
    public void After_a_change_the_list_is_read_at_each_delay_after_the_last_reading()
    {
        var schedule = Make();
        schedule.Changed(0);
        Assert.Equal(1000, schedule.WaitFor(0));
        Assert.False(schedule.TakeDue(999));
        Assert.True(schedule.TakeDue(1000));
        Assert.False(schedule.TakeDue(1000));

        Assert.Equal(4000, schedule.WaitFor(1000));
        Assert.True(schedule.TakeDue(5000));
        Assert.Equal(10_000, schedule.WaitFor(5000));
        Assert.True(schedule.TakeDue(15_000));

        Assert.Null(schedule.WaitFor(15_000));
        Assert.False(schedule.TakeDue(1_000_000));
    }

    [Fact]
    public void A_reading_taken_late_puts_the_next_after_it()
    {
        var schedule = Make();
        schedule.Changed(0);
        Assert.True(schedule.TakeDue(3000));
        Assert.Equal(4000, schedule.WaitFor(3000));
    }

    [Fact]
    public void A_change_starts_the_readings_over()
    {
        var schedule = Make();
        schedule.Changed(0);
        Assert.True(schedule.TakeDue(1000));
        Assert.True(schedule.TakeDue(5000));
        schedule.Changed(6000);
        Assert.Equal(1000, schedule.WaitFor(6000));
        Assert.True(schedule.TakeDue(7000));
        Assert.Equal(4000, schedule.WaitFor(7000));
    }

    [Fact]
    public void Changes_in_a_burst_are_read_once_a_delay_after_the_last()
    {
        var schedule = Make();
        schedule.Changed(0);
        schedule.Changed(600);
        Assert.False(schedule.TakeDue(1000));
        Assert.True(schedule.TakeDue(1600));
    }

    [Fact]
    public void It_says_when_the_last_reading_is_due_if_nothing_else_changes()
    {
        var schedule = Make();
        schedule.Changed(0);
        Assert.Equal(15_000, schedule.QuietAt);
        Assert.True(schedule.TakeDue(3000));
        Assert.Equal(17_000, schedule.QuietAt);
        Assert.True(schedule.TakeDue(7000));
        Assert.True(schedule.TakeDue(17_000));
        Assert.Null(schedule.QuietAt);
    }

    [Fact]
    public void The_whole_wait_is_the_sum_of_the_delays()
    {
        Assert.Equal(15_000, Make().Span);
    }
}
