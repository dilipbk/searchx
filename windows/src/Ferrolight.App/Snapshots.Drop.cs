using System.Diagnostics;
using System.Globalization;
using Ferrolight.Shell;
using Ferrolight.Win32;

namespace Ferrolight.App;

/// <summary>
/// The drop as it moves on screen, which no still picture shows: how long after
/// a key it rests behind the Selected Result, for one key and for keys held
/// down, read from the screen itself.
/// </summary>
internal static partial class Snapshots
{
    /// <summary>The longest the drop may take to rest: its spring settles in under half a second, and the runners compose the screen slowly.</summary>
    private const double DropRestsWithin = 700;

    private static async Task CheckDropMovesAsync(PanelWindow panel, SearchModel model, PixelRect workArea, double scale, CheckReport report)
    {
        // The runners may have Windows' animations off.
        panel.AnimationsForced = true;
        try
        {
            model.Edit("sample");
            panel.ShowAt(workArea, scale);
            await Task.Delay(1500);
            foreach (var (name, moves) in new[] { ("one key", 1), ("keys held down", Math.Min(model.Results.Count, PanelLayout.VisibleRows) - 2) })
            {
                using var stop = new CancellationTokenSource();
                var clock = Stopwatch.StartNew();
                var area = panel.ClientArea;
                var watching = Task.Run(() => WatchDrop(area, scale, clock, stop.Token));
                await Task.Delay(100);
                var handling = new List<double>();
                double last = 0;
                for (var i = 0; i < moves; i++)
                {
                    last = clock.Elapsed.TotalMilliseconds;
                    model.SelectNext();
                    handling.Add(clock.Elapsed.TotalMilliseconds - last);
                    // As often as Windows repeats a key held down.
                    await Task.Delay(33);
                }
                await Task.Delay(2500);
                stop.Cancel();
                var seen = await watching;
                var rests = seen[^1].Top;
                var moving = seen.FindLastIndex(at => Math.Abs(at.Top - rests) > 1);
                var settled = moving < 0 ? 0 : seen[moving].At - last;
                var way = string.Join(", ", seen.Where((at, i) => at.At >= last - 40 && (i == 0 || at.Top != seen[i - 1].Top))
                    .Select(at => string.Create(CultureInfo.InvariantCulture, $"{at.At - last:0}:{at.Top}")));
                report.Note(string.Create(CultureInfo.InvariantCulture,
                    $"the drop, {name}: each handled in {handling.Average():0.0} ms (at most {handling.Max():0.0}); its top, ms after the last key: {way}"));
                report.Check(seen[0].Top >= 0 && rests > seen[0].Top && settled < DropRestsWithin,
                    string.Create(CultureInfo.InvariantCulture, $"the drop, {name}: rests behind the Selected Result {settled:0} ms after the last (within {DropRestsWithin:0})"));
            }
        }
        finally
        {
            panel.AnimationsForced = null;
        }
    }

    /// <summary>
    /// Where the drop's top is, in pixels below the first row's, each time the
    /// screen is read until <paramref name="stop"/>: the first pixel that is not
    /// the Panel's own colour in a line down the Results, left of every icon. -1 where there is none.
    /// </summary>
    private static List<(double At, int Top)> WatchDrop(PixelRect panel, double scale, Stopwatch clock, CancellationToken stop)
    {
        var top = (int)Math.Ceiling((PanelLayout.FieldHeight + PanelLayout.SeparatorHeight + 1) * scale);
        var line = new PixelRect(panel.X + (int)((Tokens.Panel.Inset + Tokens.Radius.Drop + 1) * scale), panel.Y + top, 1, panel.Height - top - 2);
        var seen = new List<(double, int)>();
        while (!stop.IsCancellationRequested)
        {
            var at = clock.Elapsed.TotalMilliseconds;
            var pixels = ScreenCapture.Capture(line).Pixels;
            var found = Enumerable.Range(0, line.Height).FirstOrDefault(
                y => Enumerable.Range(0, 3).Any(part => Math.Abs(pixels[y * 4 + part] - pixels[part]) > 24), -1);
            seen.Add((at, found));
            Thread.Sleep(5);
        }
        return seen;
    }
}
