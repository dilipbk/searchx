using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// The report scripts/measure-windows.ps1 writes, as the Mac's
/// PerformanceReportTests: the same rows, targets and judgements, with the PC in
/// its header and Windows' own readings of memory and processor.
/// </summary>
public class PerformanceReportTests
{
    /// <summary>What a full run on a PC that meets every target gives.</summary>
    private static Dictionary<string, string> Full() => new()
    {
        ["machine.maker"] = "Lenovo", ["machine.model"] = "ThinkPad X1 Carbon Gen 12",
        ["machine.processor"] = "Intel(R) Core(TM) Ultra 7 155U", ["machine.memory"] = "32 GB",
        ["machine.windows"] = "Windows 11 Pro 24H2 (build 26100.2605)", ["machine.arch"] = "x64",
        ["run.commit"] = "0123456789ab", ["run.dirty"] = "false", ["run.date"] = "2026-12-10", ["run.mode"] = "full",
        ["speed_gate.files"] = "1000000", ["speed_gate.slowest_median_ms"] = "2.310",
        ["speed_gate.slowest_run_ms"] = "4.020", ["speed_gate.bytes_per_file"] = "120.5",
        ["app.hotkey_screen_ms.median"] = "12.000", ["app.hotkey_screen_ms.p95"] = "14.000",
        ["app.hotkey_screen_ms.worst"] = "18.000", ["app.hotkey_screen_ms.count"] = "30",
        ["app.keystroke_frame_ms.median"] = "3.000", ["app.keystroke_frame_ms.p95"] = "6.000",
        ["app.keystroke_frame_ms.worst"] = "9.000", ["app.keystroke_frame_ms.count"] = "180",
        ["app.keystroke_screen_ms.median"] = "11.000", ["app.keystroke_screen_ms.p95"] = "17.000",
        ["app.keystroke_screen_ms.worst"] = "20.000", ["app.keystroke_screen_ms.count"] = "180",
        ["app.index_files"] = "500000", ["app.index_folders"] = "50000", ["app.index_seconds"] = "21.4",
        ["app.memory_commit_mb"] = "92.4", ["app.memory_private_working_set_mb"] = "80.1", ["app.memory_working_set_mb"] = "140.0",
        ["app.idle_seconds"] = "180", ["app.idle_processor_ms"] = "15.6",
        ["app.idle_clipboard_processor_ms"] = "31.2",
        ["app.display_hz"] = "60", ["app.display_scale"] = "1.5", ["app.runs"] = "30",
        ["app.network_connections"] = "0",
    };

    private static PerformanceReport.Row Row(string what, Dictionary<string, string> values) =>
        new PerformanceReport(values).Rows.Single(row => row.What == what);

    [Fact]
    public void Meets_every_target_on_a_full_run()
    {
        var rows = new PerformanceReport(Full()).Rows;
        Assert.Equal(PerformanceReport.Measures, rows.Select(row => row.What));
        foreach (var row in rows.Where(row => row.What != PerformanceReport.KeystrokeOnScreen))
        {
            Assert.True(row.Met == PerformanceReport.Met.Yes, row.What);
        }
        Assert.Equal(PerformanceReport.Met.NotATarget, Row(PerformanceReport.KeystrokeOnScreen, Full()).Met);
    }

    [Fact]
    public void Names_the_same_rows_as_the_mac()
    {
        Assert.Equal(
            [
                "Search core: a Query over 1,000,000 file names", "Hotkey to window visible",
                "Keystroke to Results updated (frame ready)", "Keystroke to Results on screen (at the next refresh)",
                "Memory with a 500,000-file index", "Processor use while hidden", "Processor use while hidden, clipboard history on",
            ],
            PerformanceReport.Measures);
    }

    [Fact]
    public void Shows_the_median_the_95th_percentile_and_the_worst() =>
        Assert.Equal("median 12.0 ms, 95% 14.0 ms, worst 18.0 ms (30 times)", Row(PerformanceReport.Hotkey, Full()).Result);

    [Fact]
    public void Misses_a_latency_target_by_its_95th_percentile()
    {
        var values = Full();
        values["app.hotkey_screen_ms.p95"] = "51.000";
        Assert.Equal(PerformanceReport.Met.No, Row(PerformanceReport.Hotkey, values).Met);
        values = Full();
        values["app.hotkey_screen_ms.worst"] = "80.000";
        Assert.Equal(PerformanceReport.Met.Yes, Row(PerformanceReport.Hotkey, values).Met);
        values = Full();
        values["app.keystroke_frame_ms.p95"] = "16.500";
        Assert.Equal(PerformanceReport.Met.No, Row(PerformanceReport.Keystroke, values).Met);
    }

    [Fact]
    public void The_search_core_is_judged_as_the_speed_gate_judges_it()
    {
        var values = Full();
        values["speed_gate.slowest_median_ms"] = "10.000";
        var core = Row(PerformanceReport.SearchCore, values);
        Assert.Equal(PerformanceReport.Met.No, core.Met);
        Assert.Equal("slowest Query's median 10.00 ms, slowest single run 4.02 ms", core.Result);
    }

    [Fact]
    public void Judges_memory_by_its_private_commit_and_only_with_a_full_sized_index()
    {
        Assert.Equal("92.4 MB of private commit with 500,000 files", Row(PerformanceReport.Memory, Full()).Result);
        var values = Full();
        values["app.memory_commit_mb"] = "151.0";
        values["app.memory_private_working_set_mb"] = "100.0";
        Assert.Equal(PerformanceReport.Met.No, Row(PerformanceReport.Memory, values).Met);
        values = Full();
        values["app.index_files"] = "20000";
        var small = Row(PerformanceReport.Memory, values);
        Assert.Equal(PerformanceReport.Met.NotApplicable, small.Met);
        Assert.Equal("92.4 MB of private commit with 20,000 files", small.Result);
    }

    [Fact]
    public void Counts_under_one_thousandth_of_a_processor_as_no_processor_use()
    {
        var values = Full();
        values["app.idle_processor_ms"] = "179.0";
        var idle = Row(PerformanceReport.Idle, values);
        Assert.Equal(PerformanceReport.Met.Yes, idle.Met);
        // Windows keeps no count of wakeups that can be read without an administrator.
        Assert.Equal("0.099% of one core (179 ms in 180 s)", idle.Result);
        values["app.idle_processor_ms"] = "181.0";
        Assert.Equal(PerformanceReport.Met.No, Row(PerformanceReport.Idle, values).Met);
    }

    [Fact]
    public void Says_which_threads_used_the_processor_while_hidden()
    {
        var values = Full();
        values["app.idle_threads"] = "5.0 notify-rs windows loop; 1.2 main thread";
        values["app.idle_clipboard_threads"] = $"40.0 main thread; 2.0 {ThreadSplit.Ended}";
        var markdown = new PerformanceReport(values).Markdown();
        Assert.Contains("- Processor time while hidden, by thread: notify-rs windows loop 5.0 ms, main thread 1.2 ms.", markdown);
        Assert.Contains("- Processor time while hidden with clipboard history on, by thread: main thread 40.0 ms, threads that ended during the reading 2.0 ms.", markdown);
        values["app.idle_threads"] = "";
        Assert.Contains("- Processor time while hidden, by thread: no thread used 0.1 ms or more.", new PerformanceReport(values).Markdown());
        Assert.DoesNotContain("by thread", new PerformanceReport(Full()).Markdown());
    }

    [Fact]
    public void Says_what_was_not_measured()
    {
        var values = Full().Where(pair => !pair.Key.StartsWith("speed_gate.") && !pair.Key.StartsWith("app.idle_clipboard")).ToDictionary();
        Assert.Equal(PerformanceReport.Met.NotMeasured, Row(PerformanceReport.SearchCore, values).Met);
        Assert.Equal("not measured", Row(PerformanceReport.SearchCore, values).Result);
        Assert.Equal(PerformanceReport.Met.NotMeasured, Row(PerformanceReport.IdleWithClipboard, values).Met);
    }

    [Fact]
    public void Writes_a_markdown_table_with_the_pc_and_the_commit()
    {
        var markdown = new PerformanceReport(Full()).Markdown();
        Assert.StartsWith("### Lenovo ThinkPad X1 Carbon Gen 12, 2026-12-10\n", markdown);
        Assert.Contains("- PC: Lenovo ThinkPad X1 Carbon Gen 12, Intel(R) Core(TM) Ultra 7 155U, 32 GB, Windows 11 Pro 24H2 (build 26100.2605), x64\n", markdown);
        Assert.Contains("- Ferrolight: commit 0123456789ab\n", markdown);
        Assert.Contains("- Measured with `scripts/measure-windows.ps1`: the panel shown 30 times, 180 s for each idle reading\n", markdown);
        Assert.Contains("| What | Target | Result | Met |", markdown);
        Assert.Contains("| --- | --- | --- | --- |", markdown);
        Assert.Contains($"| {PerformanceReport.Hotkey} | within 50 ms | median 12.0 ms, 95% 14.0 ms, worst 18.0 ms (30 times) | yes |", markdown);
        Assert.DoesNotContain("Quick run", markdown);
        Assert.DoesNotContain("uncommitted", markdown);
    }

    [Fact]
    public void Names_a_pc_whose_maker_and_model_are_not_known_plainly()
    {
        var values = Full();
        values.Remove("machine.maker");
        values.Remove("machine.model");
        var markdown = new PerformanceReport(values).Markdown();
        Assert.StartsWith("### Windows PC, 2026-12-10\n", markdown);
        Assert.Contains("- PC: Intel(R) Core(TM) Ultra 7 155U, 32 GB, Windows 11 Pro 24H2 (build 26100.2605), x64\n", markdown);
    }

    [Fact]
    public void Says_when_a_run_is_not_one_to_publish()
    {
        var values = Full();
        values["run.mode"] = "quick";
        values["run.dirty"] = "true";
        var markdown = new PerformanceReport(values).Markdown();
        Assert.Contains("Quick run", markdown);
        Assert.Contains("with uncommitted changes", markdown);
    }

    [Fact]
    public void Marks_a_missed_target_in_bold()
    {
        var values = Full();
        values["app.memory_commit_mb"] = "200.0";
        Assert.Contains("| 200.0 MB of private commit with 500,000 files | **no** |", new PerformanceReport(values).Markdown());
    }

    [Fact]
    public void Gives_the_other_memory_readings_the_display_and_the_network_under_the_table()
    {
        var markdown = new PerformanceReport(Full()).Markdown();
        Assert.Contains("- Memory in RAM: 80.1 MB private (Task Manager's Memory column), 140.0 MB with shared pages (working set).\n", markdown);
        Assert.Contains("- Display refresh: 60 Hz, at 150% scale.\n", markdown);
        Assert.Contains("- Typing: as Unicode key presses through Windows' input queue (SendInput).\n", markdown);
        Assert.Contains("- Wakeups while hidden: not counted on Windows, which keeps no count of them that can be read without an administrator.\n", markdown);
        Assert.Contains("- Network connections open at the end: none.\n", markdown);
        var values = Full();
        values["app.network_connections"] = "2";
        Assert.Contains("- Network connections open at the end: 2.\n", new PerformanceReport(values).Markdown());
    }

    [Fact]
    public void Says_where_a_keystrokes_time_went()
    {
        var values = Full();
        foreach (var (key, value) in KeystrokeSplit.Of([new(10, 1, 0, 0, 4), new(20, 2, 3, 1, 8)])!.Values("app.keystroke_split"))
        {
            values[key] = value;
        }
        var markdown = new PerformanceReport(values).Markdown();
        Assert.Contains(
            "- Where a keystroke's time went, median of each part: search 2.0 ms, resizing the window 3.0 ms (on 50% of keys), the rest 15.0 ms;"
            + " on average over the slowest 1 in 20 keys (1): search 2.0 ms, resizing the window 3.0 ms (on 100% of keys), the rest 15.0 ms."
            + " Icons are fetched on a thread of their own, so no key waits for one.\n", markdown);
        Assert.Contains(
            "- Before and after the panel handled a key, median: 8.0 ms handling it, 12.0 ms more until its frame was ready;"
            + " on average over the slowest 1 in 20 keys: 8.0 ms and 12.0 ms.\n", markdown);
        Assert.Contains(
            "- Keys that resized the window (1 of 2): median 20.0 ms, 95th percentile 20.0 ms to the frame ready;"
            + " the others: median 10.0 ms, 95th percentile 10.0 ms.\n", markdown);
    }

    [Fact]
    public void Gives_the_hotkeys_cross_checks()
    {
        var values = Full();
        values["app.hotkey_frame_ms.median"] = "20.000";
        values["app.hotkey_windows_ms.median"] = "25.000";
        Assert.Contains("- Hotkey to window's first frame ready: median 20.0 ms; to Windows reporting the window visible: median 25.0 ms.\n",
            new PerformanceReport(values).Markdown());
    }

    [Fact]
    public void Reads_measure_lines_and_nothing_else() =>
        Assert.Equal(
            new Dictionary<string, string>
            {
                ["speed_gate.slowest_median_ms"] = "2.310", ["machine.model"] = "ThinkPad", ["machine.processor"] = "Fast = yes",
            },
            PerformanceReport.MeasureLines(
                "running 1 test\r\nmeasure: speed_gate.slowest_median_ms=2.310\n  measure: machine.model=ThinkPad\n"
                + "measure: no value here\nQuery  report  50  1.20ms\nmeasure: machine.processor=Fast = yes\n"));
}
