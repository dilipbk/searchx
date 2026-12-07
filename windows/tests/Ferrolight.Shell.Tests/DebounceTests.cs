using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>Waiting for changes to settle before the app list is read again.</summary>
public class DebounceTests
{
    [Fact]
    public void Nothing_is_due_until_a_change_arrives()
    {
        var debounce = new Debounce(1000);
        Assert.Null(debounce.WaitFor(0));
        Assert.False(debounce.TakeDue(5000));
    }

    [Fact]
    public void A_change_is_due_after_the_delay()
    {
        var debounce = new Debounce(1000);
        debounce.Signal(100);
        Assert.Equal(1000, debounce.WaitFor(100));
        Assert.Equal(400, debounce.WaitFor(700));
        Assert.False(debounce.TakeDue(1099));
        Assert.True(debounce.TakeDue(1100));
        Assert.False(debounce.TakeDue(1200));
        Assert.Null(debounce.WaitFor(1200));
    }

    [Fact]
    public void Each_further_change_waits_the_delay_again()
    {
        var debounce = new Debounce(1000);
        debounce.Signal(0);
        debounce.Signal(800);
        Assert.False(debounce.TakeDue(1000));
        Assert.True(debounce.TakeDue(1800));
    }

    [Fact]
    public void A_late_wake_waits_no_longer()
    {
        var debounce = new Debounce(1000);
        debounce.Signal(0);
        Assert.Equal(0, debounce.WaitFor(5000));
    }
}
