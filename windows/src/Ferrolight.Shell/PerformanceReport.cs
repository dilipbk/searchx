using System.Globalization;

namespace Ferrolight.Shell;

/// <summary>
/// The report scripts/measure-windows.ps1 writes: the PC, the commit, and each
/// number beside its target in docs/FEATURES.md, as a Markdown table with the
/// Mac's rows, targets and judgements (macos/Sources/FerrolightKit/Measurement.swift).
/// It is built from <c>measure: key=value</c> values, the app's own and those the
/// script gathers (the PC, the commit, and the search core's tests). The PC is
/// named only by what the script gives: its maker and model, processor, memory,
/// Windows version and architecture, never its name or the person's.
/// </summary>
public sealed class PerformanceReport(IReadOnlyDictionary<string, string> values)
{
    /// <summary>Whether a number meets its target.</summary>
    public enum Met
    {
        Yes,
        No,
        /// <summary>The run was not one the target is about, such as a smaller index.</summary>
        NotApplicable,
        NotMeasured,
        /// <summary>Shown for context, with no target of its own.</summary>
        NotATarget,
    }

    public sealed record Row(string What, string Target, string Result, Met Met);

    public const string SearchCore = "Search core: a Query over 1,000,000 file names";
    public const string Hotkey = "Hotkey to window visible";
    public const string Keystroke = "Keystroke to Results updated (frame ready)";
    public const string KeystrokeOnScreen = "Keystroke to Results on screen (at the next refresh)";
    public const string Memory = "Memory with a 500,000-file index";
    public const string Idle = "Processor use while hidden";
    public const string IdleWithClipboard = "Processor use while hidden, clipboard history on";

    /// <summary>Every row, in order: the Mac's.</summary>
    public static readonly string[] Measures = [SearchCore, Hotkey, Keystroke, KeystrokeOnScreen, Memory, Idle, IdleWithClipboard];

    /// <summary>The idle targets' bound: under one thousandth of one processor core is taken as no processor use.</summary>
    private const double IdleShare = 0.001;

    private static readonly CultureInfo Invariant = CultureInfo.InvariantCulture;

    /// <summary>The <c>measure: key=value</c> lines in <paramref name="text"/>, wherever they are; other lines are left out.</summary>
    public static Dictionary<string, string> MeasureLines(string text)
    {
        var found = new Dictionary<string, string>();
        foreach (var line in text.Split(['\r', '\n'], StringSplitOptions.RemoveEmptyEntries))
        {
            var trimmed = line.Trim(' ', '\t');
            if (!trimmed.StartsWith("measure: ", StringComparison.Ordinal))
            {
                continue;
            }
            var pair = trimmed["measure: ".Length..];
            var equals = pair.IndexOf('=');
            if (equals < 0)
            {
                continue;
            }
            var key = pair[..equals].Trim(' ', '\t');
            if (key.Length > 0)
            {
                found[key] = pair[(equals + 1)..];
            }
        }
        return found;
    }

    private double? Number(string key) =>
        values.TryGetValue(key, out var text) && double.TryParse(text, NumberStyles.Float, Invariant, out var number) ? number : null;

    private string? Text(string key) => values.TryGetValue(key, out var text) && text.Length > 0 ? text : null;

    private static string F(double value, int decimals) => value.ToString($"F{decimals}", Invariant);

    /// <summary>"500,000": thousands grouped with commas, whatever this PC's region.</summary>
    internal static string Grouped(long number) => number.ToString("#,0", Invariant);

    private Row LatencyRow(string what, string key, double? target)
    {
        var targetText = target is double t ? $"within {(int)t} ms" : "none; shown for context";
        if (Number($"{key}.median") is not double median || Number($"{key}.p95") is not double p95 || Number($"{key}.worst") is not double worst)
        {
            return new Row(what, targetText, "not measured", Met.NotMeasured);
        }
        var count = Text($"{key}.count") is string n ? $" ({n} times)" : "";
        var result = $"median {F(median, 1)} ms, 95% {F(p95, 1)} ms, worst {F(worst, 1)} ms{count}";
        return target is double bound
            ? new Row(what, targetText, result, p95 <= bound ? Met.Yes : Met.No)
            : new Row(what, targetText, result, Met.NotATarget);
    }

    private Row IdleRow(string what, string key)
    {
        const string target = "none (under 0.1% of one core)";
        if (Number("app.idle_seconds") is not double seconds || seconds <= 0 || Number($"{key}_processor_ms") is not double milliseconds)
        {
            return new Row(what, target, "not measured", Met.NotMeasured);
        }
        var share = milliseconds / (seconds * 1000);
        var result = $"{F(share * 100, 3)}% of one core ({F(milliseconds, 0)} ms in {F(seconds, 0)} s)";
        return new Row(what, target, result, share < IdleShare ? Met.Yes : Met.No);
    }

    /// <summary>One row for each of <see cref="Measures"/>.</summary>
    public IReadOnlyList<Row> Rows
    {
        get
        {
            var rows = new List<Row>();
            const string coreTarget = "under 10 ms";
            if (Number("speed_gate.slowest_median_ms") is double coreMedian)
            {
                var result = $"slowest Query's median {F(coreMedian, 2)} ms";
                if (Number("speed_gate.slowest_run_ms") is double run)
                {
                    result += $", slowest single run {F(run, 2)} ms";
                }
                rows.Add(new Row(SearchCore, coreTarget, result, coreMedian < 10 ? Met.Yes : Met.No));
            }
            else
            {
                rows.Add(new Row(SearchCore, coreTarget, "not measured", Met.NotMeasured));
            }

            rows.Add(LatencyRow(Hotkey, "app.hotkey_screen_ms", 50));
            rows.Add(LatencyRow(Keystroke, "app.keystroke_frame_ms", 16));
            rows.Add(LatencyRow(KeystrokeOnScreen, "app.keystroke_screen_ms", null));

            // Private commit: what the app owns whether in RAM or paged out, as the Mac's footprint counts it.
            const string memoryTarget = "under 150 MB";
            if (Number("app.memory_commit_mb") is double megabytes && Number("app.index_files") is double files)
            {
                var result = $"{F(megabytes, 1)} MB of private commit with {Grouped((long)files)} files";
                var met = files < 500_000 ? Met.NotApplicable : megabytes < 150 ? Met.Yes : Met.No;
                rows.Add(new Row(Memory, memoryTarget, result, met));
            }
            else
            {
                rows.Add(new Row(Memory, memoryTarget, "not measured", Met.NotMeasured));
            }

            rows.Add(IdleRow(Idle, "app.idle"));
            rows.Add(IdleRow(IdleWithClipboard, "app.idle_clipboard"));
            return rows;
        }
    }

    /// <summary>The PC by its maker and model, or "Windows PC" when Windows does not say them.</summary>
    private string Name => string.Join(' ', new[] { Text("machine.maker"), Text("machine.model") }.OfType<string>()) is { Length: > 0 } name
        ? name
        : "Windows PC";

    /// <summary>The PC on one line: "Lenovo ThinkPad X1 Carbon Gen 12, Intel Core Ultra 7 155U, 32 GB, Windows 11 Pro 24H2 (build 26100.2605), x64".</summary>
    private string Pc
    {
        get
        {
            var parts = new List<string>();
            if (Name != "Windows PC")
            {
                parts.Add(Name);
            }
            parts.AddRange(new[] { "machine.processor", "machine.memory", "machine.windows", "machine.arch" }.Select(Text).OfType<string>());
            return string.Join(", ", parts);
        }
    }

    /// <summary>Lines about how the numbers were got, under the table.</summary>
    private List<string> Details()
    {
        var lines = new List<string>();
        if (Number("app.index_files") is double files && Number("app.index_seconds") is double seconds)
        {
            var folders = Number("app.index_folders") is double f ? $" and {Grouped((long)f)} folders" : "";
            lines.Add($"Index: {Grouped((long)files)} files{folders} read from scratch in {F(seconds, 1)} s.");
        }
        if (Number("app.memory_private_working_set_mb") is double privateSet && Number("app.memory_working_set_mb") is double workingSet)
        {
            lines.Add($"Memory in RAM: {F(privateSet, 1)} MB private (Task Manager's Memory column), {F(workingSet, 1)} MB with shared pages (working set).");
        }
        if (Number("app.hotkey_frame_ms.median") is double frame)
        {
            var line = $"Hotkey to window's first frame ready: median {F(frame, 1)} ms";
            if (Number("app.hotkey_windows_ms.median") is double shown)
            {
                line += $"; to Windows reporting the window visible: median {F(shown, 1)} ms";
            }
            lines.Add(line + ".");
        }
        lines.AddRange(KeystrokeLines());
        foreach (var (key, when) in new[] { ("app.idle_threads", "while hidden"), ("app.idle_clipboard_threads", "while hidden with clipboard history on") })
        {
            if (values.TryGetValue(key, out var value) && ThreadSplit.FromValue(value) is { } split)
            {
                lines.Add($"Processor time {when}, by thread: {split.Text}.");
            }
        }
        if (Number("app.idle_processor_ms") is not null)
        {
            lines.Add("Wakeups while hidden: not counted on Windows, which keeps no count of them that can be read without an administrator.");
        }
        if (Text("app.display_hz") is string hz)
        {
            var scale = Number("app.display_scale") is double s ? $", at {F(s * 100, 0)}% scale" : "";
            lines.Add($"Display refresh: {hz} Hz{scale}.");
        }
        if (values.ContainsKey("app.runs"))
        {
            lines.Add("Typing: as Unicode key presses through Windows' input queue (SendInput).");
        }
        if (Number("app.network_connections") is double connections)
        {
            lines.Add($"Network connections open at the end: {(connections == 0 ? "none" : F(connections, 0))}.");
        }
        if (Number("crawl.first_index_s") is double first)
        {
            var line = $"Reading a real tree of {Grouped((long)(Number("crawl.files") ?? 0))} files (crawl test): {F(first, 1)} s from scratch";
            if (Number("crawl.warm_index_s") is double warm)
            {
                line += $", {F(warm, 1)} s again with the tree cached";
            }
            if (Number("crawl.load_s") is double load)
            {
                line += $", {F(load, 2)} s to load the saved index";
            }
            if (Number("crawl.bytes_per_file") is double bytes)
            {
                line += $"; {F(bytes, 0)} bytes a file";
            }
            lines.Add(line + ".");
        }
        if (Number("speed_gate.bytes_per_file") is double perFile)
        {
            lines.Add($"Search core's index (speed gate): {F(perFile, 0)} bytes a file.");
        }
        return lines;
    }

    /// <summary>Where a keystroke's time went, as lines; none if it was not measured.</summary>
    private IEnumerable<string> KeystrokeLines()
    {
        const string name = "app.keystroke_split";
        if (Text($"{name}.slow_count") is not string count)
        {
            yield break;
        }
        string? Part(string prefix) =>
            Number($"{name}.{prefix}_search_ms") is double search
            && Number($"{name}.{prefix}_resize_ms") is double resize
            && Number($"{name}.{prefix}_resized_share") is double share
            && Number($"{name}.{prefix}_rest_ms") is double rest
                ? $"search {F(search, 1)} ms, resizing the window {F(resize, 1)} ms (on {F(share * 100, 0)}% of keys), the rest {F(rest, 1)} ms"
                : null;
        if (Part("median") is string median && Part("slow") is string slow)
        {
            yield return $"Where a keystroke's time went, median of each part: {median}; on average over the slowest 1 in 20 keys ({count}): {slow}."
                + " Icons are fetched on a thread of their own, so no key waits for one.";
        }
        if (Number($"{name}.median_handling_ms") is double handling && Number($"{name}.median_after_handling_ms") is double after
            && Number($"{name}.slow_handling_ms") is double slowHandling && Number($"{name}.slow_after_handling_ms") is double slowAfter)
        {
            yield return $"Before and after the panel handled a key, median: {F(handling, 1)} ms handling it, {F(after, 1)} ms more until its frame was ready;"
                + $" on average over the slowest 1 in 20 keys: {F(slowHandling, 1)} ms and {F(slowAfter, 1)} ms.";
        }
        (int Count, string Text)? Summary(string which) =>
            Number($"{name}.{which}_ms.count") is double n && Number($"{name}.{which}_ms.median") is double m && Number($"{name}.{which}_ms.p95") is double p
                ? ((int)n, $"median {F(m, 1)} ms, 95th percentile {F(p, 1)} ms")
                : null;
        switch (Summary("resized"), Summary("unresized"))
        {
            case ({ } resized, { } unresized):
                yield return $"Keys that resized the window ({resized.Count} of {resized.Count + unresized.Count}): {resized.Text} to the frame ready; the others: {unresized.Text}.";
                break;
            case ({ } resized, null):
                yield return $"Every key resized the window: {resized.Text} to the frame ready.";
                break;
            case (null, not null):
                yield return "No key resized the window.";
                break;
        }
    }

    private static string MetText(Met met) => met switch
    {
        Met.Yes => "yes",
        Met.No => "**no**",
        Met.NotApplicable => "n/a",
        Met.NotMeasured => "not measured",
        _ => "—",
    };

    /// <summary>The report as Markdown, ready to paste into docs/PERFORMANCE.md.</summary>
    public string Markdown()
    {
        var lines = new List<string>
        {
            $"### {Name}, {Text("run.date") ?? ""}",
            "",
            $"- PC: {Pc}",
            $"- Ferrolight: commit {Text("run.commit") ?? "unknown"}{(Text("run.dirty") == "true" ? ", with uncommitted changes" : "")}",
        };
        var how = "- Measured with `scripts/measure-windows.ps1`";
        if (Text("app.runs") is string runs)
        {
            how += $": the panel shown {runs} times";
        }
        if (Text("app.idle_seconds") is string idle)
        {
            how += $", {idle} s for each idle reading";
        }
        lines.Add(how);
        if (Text("run.mode") == "quick")
        {
            lines.Add("- Quick run (a smaller tree and fewer runs), made to check the measurement works; not for publishing.");
        }
        lines.Add("");
        lines.Add("| What | Target | Result | Met |");
        lines.Add("| --- | --- | --- | --- |");
        lines.AddRange(Rows.Select(row => $"| {row.What} | {row.Target} | {row.Result} | {MetText(row.Met)} |"));
        var details = Details();
        if (details.Count > 0)
        {
            lines.Add("");
            lines.AddRange(details.Select(line => $"- {line}"));
        }
        return string.Join('\n', lines) + "\n";
    }
}
