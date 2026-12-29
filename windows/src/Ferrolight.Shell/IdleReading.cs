using System.Globalization;

namespace Ferrolight.Shell;

/// <summary>
/// One reading of the processor time the app used while hidden and idle, over
/// <paramref name="Length"/>, judged against the bar of under 0.1% of one core
/// (#129). The time is exact, counted in the processor's cycles.
/// </summary>
public sealed record IdleReading(TimeSpan Used, TimeSpan Length)
{
    /// <summary>
    /// How long a window is: the bar is then 32 ms. What wakes the app while
    /// nothing is done with it, such as other programs' logs on the drives, added
    /// at most 22 ms on a CI runner.
    /// </summary>
    public static TimeSpan Window { get; } = TimeSpan.FromSeconds(32);

    /// <summary>
    /// How long after a reading of the app list the shell may still work inside
    /// the app, on a thread of its own (#219). A window that starts sooner
    /// counts that work as idle. Measured, it had stopped 1 s after the list's
    /// last reading; 10 s leaves room for a slower runner.
    /// </summary>
    public static TimeSpan ShellSettles { get; } = TimeSpan.FromSeconds(10);

    /// <summary>How long to wait before a window, the list having been read <paramref name="sinceRead"/> ago.</summary>
    public static TimeSpan WaitBefore(TimeSpan sinceRead) =>
        sinceRead >= ShellSettles ? TimeSpan.Zero : ShellSettles - sinceRead;

    /// <summary>Whether the app used under 0.1% of one core.</summary>
    public bool Passes => Used.Ticks * 1000 < Length.Ticks;

    /// <summary>
    /// Whether this reading says how the app does when idle, or must be taken
    /// again: not when the app list was read in it, and not when it is past the
    /// bar while Windows reported <paramref name="packageEvents"/> steps of
    /// installing Store apps, each of which wakes the app (#219), or while the
    /// index was saved, all of it at once, as another program had made or removed
    /// a file on the drives. That excuses one window only: if the index was also
    /// <paramref name="savedBefore"/>, in the window before, the reading counts,
    /// so an app that saves it over and over still fails.
    /// </summary>
    public bool Counts(int listReadings, int packageEvents, bool saved, bool savedBefore) =>
        listReadings == 0 && (Passes || (packageEvents == 0 && (!saved || savedBefore)));

    /// <summary>The self-check's line for this reading.</summary>
    public string Check => string.Create(
        CultureInfo.InvariantCulture,
        $"hidden and idle, the app used {Used.TotalMilliseconds:0.0} ms of processor in {Length.TotalSeconds:0} s ({Used / Length * 100:0.000}% of one core; under 0.1% passes)");

    /// <summary>
    /// The part of <paramref name="used"/>, the whole process's time over a
    /// window, that no thread still running at its end accounts for, given
    /// what each of those used over it: the time of threads that ended
    /// meanwhile, including any that started and ended within it. The threads
    /// are read a moment after the process, so the result is never below zero.
    /// </summary>
    public static TimeSpan UsedByEndedThreads(TimeSpan used, IEnumerable<TimeSpan> eachStillRunning)
    {
        var rest = used - eachStillRunning.Aggregate(TimeSpan.Zero, (sum, one) => sum + one);
        return rest > TimeSpan.Zero ? rest : TimeSpan.Zero;
    }
}
