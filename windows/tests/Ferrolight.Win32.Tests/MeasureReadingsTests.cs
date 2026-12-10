using System.Diagnostics;
using System.Runtime.InteropServices;
using Ferrolight.Shell;
using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// What --measure reads of this process and the display, as the Mac's
/// ProcessUsageTests and ThreadUsageTests: memory, processor time, each
/// thread's time and name, and when the screen next refreshes.
/// </summary>
public class MeasureReadingsTests
{
    private static void OnWindows() => Assert.SkipUnless(OperatingSystem.IsWindows(), "Needs Windows.");

    [Fact]
    public void Reads_this_process()
    {
        OnWindows();
        var usage = ProcessUsage.Current();
        Assert.NotNull(usage);
        Assert.True(usage.CommitBytes > 0);
        Assert.True(usage.WorkingSetBytes > 0);
        Assert.True(usage.PrivateWorkingSetBytes > 0);
        // Private memory in RAM is part of the working set, and of what is committed.
        Assert.True(usage.PrivateWorkingSetBytes <= usage.WorkingSetBytes);
        Assert.True(usage.ProcessorSeconds > 0);
    }

    [Fact]
    public void Counts_processor_time_spent()
    {
        OnWindows();
        var before = ProcessUsage.Current()!;
        var clock = Stopwatch.StartNew();
        ulong spin = 0;
        while (clock.Elapsed < TimeSpan.FromSeconds(0.3))
        {
            spin++;
        }
        Assert.True(spin > 0);
        var after = ProcessUsage.Current()!;
        Assert.True(after.ProcessorSeconds - before.ProcessorSeconds > 0.15, $"{after.ProcessorSeconds - before.ProcessorSeconds} s");
    }

    [Fact]
    public unsafe void Counts_memory_committed_and_written()
    {
        OnWindows();
        var before = ProcessUsage.Current()!;
        const int size = 64 << 20;
        var block = (byte*)NativeMemory.Alloc(size);
        try
        {
            // Writing every page puts it in RAM, as Task Manager counts it.
            for (var offset = 0; offset < size; offset += 4096)
            {
                block[offset] = (byte)offset;
            }
            var after = ProcessUsage.Current()!;
            Assert.True((long)after.CommitBytes - (long)before.CommitBytes > 32 << 20);
            Assert.True((long)after.PrivateWorkingSetBytes - (long)before.PrivateWorkingSetBytes > 32 << 20);
        }
        finally
        {
            NativeMemory.Free(block);
        }
    }

    [Fact]
    public void Names_each_thread_and_counts_its_processor_time()
    {
        OnWindows();
        using var spun = new ManualResetEventSlim();
        using var done = new ManualResetEventSlim();
        // A second of spinning: the tests share the runner's processors, so the thread gets only part of it.
        var spinner = new Thread(() =>
        {
            var clock = Stopwatch.StartNew();
            ulong spin = 0;
            while (clock.Elapsed < TimeSpan.FromSeconds(1))
            {
                spin++;
            }
            GC.KeepAlive(spin);
            spun.Set();
            done.Wait();
        })
        { Name = "ferrolight-test-spinner", IsBackground = true };
        spinner.Start();
        spun.Wait(TestContext.Current.CancellationToken);
        try
        {
            var threads = ThreadUsages.All(mainThreadId: Foreground.CurrentThreadId);
            var spinning = Assert.Single(threads, thread => thread.Name == "ferrolight-test-spinner");
            Assert.True(spinning.ProcessorSeconds > 0.1, $"{spinning.ProcessorSeconds} s");
            Assert.Equal(threads.Count, threads.Select(thread => thread.Id).Distinct().Count());
            Assert.Single(threads, thread => thread.Name == ThreadUsage.MainThread);
        }
        finally
        {
            done.Set();
        }
    }

    [Fact]
    public void Waits_for_the_next_refresh_of_the_screen()
    {
        OnWindows();
        var hz = DisplayTiming.RefreshRate();
        Assert.True(hz is null or >= 20 and <= 1000, $"{hz} Hz");
        // Without a composited display (a service's session), there is nothing to wait for.
        var started = Stopwatch.GetTimestamp();
        var refreshed = DisplayTiming.WaitForNextRefresh();
        if (refreshed is long at)
        {
            Assert.True(at >= started);
            Assert.True(Stopwatch.GetElapsedTime(started, at) < TimeSpan.FromSeconds(1));
        }
    }
}
