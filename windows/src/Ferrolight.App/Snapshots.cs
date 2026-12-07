using System.Runtime.InteropServices.WindowsRuntime;
using Ferrolight.Core;
using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media.Imaging;
using Windows.Graphics.Imaging;
using Windows.Storage.Streams;
using CoreLibrary = Ferrolight.Core.Core;

namespace Ferrolight.App;

/// <summary>
/// <c>Ferrolight.exe --snapshots folder --theme light|dark</c>: renders each
/// screen state of the panel to a PNG, as the Mac's FerrolightSnapshots does,
/// over a real core filled with sample Items. The pictures use placeholder
/// icons and a solid background, so they are the same on every machine; one
/// more, of the real window as Windows composited it, shows the backdrop and
/// corners, and one last one lists the apps the machine really has, with their
/// own icons, to see the icons drawn. A picture that comes out blank or too
/// small fails the run.
/// </summary>
internal static class Snapshots
{
    /// <summary>Sample apps, with locators as Start's app list gives them (AppUserModelIDs). Only data for the pictures.</summary>
    private static readonly Item[] SampleApps =
    [
        new("Calculator", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"),
        new("Calendar", "microsoft.windowscommunicationsapps_8wekyb3d8bbwe!microsoft.windowslive.calendar"),
        new("Camera", "Microsoft.WindowsCamera_8wekyb3d8bbwe!App"),
        new("Clock", "Microsoft.WindowsAlarms_8wekyb3d8bbwe!App"),
        new("File Explorer", "Microsoft.Windows.Explorer"),
        new("Microsoft Edge", "MSEdge"),
        new("Notepad", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App"),
        new("Paint", "Microsoft.Paint_8wekyb3d8bbwe!App"),
        new("Photos", "Microsoft.Windows.Photos_8wekyb3d8bbwe!App"),
        new("Snipping Tool", "Microsoft.ScreenSketch_8wekyb3d8bbwe!App"),
        new("Terminal", "Microsoft.WindowsTerminal_8wekyb3d8bbwe!App"),
        new("Visual Studio Code", "Microsoft.VisualStudioCode"),
        new("Weather", "Microsoft.BingWeather_8wekyb3d8bbwe!App"),
        new("Windows Media Player Legacy Edition with Visualizations, Plug-ins and Enhancements for Home and Pro", @"{6D809377-6AF0-444B-8957-A3773F02200E}\Windows Media Player\wmplayer.exe"),
    ];

    /// <summary>Each screen state: its name, and how to put the model in it.</summary>
    private static readonly (string Name, Action<SearchModel> Apply)[] States =
    [
        ("empty-query", model => model.Edit("")),
        ("query-cal", model => model.Edit("cal")),
        ("query-cal-second-selected", model => { model.Edit("cal"); model.SelectNext(); }),
        ("no-matches", model => model.Edit("zzqqxx")),
        ("long-name", model => model.Edit("windows media")),
        ("many-results", model => model.Edit("e")),
        ("settings-pages", model => model.Edit("bluetooth")),
    ];

    public static async Task RunAsync(string folder, ApplicationTheme theme)
    {
        var themeName = theme == ApplicationTheme.Dark ? "dark" : "light";
        var lines = new List<string>();
        var passed = true;
        try
        {
            Directory.CreateDirectory(folder);
            var core = new CoreLibrary();
            core.ReplaceItems(Kind.App, SampleApps);
            core.ReplaceItems(Kind.Settings, SettingsPages.Items);
            // A few apps opened before, so the empty Query lists them as it would on a used PC.
            foreach (var (query, name) in new[] { ("calc", "Calculator"), ("term", "Terminal"), ("code", "Visual Studio Code") })
            {
                core.RecordPick(query, core.Search(query, 10).First(r => r.Name == name));
            }

            var model = new SearchModel(core, _ => { }, () => { });
            var panel = new PanelWindow(model) { HidesWhenDeactivated = false };
            panel.UseSolidBackground();
            var (workArea, scale) = Monitors.UnderPointer();
            panel.ShowAt(workArea, scale);

            foreach (var (name, apply) in States)
            {
                apply(model);
                await Task.Delay(400);
                var bitmap = new RenderTargetBitmap();
                await bitmap.RenderAsync(panel.Contents);
                var pixels = (await bitmap.GetPixelsAsync()).ToArray();
                passed &= await KeepAsync(folder, $"search-{name}-{themeName}.png", pixels, bitmap.PixelWidth, bitmap.PixelHeight, scale, lines);
            }

            // The real window, acrylic and corners, as Windows drew it on screen.
            model.Edit("cal");
            panel.UseAcrylic();
            panel.ShowAt(workArea, scale);
            await Task.Delay(1000);
            // The panel as seen: its client area, without the window's invisible borders.
            var area = panel.ClientArea;
            var file = $"window-composited-{themeName}.png";
            var covered = !WindowStyle.IsSeenAt(panel.Handle, area);
            passed &= await KeepAsync(folder, file, ScreenCapture.Capture(area), area.Width, area.Height, scale, lines,
                covered ? "is not of the panel: another window covers it on screen" : null);

            // The apps this machine has, with their own icons, as Windows drew them.
            core.ReplaceItems(Kind.App, AppRules.Select(await AppsFolder.ReadAsync()));
            using var icons = new AppIcons();
            panel.Icons = icons;
            model.Edit("c");
            panel.ShowAt(workArea, scale);
            await Task.Delay(3000);
            area = panel.ClientArea;
            file = $"window-app-icons-{themeName}.png";
            covered = !WindowStyle.IsSeenAt(panel.Handle, area);
            passed &= await KeepAsync(folder, file, ScreenCapture.Capture(area), area.Width, area.Height, scale, lines,
                covered ? "is not of the panel: another window covers it on screen" : null);
        }
        catch (Exception exception)
        {
            lines.Add($"FAIL  the snapshots stopped: {exception}");
            passed = false;
        }

        File.WriteAllLines(Path.Combine(folder, $"snapshots-{themeName}.txt"), lines);
        Environment.Exit(passed ? 0 : 1);
    }

    /// <summary>Checks one picture and, whatever it shows, writes it, so a failed one can be looked at too.</summary>
    private static async Task<bool> KeepAsync(string folder, string file, byte[] bgra, int width, int height, double scale, List<string> lines, string? knownProblem = null)
    {
        var problem = knownProblem ?? SnapshotCheck.Problem(bgra, width, height,
            minimumWidth: (int)(PanelLayout.Width * scale * 0.9), minimumHeight: (int)(PanelLayout.FieldHeight * scale * 0.9));
        await File.WriteAllBytesAsync(Path.Combine(folder, file), await PngAsync(bgra, width, height, scale));
        lines.Add(problem is null ? $"ok    {file} ({width}×{height})" : $"FAIL  {file} {problem}");
        return problem is null;
    }

    private static async Task<byte[]> PngAsync(byte[] bgra, int width, int height, double scale)
    {
        using var stream = new InMemoryRandomAccessStream();
        var encoder = await BitmapEncoder.CreateAsync(BitmapEncoder.PngEncoderId, stream);
        encoder.SetPixelData(BitmapPixelFormat.Bgra8, BitmapAlphaMode.Premultiplied, (uint)width, (uint)height, 96 * scale, 96 * scale, bgra);
        await encoder.FlushAsync();
        var png = new byte[stream.Size];
        using var reader = new DataReader(stream.GetInputStreamAt(0));
        await reader.LoadAsync((uint)stream.Size);
        reader.ReadBytes(png);
        return png;
    }
}
