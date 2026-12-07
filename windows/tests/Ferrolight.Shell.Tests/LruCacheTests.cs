using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>The bounded cache icons are kept in.</summary>
public class LruCacheTests
{
    [Fact]
    public void Keeps_what_was_put_in()
    {
        var cache = new LruCache<string, int>(2);
        cache.Set("a", 1);
        Assert.True(cache.TryGet("a", out var value));
        Assert.Equal(1, value);
        Assert.False(cache.TryGet("b", out _));
    }

    [Fact]
    public void Drops_the_least_recently_used_when_full()
    {
        var cache = new LruCache<string, int>(2);
        cache.Set("a", 1);
        cache.Set("b", 2);
        cache.TryGet("a", out _);
        cache.Set("c", 3);
        Assert.True(cache.TryGet("a", out _));
        Assert.False(cache.TryGet("b", out _));
        Assert.True(cache.TryGet("c", out _));
        Assert.Equal(2, cache.Count);
    }

    [Fact]
    public void Setting_a_key_again_replaces_its_value()
    {
        var cache = new LruCache<string, int>(2);
        cache.Set("a", 1);
        cache.Set("a", 5);
        Assert.True(cache.TryGet("a", out var value));
        Assert.Equal(5, value);
        Assert.Equal(1, cache.Count);
    }

    [Fact]
    public void Clear_empties_it()
    {
        var cache = new LruCache<string, int>(2);
        cache.Set("a", 1);
        cache.Clear();
        Assert.Equal(0, cache.Count);
        Assert.False(cache.TryGet("a", out _));
    }
}
