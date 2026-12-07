namespace Ferrolight.Shell;

/// <summary>
/// Waits for a burst of changes to settle: what changed is acted on once,
/// <c>delay</c> milliseconds after the last change. Times are milliseconds on
/// any steady clock, such as Environment.TickCount64. The waiting thread asks
/// how long to wait and sleeps that long, so nothing polls.
/// </summary>
public sealed class Debounce(long delay)
{
    private long? _due;

    /// <summary>A change arrived at <paramref name="now"/>.</summary>
    public void Signal(long now) => _due = now + delay;

    /// <summary>How long to wait from <paramref name="now"/> until a change is due; null when none is pending.</summary>
    public long? WaitFor(long now) => _due is long due ? Math.Max(0, due - now) : null;

    /// <summary>Whether a change is due at <paramref name="now"/>; if so, it is taken and no longer pending.</summary>
    public bool TakeDue(long now)
    {
        if (_due is long due && now >= due)
        {
            _due = null;
            return true;
        }
        return false;
    }
}
