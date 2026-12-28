using System.Globalization;

namespace Ferrolight.Shell;

/// <summary>
/// One reading of the processor time the app used while hidden and idle, over
/// <paramref name="Length"/>, judged against the bar of under 0.1% of one core
/// (#129). Windows counts a thread's processor time in whole ticks of its
/// clock, 15.625 ms by default. At each tick it charges the whole tick to the
/// thread running then, so a thread that wakes for far less than a millisecond
/// can be charged 15.6 ms, and a reading is always a whole number of ticks.
/// Over 30 s, 0.1% is 30 ms, less than two ticks, so two stray ticks failed an
/// app that was idle. The window is therefore long enough that two whole ticks
/// stay under 0.1% of it: the bar is the same, and steady work still goes
/// past it.
/// </summary>
public sealed record IdleReading(TimeSpan Used, TimeSpan Length)
{
    /// <summary>Windows' default clock interval, the most a single tick charges.</summary>
    public static TimeSpan Tick { get; } = TimeSpan.FromTicks(156_250);

    /// <summary>How many stray ticks a window has room for under the bar.</summary>
    public const int StrayTicks = 2;

    /// <summary>
    /// The shortest whole number of seconds in which <see cref="StrayTicks"/>
    /// ticks are under 0.1%: 32 s, where the bar is 32 ms and two ticks 31.25 ms.
    /// </summary>
    public static TimeSpan Window { get; } =
        TimeSpan.FromSeconds(Math.Floor((Tick * StrayTicks * 1000).TotalSeconds) + 1);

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
    /// installing Store apps, each of which wakes the app (#219).
    /// </summary>
    public bool Counts(int listReadings, int packageEvents) =>
        listReadings == 0 && (Passes || packageEvents == 0);

    /// <summary>The reading in whole ticks of <see cref="Tick"/>.</summary>
    public int WholeTicks => (int)Math.Round(Used / Tick);

    /// <summary>The self-check's line for this reading.</summary>
    public string Check => string.Create(
        CultureInfo.InvariantCulture,
        $"hidden and idle, the app used {Used.TotalMilliseconds:0} ms of processor ({WholeTicks} {(WholeTicks == 1 ? "tick" : "ticks")} of {Tick.TotalMilliseconds:0.0} ms) in {Length.TotalSeconds:0} s ({Used / Length * 100:0.000}% of one core; under 0.1% passes)");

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
