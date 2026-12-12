namespace Ferrolight.Shell;

/// <summary>
/// The icons kept, at most a fixed number, dropping the least recently used
/// (#86). A fetched icon is kept until it is pushed out. A miss, when Windows
/// had no icon or fetching it failed, is kept only for
/// <see cref="RetryAfterMilliseconds"/>: long enough that a Result shown again
/// and again does not fetch it each time, short enough that a passing failure,
/// such as while Explorer restarts, does not leave every Result of that type on
/// its glyph for the rest of the session. Times are milliseconds on any steady
/// clock, such as Environment.TickCount64. Safe to use from several threads.
/// </summary>
public sealed class IconCache<TKey, TImage>(int capacity)
    where TKey : notnull
    where TImage : class
{
    /// <summary>How long a miss is kept before the icon is asked for again.</summary>
    public const long RetryAfterMilliseconds = 60_000;

    private readonly LruCache<TKey, (TImage? Image, long At)> _kept = new(capacity);
    private readonly HashSet<TKey> _failed = [];
    private readonly Lock _lock = new();

    /// <summary>
    /// The icon for <paramref name="key"/>, if fetched; a null inside means there
    /// was none at most <see cref="RetryAfterMilliseconds"/> before
    /// <paramref name="now"/>. False when it is to be asked for.
    /// </summary>
    public bool TryGet(TKey key, long now, out TImage? image)
    {
        if (_kept.TryGet(key, out var kept) && (kept.Image is not null || now - kept.At < RetryAfterMilliseconds))
        {
            image = kept.Image;
            return true;
        }
        image = null;
        return false;
    }

    /// <summary>Keeps what fetching <paramref name="key"/> gave at <paramref name="now"/>: its icon, or null for none.</summary>
    public void Set(TKey key, TImage? image, long now) => _kept.Set(key, (image, now));

    /// <summary>Whether this is the first time fetching <paramref name="key"/> failed, so the failure is told once.</summary>
    public bool FirstFailure(TKey key)
    {
        lock (_lock)
        {
            return _failed.Add(key);
        }
    }
}
