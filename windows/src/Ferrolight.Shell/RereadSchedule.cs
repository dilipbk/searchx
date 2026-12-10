namespace Ferrolight.Shell;

/// <summary>
/// When Start's app list is read again after a change (#121): the first
/// reading <c>delays[0]</c> milliseconds after the last change of a burst, then
/// each further one its own delay after the reading before. Windows catalogues
/// a shortcut added or removed on its own schedule, which on a slow PC can be
/// many seconds, so one reading soon after a change can miss it. A new change
/// starts over. Times are milliseconds on any steady clock, such as
/// Environment.TickCount64; the waiting thread asks how long to wait and sleeps
/// that long, so nothing polls.
/// </summary>
public sealed class RereadSchedule(IReadOnlyList<long> delays)
{
    private long? _due;
    private int _next;

    /// <summary>From a change to the last reading after it, if nothing else changes.</summary>
    public long Span => delays.Sum();

    /// <summary>When the last reading is due if nothing else changes; null when none is pending.</summary>
    public long? QuietAt => _due is long due ? due + delays.Skip(_next + 1).Sum() : null;

    /// <summary>Something changed at <paramref name="now"/>.</summary>
    public void Changed(long now)
    {
        _next = 0;
        _due = now + delays[0];
    }

    /// <summary>How long to wait from <paramref name="now"/> until a reading is due; null when none is pending.</summary>
    public long? WaitFor(long now) => _due is long due ? Math.Max(0, due - now) : null;

    /// <summary>Whether a reading is due at <paramref name="now"/>; if so, it is taken and the next one scheduled after it.</summary>
    public bool TakeDue(long now)
    {
        if (_due is not long due || now < due)
        {
            return false;
        }
        _next++;
        _due = _next < delays.Count ? now + delays[_next] : null;
        return true;
    }
}
