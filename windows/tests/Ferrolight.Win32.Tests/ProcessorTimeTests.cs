using System.Diagnostics;
using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>The exact processor time the self-check's idle reading takes.</summary>
[Collection(ProcessorTimeCollection.Name)]
public sealed class ProcessorTimeTests
{
    [Fact]
    public void The_cycles_a_millisecond_takes_are_right_while_every_processor_is_busy()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Counting cycles needs Windows.");
        // Pairs of threads, four for each processor, one of each pair at work while the other waits for it.
        using var stop = new CancellationTokenSource();
        var threads = new List<Thread>();
        for (var pair = 0; pair < Environment.ProcessorCount * 4; pair++)
        {
            var turns = new[] { new SemaphoreSlim(1), new SemaphoreSlim(0) };
            threads.Add(new Thread(() => TakeTurns(turns[0], turns[1], stop.Token)));
            threads.Add(new Thread(() => TakeTurns(turns[1], turns[0], stop.Token)));
        }
        threads.ForEach(thread => thread.Start());
        double[] measured;
        try
        {
            measured = [.. Enumerable.Range(0, 5).Select(_ => ProcessorTime.MeasureCycles())];
        }
        finally
        {
            stop.Cancel();
            threads.ForEach(thread => thread.Join());
        }
        Assert.True(measured.Min() > measured.Max() * 0.9, $"cycles a millisecond: {string.Join(", ", measured.Select(cycles => $"{cycles:0}"))}");
    }

    private static void TakeTurns(SemaphoreSlim mine, SemaphoreSlim next, CancellationToken stop)
    {
        while (!stop.IsCancellationRequested)
        {
            // Not for ever: the other thread may have stopped already.
            mine.Wait(100);
            var clock = Stopwatch.StartNew();
            while (clock.Elapsed.TotalMilliseconds < 1)
            {
            }
            next.Release();
        }
    }

    [Fact]
    public void Work_shorter_than_a_clock_tick_is_counted_for_its_thread_and_the_process()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Counting cycles needs Windows.");
        var me = Foreground.CurrentThreadId;
        var process = ProcessorTime.OfProcess();
        var thread = ProcessorTime.OfThread(me)!.Value;
        var clock = Stopwatch.StartNew();
        // Until the work is done, however long a busy PC takes to give it the time.
        while (ProcessorTime.OfThread(me)!.Value - thread < TimeSpan.FromMilliseconds(5))
        {
            Assert.True(clock.Elapsed < TimeSpan.FromSeconds(30), "the work was never counted");
        }
        // A thread cannot use more time than passes; a fifth is left for how the cycles were measured.
        Assert.True(clock.Elapsed > TimeSpan.FromMilliseconds(4), $"5 ms of work took only {clock.Elapsed.TotalMilliseconds} ms");
        Assert.True(ProcessorTime.OfProcess() - process >= TimeSpan.FromMilliseconds(5));
    }

    [Fact]
    public void Waiting_uses_next_to_nothing()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Counting cycles needs Windows.");
        var me = Foreground.CurrentThreadId;
        var before = ProcessorTime.OfThread(me)!.Value;
        Thread.Sleep(200);
        var used = ProcessorTime.OfThread(me)!.Value - before;
        Assert.True(used < TimeSpan.FromMilliseconds(20), $"waiting 200 ms used {used.TotalMilliseconds} ms");
    }

    [Fact]
    public void A_thread_that_is_not_there_has_none()
    {
        Assert.SkipUnless(OperatingSystem.IsWindows(), "Counting cycles needs Windows.");
        // Thread IDs are multiples of four, so this one is never in use.
        Assert.Null(ProcessorTime.OfThread(1));
    }
}

/// <summary>Run after the other tests, not beside them: one keeps every processor busy, and others here measure time.</summary>
[CollectionDefinition(Name, DisableParallelization = true)]
public sealed class ProcessorTimeCollection
{
    public const string Name = "Processor time";
}
