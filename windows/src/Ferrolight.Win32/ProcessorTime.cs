using System.Diagnostics;
using Windows.Win32;
using Windows.Win32.Foundation;
using Windows.Win32.System.Threading;

namespace Ferrolight.Win32;

/// <summary>
/// The processor time this process and its threads used, from the exact count of
/// cycles Windows keeps of each. The times it reports elsewhere are in whole ticks
/// of its clock, 15.6 ms, each charged to whichever thread runs at that moment, so
/// a few milliseconds of work can read as nothing or as several ticks.
/// </summary>
public static unsafe class ProcessorTime
{
    private static readonly Lazy<double> CyclesPerMillisecond = new(MeasureCycles);

    /// <summary>What the whole process used since it started, threads that ended included.</summary>
    public static TimeSpan OfProcess()
    {
        // Measured first, the first time, so that measuring it is not in what is read.
        var rate = CyclesPerMillisecond.Value;
        ulong cycles = 0;
        // -1 stands for this process.
        PInvoke.QueryProcessCycleTime((HANDLE)(nint)(-1), &cycles);
        return Time(cycles, rate);
    }

    /// <summary>What thread <paramref name="id"/> used since it started; null if it is not there.</summary>
    public static TimeSpan? OfThread(uint id)
    {
        var rate = CyclesPerMillisecond.Value;
        return CyclesOf(id) is ulong cycles ? Time(cycles, rate) : null;
    }

    private static TimeSpan Time(ulong cycles, double rate) => TimeSpan.FromTicks((long)(cycles / rate * TimeSpan.TicksPerMillisecond));

    private static ulong? CyclesOf(uint id)
    {
        var thread = PInvoke.OpenThread(THREAD_ACCESS_RIGHTS.THREAD_QUERY_LIMITED_INFORMATION, false, id);
        if (thread.IsNull)
        {
            return null;
        }
        ulong cycles = 0;
        var read = PInvoke.QueryThreadCycleTime(thread, &cycles);
        PInvoke.CloseHandle(thread);
        return read ? cycles : null;
    }

    /// <summary>
    /// The cycles a millisecond of work takes: this thread is kept busy for 1 ms
    /// thirty times, and the most counted is taken. Each is that short so that some
    /// pass without another thread taking the processor: on a busy PC longer ones
    /// all lose part of their time, and work then seems to take longer than it did.
    /// </summary>
    public static double MeasureCycles()
    {
        var me = PInvoke.GetCurrentThreadId();
        var most = 1.0;
        for (var time = 0; time < 30; time++)
        {
            var before = CyclesOf(me) ?? 0;
            var clock = Stopwatch.StartNew();
            while (clock.Elapsed.TotalMilliseconds < 1)
            {
            }
            most = Math.Max(most, ((CyclesOf(me) ?? 0) - before) / clock.Elapsed.TotalMilliseconds);
        }
        return most;
    }
}
