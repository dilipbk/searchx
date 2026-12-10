using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>The median, 95th percentile and worst of what the measurement times, as the Mac's LatencySummaryTests.</summary>
public class LatencySummaryTests
{
    [Fact]
    public void Is_nothing_without_samples() => Assert.Null(LatencySummary.Of([]));

    [Fact]
    public void Takes_the_middle_sample_as_the_median_and_the_largest_as_the_worst()
    {
        var summary = LatencySummary.Of([5, 1, 3])!;
        Assert.Equal(3, summary.Count);
        Assert.Equal(3, summary.Median);
        Assert.Equal(5, summary.Worst);
    }

    [Fact]
    public void Takes_the_upper_middle_of_an_even_count_as_the_speed_gate_does() =>
        Assert.Equal(3, LatencySummary.Of([4, 1, 3, 2])!.Median);

    [Fact]
    public void Takes_the_95th_percentile_by_nearest_rank()
    {
        Assert.Equal(19, LatencySummary.Of([.. Enumerable.Range(1, 20).Select(n => (double)n)])!.P95);
        Assert.Equal(95, LatencySummary.Of([.. Enumerable.Range(1, 100).Select(n => (double)n)])!.P95);
        Assert.Equal(7, LatencySummary.Of([7])!.P95);
    }

    [Fact]
    public void Writes_itself_as_measure_values() =>
        Assert.Equal(
            new Dictionary<string, string>
            {
                ["app.x_ms.count"] = "3", ["app.x_ms.median"] = "2.000", ["app.x_ms.p95"] = "3.000", ["app.x_ms.worst"] = "3.000",
            },
            LatencySummary.Of([1, 2, 3])!.Values("app.x_ms"));
}

/// <summary>
/// Where a keystroke's time goes, as the Mac's KeystrokeSplitTests, without the
/// icons: on Windows they are fetched on a thread of their own, not the
/// interface's, so no keystroke waits for one.
/// </summary>
public class KeystrokeSplitTests
{
    private static KeystrokeTiming Key(double total, double search = 0, double resize = 0, int resizes = 0, double handled = 0) =>
        new(total, search, resize, resizes, handled);

    [Fact]
    public void Is_nothing_without_keys() => Assert.Null(KeystrokeSplit.Of([]));

    [Fact]
    public void The_rest_is_what_search_and_resizing_leave_over()
    {
        Assert.Equal(7, Key(10, search: 2, resize: 1, resizes: 1).RestMilliseconds);
        // Never below nothing, should the parts be timed a little apart from the whole.
        Assert.Equal(0, Key(4, search: 5).RestMilliseconds);
    }

    [Fact]
    public void What_follows_the_keys_handling_is_the_wait_for_its_frame()
    {
        Assert.Equal(6, Key(10, handled: 4).AfterHandlingMilliseconds);
        Assert.Equal(0, Key(4, handled: 5).AfterHandlingMilliseconds);
    }

    [Fact]
    public void Takes_the_median_of_each_part()
    {
        var split = KeystrokeSplit.Of([
            Key(10, search: 1, handled: 4),
            Key(12, search: 2, resize: 1, resizes: 1, handled: 5),
            Key(30, search: 3, resize: 2, resizes: 1, handled: 9),
            Key(14, search: 2, handled: 6),
        ])!;
        // Rests of 9, 9, 25 and 12; waits after handling of 6, 7, 21 and 8: each
        // part is its own median (the upper middle). The window resized on half the keys.
        Assert.Equal(new KeystrokeSplit.Part(Search: 2, Resize: 1, ResizedShare: 0.5, Rest: 12, Handling: 6, AfterHandling: 8), split.Median);
    }

    [Fact]
    public void Averages_the_slowest_twentieth_of_keys_and_at_least_one()
    {
        var keys = Enumerable.Range(1, 38).Select(_ => Key(10, search: 1, handled: 3)).ToList();
        keys.Add(Key(40, search: 2, resize: 4, resizes: 1, handled: 20));
        keys.Add(Key(20, search: 4, handled: 10));
        var split = KeystrokeSplit.Of(keys)!;
        Assert.Equal(2, split.SlowCount);
        Assert.Equal(new KeystrokeSplit.Part(Search: 3, Resize: 2, ResizedShare: 0.5, Rest: 25, Handling: 15, AfterHandling: 15), split.Slowest);

        var one = KeystrokeSplit.Of([Key(10, search: 1), Key(20, search: 2)])!;
        Assert.Equal(1, one.SlowCount);
        Assert.Equal(new KeystrokeSplit.Part(Search: 2, Resize: 0, ResizedShare: 0, Rest: 18, Handling: 0, AfterHandling: 20), one.Slowest);
    }

    [Fact]
    public void Compares_the_keys_that_resized_the_window_with_the_others()
    {
        var split = KeystrokeSplit.Of([Key(10), Key(12), Key(11), Key(30, resize: 2, resizes: 1), Key(20, resize: 1, resizes: 1)])!;
        Assert.Equal(LatencySummary.Of([30, 20]), split.Resized);
        Assert.Equal(LatencySummary.Of([10, 12, 11]), split.Unresized);

        var none = KeystrokeSplit.Of([Key(10), Key(12)])!;
        Assert.Null(none.Resized);
        Assert.Equal(LatencySummary.Of([10, 12]), none.Unresized);
    }

    [Fact]
    public void Writes_itself_as_measure_values()
    {
        var values = KeystrokeSplit.Of([
            Key(10, search: 1, handled: 4),
            Key(20, search: 2, resize: 3, resizes: 1, handled: 8),
        ])!.Values("app.keystroke_split");
        Assert.Equal("2.000", values["app.keystroke_split.median_search_ms"]);
        Assert.Equal("1", values["app.keystroke_split.slow_count"]);
        Assert.Equal("0.500", values["app.keystroke_split.median_resized_share"]);
        Assert.Equal("15.000", values["app.keystroke_split.median_rest_ms"]);
        Assert.Equal("1", values["app.keystroke_split.resized_ms.count"]);
        Assert.Equal("10.000", values["app.keystroke_split.unresized_ms.median"]);
        Assert.False(values.ContainsKey("app.keystroke_split.median_icons_ms"));
    }
}

/// <summary>Where an idle reading's processor time went, thread by thread, as the Mac's ThreadSplitTests.</summary>
public class ThreadSplitTests
{
    private static ThreadUsage Thread(long id, string name, double seconds) => new(id, name, seconds);

    private static ThreadSplit.Part Part(string name, double milliseconds) => new(name, milliseconds);

    [Fact]
    public void Gives_each_thread_the_time_it_used_during_the_reading_most_first() =>
        Assert.Equal(
            [Part("ferrolight-index", 40.0), Part("main thread", 1.2)],
            new ThreadSplit(
                before: [Thread(1, "main thread", 1.0), Thread(2, "ferrolight-index", 2.0)],
                after: [Thread(1, "main thread", 1.0012), Thread(2, "ferrolight-index", 2.0400)],
                processorMilliseconds: 41.2).Parts);

    [Fact]
    public void Counts_a_thread_that_started_during_the_reading_from_its_start() =>
        Assert.Equal(
            [Part("apps", 5.0)],
            new ThreadSplit(
                before: [Thread(1, "main thread", 1.0)],
                after: [Thread(1, "main thread", 1.0), Thread(7, "apps", 0.005)],
                processorMilliseconds: 5).Parts);

    [Fact]
    public void Puts_what_threads_that_ended_used_together() =>
        Assert.Equal(
            [Part(ThreadSplit.Ended, 9.0), Part("main thread", 2.0)],
            new ThreadSplit(
                before: [Thread(1, "main thread", 1.0), Thread(3, "", 4.0)],
                after: [Thread(1, "main thread", 1.002)],
                processorMilliseconds: 11).Parts);

    [Fact]
    public void Leaves_out_time_the_two_readings_disagree_on() =>
        // The process's time is read just outside the threads', so the two can differ by a little.
        Assert.Equal(
            [Part("main thread", 3.0)],
            new ThreadSplit(before: [Thread(1, "main thread", 1.0)], after: [Thread(1, "main thread", 1.003)], processorMilliseconds: 2.96).Parts);

    [Fact]
    public void Puts_threads_with_the_same_name_together() =>
        Assert.Equal(
            [Part("notify-rs windows loop (2 threads)", 3.0)],
            new ThreadSplit(
                before: [],
                after: [Thread(4, "notify-rs windows loop", 0.001), Thread(5, "notify-rs windows loop", 0.002)],
                processorMilliseconds: 3).Parts);

    [Fact]
    public void Puts_unnamed_threads_together_and_counts_only_those_that_ran()
    {
        Assert.Equal(
            [Part("2 unnamed threads", 3.5)],
            new ThreadSplit(
                before: [Thread(4, "", 1.0), Thread(5, "", 1.0), Thread(6, "", 1.0)],
                after: [Thread(4, "", 1.001), Thread(5, "", 1.0025), Thread(6, "", 1.0)],
                processorMilliseconds: 3.5).Parts);
        Assert.Equal([Part("1 unnamed thread", 1.0)], new ThreadSplit(before: [], after: [Thread(4, "", 0.001)], processorMilliseconds: 1).Parts);
    }

    [Fact]
    public void Leaves_out_threads_whose_time_rounds_to_nothing() =>
        Assert.Empty(new ThreadSplit(
            before: [Thread(1, "main thread", 1.0), Thread(2, "ferrolight-index", 2.0)],
            after: [Thread(1, "main thread", 1.00004), Thread(2, "ferrolight-index", 2.0)],
            processorMilliseconds: 0.04).Parts);

    [Fact]
    public void Writes_itself_as_one_measure_value_and_reads_it_back()
    {
        var split = new ThreadSplit(
            before: [Thread(1, "main thread", 1.0)],
            after: [Thread(1, "main thread", 1.0012), Thread(2, "notify-rs windows loop", 0.005)],
            processorMilliseconds: 8.2);
        Assert.Equal($"5.0 notify-rs windows loop; 2.0 {ThreadSplit.Ended}; 1.2 main thread", split.Value);
        Assert.Equal(split.Parts, ThreadSplit.FromValue(split.Value)!.Parts);
        Assert.Empty(ThreadSplit.FromValue("")!.Parts);
        Assert.Null(ThreadSplit.FromValue("main thread 5.0"));
    }

    [Fact]
    public void Keeps_a_threads_name_from_breaking_the_value() =>
        Assert.Equal("1.0 odd, name here", new ThreadSplit(before: [], after: [Thread(1, "odd; name\nhere", 0.001)], processorMilliseconds: 1).Value);

    [Fact]
    public void Says_its_parts_as_the_report_does()
    {
        Assert.Equal("notify-rs windows loop 5.0 ms, main thread 1.2 ms", ThreadSplit.FromValue("5.0 notify-rs windows loop; 1.2 main thread")!.Text);
        Assert.Equal("no thread used 0.1 ms or more", ThreadSplit.FromValue("")!.Text);
    }
}

/// <summary>
/// What --measure prints while it runs, as the Mac's MeasureProgressTests, so
/// a run that is only waiting can be told from one that is stuck.
/// </summary>
public class MeasureProgressTests
{
    [Fact]
    public void Says_how_many_times_the_panel_will_be_shown()
    {
        Assert.Equal("showing the panel and typing a Query into it, 30 times", MeasureProgress.Showing(30));
        Assert.Equal("showing the panel and typing a Query into it, once", MeasureProgress.Showing(1));
    }

    [Fact]
    public void Reports_every_fifth_run_and_the_last()
    {
        Assert.Null(MeasureProgress.Shown(1, 30));
        Assert.Null(MeasureProgress.Shown(4, 30));
        Assert.Equal("  shown 5 of 30 times", MeasureProgress.Shown(5, 30));
        Assert.Equal("  shown 30 of 30 times", MeasureProgress.Shown(30, 30));
        Assert.Equal("  shown 7 of 7 times", MeasureProgress.Shown(7, 7));
    }

    [Fact]
    public void Says_when_each_idle_reading_ends()
    {
        var start = DateTimeOffset.FromUnixTimeSeconds(1_796_397_600); // 15:20:00 UTC
        Assert.Equal("idle reading 1 of 2, hidden: 180 s, until 15:23:00",
            MeasureProgress.Idle(1, 180, listeningToClipboard: false, start, TimeZoneInfo.Utc));
        // Windows tells the app when something is copied, so it listens rather than looks.
        Assert.Equal("idle reading 2 of 2, hidden and listening to the clipboard: 20 s, until 15:20:20",
            MeasureProgress.Idle(2, 20, listeningToClipboard: true, start, TimeZoneInfo.Utc));
    }
}
