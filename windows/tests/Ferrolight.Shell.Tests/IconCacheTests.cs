using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// The icons kept (#86): a fetched icon is kept until pushed out, but a miss,
/// whether Windows had no icon or fetching it failed, only for a while, so a
/// failure while Explorer restarts does not leave every Result of that type on
/// its glyph for the rest of the session.
/// </summary>
public class IconCacheTests
{
    private const long RetryAfter = IconCache<string, string>.RetryAfterMilliseconds;

    [Fact]
    public void Nothing_is_known_before_it_is_fetched()
    {
        var cache = new IconCache<string, string>(4);
        Assert.False(cache.TryGet("pdf", now: 0, out _));
    }

    [Fact]
    public void A_fetched_icon_is_kept()
    {
        var cache = new IconCache<string, string>(4);
        cache.Set("pdf", "pdf icon", now: 0);

        Assert.True(cache.TryGet("pdf", now: RetryAfter * 100, out var icon));
        Assert.Equal("pdf icon", icon);
    }

    [Fact]
    public void A_miss_is_known_for_a_while_so_it_is_not_fetched_again_at_once()
    {
        var cache = new IconCache<string, string>(4);
        cache.Set("folder", null, now: 1_000);

        Assert.True(cache.TryGet("folder", now: 1_000 + RetryAfter - 1, out var icon));
        Assert.Null(icon);
    }

    [Fact]
    public void After_a_while_a_miss_is_forgotten_so_the_icon_is_asked_for_again()
    {
        var cache = new IconCache<string, string>(4);
        cache.Set("folder", null, now: 1_000);

        Assert.False(cache.TryGet("folder", now: 1_000 + RetryAfter, out _));

        cache.Set("folder", "folder icon", now: 1_000 + RetryAfter);
        Assert.True(cache.TryGet("folder", now: 1_000 + RetryAfter * 10, out var icon));
        Assert.Equal("folder icon", icon);
    }

    [Fact]
    public void Past_its_capacity_the_least_recently_used_is_dropped()
    {
        var cache = new IconCache<string, string>(2);
        cache.Set("a", "A", now: 0);
        cache.Set("b", "B", now: 0);
        Assert.True(cache.TryGet("a", now: 0, out _));
        cache.Set("c", "C", now: 0);

        Assert.True(cache.TryGet("a", now: 0, out _));
        Assert.False(cache.TryGet("b", now: 0, out _));
        Assert.True(cache.TryGet("c", now: 0, out _));
    }

    [Fact]
    public void Only_the_first_failure_of_each_icon_is_told()
    {
        var cache = new IconCache<string, string>(4);

        Assert.True(cache.FirstFailure("pdf"));
        Assert.False(cache.FirstFailure("pdf"));
        Assert.True(cache.FirstFailure("folder"));
    }
}
