using System.Diagnostics;
using Ferrolight.Shell;
using Windows.Win32;
using Windows.Win32.Graphics.Gdi;
using Windows.Win32.System.Power;
using Windows.Win32.System.ProcessStatus;

namespace Ferrolight.Win32;

/// <summary>
/// What this process is using at one moment, for --measure: its memory as
/// Task Manager counts it, and the processor time it has used.
/// </summary>
/// <param name="CommitBytes">Private memory committed, in RAM or paged out: Task Manager's "Commit size", the counterpart of the Mac's footprint, and what the memory target is judged on.</param>
/// <param name="PrivateWorkingSetBytes">Private memory in RAM now: Task Manager's Memory column.</param>
/// <param name="WorkingSetBytes">Memory in RAM now, shared pages included.</param>
/// <param name="ProcessorSeconds">Processor time used since the process started, by every thread, in user and kernel mode.</param>
public sealed record ProcessUsage(ulong CommitBytes, ulong PrivateWorkingSetBytes, ulong WorkingSetBytes, double ProcessorSeconds)
{
    /// <summary>Null if Windows would not say.</summary>
    public static unsafe ProcessUsage? Current()
    {
        var counters = new PROCESS_MEMORY_COUNTERS_EX2 { cb = (uint)sizeof(PROCESS_MEMORY_COUNTERS_EX2) };
        if (!PInvoke.K32GetProcessMemoryInfo(PInvoke.GetCurrentProcess(), (PROCESS_MEMORY_COUNTERS*)&counters, counters.cb))
        {
            return null;
        }
        using var process = Process.GetCurrentProcess();
        return new ProcessUsage(
            counters.PrivateUsage, counters.PrivateWorkingSetSize, counters.WorkingSetSize, process.TotalProcessorTime.TotalSeconds);
    }
}

/// <summary>Each thread of this process, with its name and processor time, for --measure's account of an idle reading.</summary>
public static class ThreadUsages
{
    /// <summary>
    /// Every thread of this process now. Thread <paramref name="mainThreadId"/>
    /// (the interface's) is called <see cref="ThreadUsage.MainThread"/>, as on
    /// the Mac; the others by the names they were given, the core's included, or
    /// none. A thread that ends while they are read is left out.
    /// </summary>
    public static List<ThreadUsage> All(uint mainThreadId)
    {
        using var process = Process.GetCurrentProcess();
        var threads = new List<ThreadUsage>();
        foreach (ProcessThread thread in process.Threads)
        {
            try
            {
                var name = thread.Id == mainThreadId ? ThreadUsage.MainThread : ThreadNames.Of((uint)thread.Id) ?? "";
                threads.Add(new ThreadUsage(thread.Id, name, thread.TotalProcessorTime.TotalSeconds));
            }
            catch (Exception exception) when (exception is InvalidOperationException or System.ComponentModel.Win32Exception)
            {
                // It ended.
            }
        }
        return threads;
    }
}

/// <summary>When the screen shows what was drawn, for --measure: the counterpart of the Mac's display link.</summary>
public static class DisplayTiming
{
    /// <summary>
    /// Waits until the desktop is next composed, which shows every frame handed
    /// to Windows before the call, and returns the <see cref="Stopwatch"/> time it
    /// was; null if there is no composition to wait for. Called off the
    /// interface's thread, as it blocks.
    /// </summary>
    public static long? WaitForNextRefresh() =>
        PInvoke.DwmFlush().Succeeded ? Stopwatch.GetTimestamp() : null;

    /// <summary>The primary display's refresh rate in Hz; null if Windows does not say.</summary>
    public static unsafe int? RefreshRate()
    {
        var mode = new DEVMODEW { dmSize = (ushort)sizeof(DEVMODEW) };
        return PInvoke.EnumDisplaySettings(null, ENUM_DISPLAY_SETTINGS_MODE.ENUM_CURRENT_SETTINGS, ref mode) && mode.dmDisplayFrequency > 1
            ? (int)mode.dmDisplayFrequency
            : null;
    }
}

/// <summary>Keeps the display and the PC awake while --measure runs, as caffeinate does on the Mac; only for this process, changing no setting.</summary>
public static class KeepAwake
{
    /// <summary>From now until <see cref="Stop"/> or the process ends; call both on the same thread.</summary>
    public static void Start() =>
        PInvoke.SetThreadExecutionState(EXECUTION_STATE.ES_CONTINUOUS | EXECUTION_STATE.ES_SYSTEM_REQUIRED | EXECUTION_STATE.ES_DISPLAY_REQUIRED);

    public static void Stop() => PInvoke.SetThreadExecutionState(EXECUTION_STATE.ES_CONTINUOUS);
}
