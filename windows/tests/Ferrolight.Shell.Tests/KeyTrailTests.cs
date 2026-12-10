using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// The self-check's key trail (#121): the keys it sent and the keys the panel
/// read, each stamped with when, kept so that a failed check can say what
/// happened to its keys since the last time the trail was read.
/// </summary>
public class KeyTrailTests
{
    [Fact]
    public void Reading_gives_what_was_added_since_the_last_read_with_its_time()
    {
        var trail = new KeyTrail(capacity: 10);
        trail.Add(TimeSpan.FromMilliseconds(1200), "sent Ctrl down");
        trail.Add(TimeSpan.FromMilliseconds(1234), "read K down, Control held");

        Assert.Equal(["1.200 s  sent Ctrl down", "1.234 s  read K down, Control held"], trail.TakeNew());
        Assert.Empty(trail.TakeNew());

        trail.Add(TimeSpan.FromSeconds(2), "sent Ctrl up");
        Assert.Equal(["2.000 s  sent Ctrl up"], trail.TakeNew());
    }

    [Fact]
    public void Only_the_newest_are_kept_and_it_says_how_many_were_left_out()
    {
        var trail = new KeyTrail(capacity: 2);
        for (var i = 1; i <= 5; i++)
        {
            trail.Add(TimeSpan.FromSeconds(i), $"key {i}");
        }

        Assert.Equal(["(3 earlier left out)", "4.000 s  key 4", "5.000 s  key 5"], trail.TakeNew());
    }

    [Fact]
    public void It_can_be_added_to_from_several_threads()
    {
        var trail = new KeyTrail(capacity: 10_000);
        Parallel.For(0, 1000, i => trail.Add(TimeSpan.FromMilliseconds(i), "key"));

        Assert.Equal(1000, trail.TakeNew().Count);
    }
}
