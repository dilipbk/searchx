using System.Globalization;

namespace Ferrolight.Shell;

// What --measure times, summarised as the Mac's Measurement.swift summarises it,
// and written as the same `measure: key=value` values, so the two reports read alike.

/// <summary>The median, 95th percentile and worst of some timings, in milliseconds.</summary>
public sealed record LatencySummary(int Count, double Median, double P95, double Worst)
{
    /// <summary>Null without samples. The median is the upper middle of an even count, as the speed gate takes it; the 95th percentile is by nearest rank.</summary>
    public static LatencySummary? Of(IReadOnlyCollection<double> samples)
    {
        if (samples.Count == 0)
        {
            return null;
        }
        var sorted = samples.Order().ToArray();
        var rank = (int)Math.Ceiling(0.95 * sorted.Length);
        return new LatencySummary(sorted.Length, sorted[sorted.Length / 2], sorted[Math.Max(rank, 1) - 1], sorted[^1]);
    }

    /// <summary>The summary as <c>measure:</c> values named <c>name.count</c>, <c>name.median</c> and so on.</summary>
    public Dictionary<string, string> Values(string name) => new()
    {
        [$"{name}.count"] = Count.ToString(CultureInfo.InvariantCulture),
        [$"{name}.median"] = Median.ToString("F3", CultureInfo.InvariantCulture),
        [$"{name}.p95"] = P95.ToString("F3", CultureInfo.InvariantCulture),
        [$"{name}.worst"] = Worst.ToString("F3", CultureInfo.InvariantCulture),
    };
}

/// <summary>
/// One timed keystroke and its parts: the core's search for the Query typed,
/// resizing the window to fit the rows, and the rest (updating and drawing the
/// list); and when the panel had handled the key, which splits the same time
/// another way. Unlike the Mac's, there is no icon part: on Windows the icons
/// are fetched on a thread of their own, so no key waits for one.
/// </summary>
public sealed record KeystrokeTiming(
    double TotalMilliseconds, double SearchMilliseconds, double ResizeMilliseconds, int Resizes, double HandledMilliseconds)
{
    /// <summary>What the search and resizing leave of the whole; never below nothing.</summary>
    public double RestMilliseconds => Math.Max(TotalMilliseconds - SearchMilliseconds - ResizeMilliseconds, 0);

    /// <summary>From the panel having handled the key until its frame was ready.</summary>
    public double AfterHandlingMilliseconds => Math.Max(TotalMilliseconds - HandledMilliseconds, 0);
}

/// <summary>
/// Where the keystrokes' time went: the median of each part, and the average of
/// each over the slowest 1 in 20 keys, the ones a missed 95th percentile is
/// about; and the keys that resized the window against the others.
/// </summary>
public sealed record KeystrokeSplit(KeystrokeSplit.Part Median, KeystrokeSplit.Part Slowest, int SlowCount, LatencySummary? Resized, LatencySummary? Unresized)
{
    /// <param name="ResizedShare">The share of the keys that resized the window, from 0 to 1.</param>
    public sealed record Part(double Search, double Resize, double ResizedShare, double Rest, double Handling, double AfterHandling);

    /// <summary>Null without keys.</summary>
    public static KeystrokeSplit? Of(IReadOnlyList<KeystrokeTiming> keys)
    {
        if (keys.Count == 0)
        {
            return null;
        }
        static double Middle(IEnumerable<double> numbers)
        {
            var sorted = numbers.Order().ToArray();
            return sorted[sorted.Length / 2];
        }
        static double Share(IReadOnlyCollection<KeystrokeTiming> keys) => (double)keys.Count(key => key.Resizes > 0) / keys.Count;

        var median = new Part(
            Middle(keys.Select(key => key.SearchMilliseconds)),
            Middle(keys.Select(key => key.ResizeMilliseconds)),
            Share(keys),
            Middle(keys.Select(key => key.RestMilliseconds)),
            Middle(keys.Select(key => key.HandledMilliseconds)),
            Middle(keys.Select(key => key.AfterHandlingMilliseconds)));
        var slowCount = Math.Max((int)Math.Ceiling(keys.Count / 20.0), 1);
        // Stable, so keys of equal time keep the order they were typed in, as Swift's sort does.
        var slow = keys.OrderByDescending(key => key.TotalMilliseconds).Take(slowCount).ToList();
        var slowest = new Part(
            slow.Average(key => key.SearchMilliseconds),
            slow.Average(key => key.ResizeMilliseconds),
            Share(slow),
            slow.Average(key => key.RestMilliseconds),
            slow.Average(key => key.HandledMilliseconds),
            slow.Average(key => key.AfterHandlingMilliseconds));
        return new KeystrokeSplit(
            median, slowest, slowCount,
            LatencySummary.Of([.. keys.Where(key => key.Resizes > 0).Select(key => key.TotalMilliseconds)]),
            LatencySummary.Of([.. keys.Where(key => key.Resizes == 0).Select(key => key.TotalMilliseconds)]));
    }

    /// <summary>The split as <c>measure:</c> values named <c>name.median_search_ms</c> and so on.</summary>
    public Dictionary<string, string> Values(string name)
    {
        static string F3(double value) => value.ToString("F3", CultureInfo.InvariantCulture);
        var values = new Dictionary<string, string> { [$"{name}.slow_count"] = SlowCount.ToString(CultureInfo.InvariantCulture) };
        foreach (var (prefix, part) in new[] { ("median", Median), ("slow", Slowest) })
        {
            values[$"{name}.{prefix}_search_ms"] = F3(part.Search);
            values[$"{name}.{prefix}_resize_ms"] = F3(part.Resize);
            values[$"{name}.{prefix}_resized_share"] = F3(part.ResizedShare);
            values[$"{name}.{prefix}_rest_ms"] = F3(part.Rest);
            values[$"{name}.{prefix}_handling_ms"] = F3(part.Handling);
            values[$"{name}.{prefix}_after_handling_ms"] = F3(part.AfterHandling);
        }
        foreach (var (which, summary) in new[] { ("resized_ms", Resized), ("unresized_ms", Unresized) })
        {
            if (summary is not null)
            {
                foreach (var (key, value) in summary.Values($"{name}.{which}"))
                {
                    values[key] = value;
                }
            }
        }
        return values;
    }
}

/// <summary>One thread of this process and the processor time it has used since it started.</summary>
/// <param name="Name">The name the thread was given, <see cref="MainThread"/> for the interface's thread, or empty for one with none.</param>
public sealed record ThreadUsage(long Id, string Name, double ProcessorSeconds)
{
    /// <summary>What the interface's thread is called, as the Mac calls its main thread.</summary>
    public const string MainThread = "main thread";
}

/// <summary>
/// Where an idle reading's processor time went: what each thread used during
/// it, most first, to a tenth of a millisecond. Threads with the same name are
/// put together, and so are unnamed ones, counting those that ran; what is left
/// of the process's time was used by threads that ended during the reading.
/// </summary>
public sealed class ThreadSplit
{
    public sealed record Part(string Name, double Milliseconds);

    /// <summary>What the time of threads that ended during the reading is called.</summary>
    public const string Ended = "threads that ended during the reading";

    public IReadOnlyList<Part> Parts { get; }

    private ThreadSplit(IReadOnlyList<Part> parts) => Parts = parts;

    /// <summary>From every thread read at the start of the reading and at its end, and the process's processor time over it, read just outside them.</summary>
    public ThreadSplit(IReadOnlyList<ThreadUsage> before, IReadOnlyList<ThreadUsage> after, double processorMilliseconds)
    {
        var started = new Dictionary<long, double>();
        foreach (var thread in before)
        {
            started[thread.Id] = Math.Max(started.GetValueOrDefault(thread.Id), thread.ProcessorSeconds);
        }
        var groups = new Dictionary<string, (double Milliseconds, int Threads)>(StringComparer.Ordinal);
        var counted = 0.0;
        foreach (var thread in after)
        {
            var milliseconds = Math.Max(thread.ProcessorSeconds - started.GetValueOrDefault(thread.Id), 0) * 1000;
            if (milliseconds <= 0)
            {
                continue;
            }
            counted += milliseconds;
            var name = string.Join(' ', thread.Name.Replace(';', ',').Split(['\r', '\n'], StringSplitOptions.None));
            var group = groups.GetValueOrDefault(name);
            groups[name] = (group.Milliseconds + milliseconds, group.Threads + 1);
        }
        var parts = groups.Select(pair =>
        {
            var (name, (milliseconds, threads)) = (pair.Key, pair.Value);
            var label = name.Length == 0
                ? threads == 1 ? "1 unnamed thread" : $"{threads} unnamed threads"
                : threads == 1 ? name : $"{name} ({threads} threads)";
            return new Part(label, milliseconds);
        }).Append(new Part(Ended, processorMilliseconds - counted));
        Parts = [.. parts
            .Select(part => part with { Milliseconds = Math.Round(part.Milliseconds * 10, MidpointRounding.AwayFromZero) / 10 })
            .Where(part => part.Milliseconds >= 0.1)
            .OrderByDescending(part => part.Milliseconds)
            .ThenBy(part => part.Name, StringComparer.Ordinal)];
    }

    /// <summary>"5.0 notify-rs windows loop; 1.2 main thread": how --measure writes it.</summary>
    public string Value => string.Join("; ", Parts.Select(part => $"{part.Milliseconds.ToString("F1", CultureInfo.InvariantCulture)} {part.Name}"));

    /// <summary>From its <see cref="Value"/>; null if that is not one.</summary>
    public static ThreadSplit? FromValue(string value)
    {
        var parts = new List<Part>();
        foreach (var entry in value.Split("; ").Where(entry => entry.Length > 0))
        {
            var space = entry.IndexOf(' ');
            if (space < 0 || !double.TryParse(entry[..space], NumberStyles.Float, CultureInfo.InvariantCulture, out var milliseconds))
            {
                return null;
            }
            parts.Add(new Part(entry[(space + 1)..], milliseconds));
        }
        return new ThreadSplit(parts);
    }

    /// <summary>"notify-rs windows loop 5.0 ms, main thread 1.2 ms", as the report says it.</summary>
    public string Text => Parts.Count == 0
        ? "no thread used 0.1 ms or more"
        : string.Join(", ", Parts.Select(part => $"{part.Name} {part.Milliseconds.ToString("F1", CultureInfo.InvariantCulture)} ms"));
}

/// <summary>
/// What --measure prints while it runs, in the Mac's words: which step it is
/// on, and when a long wait ends, so that a run that is only waiting can be told
/// from one that is stuck, and a stuck one says where.
/// </summary>
public static class MeasureProgress
{
    public static string Showing(int runs) =>
        $"showing the panel and typing a Query into it, {(runs == 1 ? "once" : $"{runs} times")}";

    /// <summary>Every fifth run and the last; null for the others.</summary>
    public static string? Shown(int run, int runs) =>
        run % 5 == 0 || run == runs ? $"  shown {run} of {runs} times" : null;

    /// <summary>
    /// The start of one of the two idle readings, with the clock time it ends.
    /// The second listens to the clipboard as the clipboard history does on
    /// Windows, where it is told of each copy rather than looking twice a second.
    /// </summary>
    public static string Idle(int reading, int seconds, bool listeningToClipboard, DateTimeOffset start, TimeZoneInfo zone)
    {
        var until = TimeZoneInfo.ConvertTime(start.AddSeconds(seconds), zone).ToString("HH:mm:ss", CultureInfo.InvariantCulture);
        var how = listeningToClipboard ? "hidden and listening to the clipboard" : "hidden";
        return $"idle reading {reading} of 2, {how}: {seconds} s, until {until}";
    }
}
