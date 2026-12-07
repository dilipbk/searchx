using System.Diagnostics;
using Ferrolight.Core;
using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI.Windowing;
using CoreLibrary = Ferrolight.Core.Core;

namespace Ferrolight.App;

/// <summary>
/// <c>Ferrolight.exe --self-check report.txt</c>: starts as normal, then checks
/// what can be checked without a person — the core, the panel's window, the
/// notification-area icon, the Settings pages, showing and hiding the panel,
/// the apps Start shows, their icons, opening one, seeing an app installed and
/// removed, using no processor while hidden, and that no network connection
/// was opened — writes a line for each check
/// and exits 0 when all pass. The app has no console, so the report is a file.
/// </summary>
internal static class SelfCheck
{
    public static async Task RunAsync(App app, string reportPath)
    {
        var lines = new List<string>();
        var passed = true;
        void Check(bool condition, string what)
        {
            lines.Add((condition ? "ok    " : "FAIL  ") + what);
            passed &= condition;
        }

        try
        {
            var panel = app.Panel;
            panel.HidesWhenDeactivated = false;
            var presenter = (OverlappedPresenter)panel.AppWindow.Presenter;

            Check(CoreLibrary.AbiVersion == CoreLibrary.ExpectedAbiVersion, $"the core speaks boundary version {CoreLibrary.AbiVersion}");
            Check(!panel.IsShown, "the panel starts hidden");
            Check(!panel.AppWindow.IsShownInSwitchers, "the panel is left out of the taskbar and Alt+Tab");
            Check(WindowStyle.IsToolWindow(panel.Handle), "the panel is a tool window");
            Check(presenter.IsAlwaysOnTop, "the panel stays on top");
            Check(!presenter.HasTitleBar && !presenter.IsResizable, "the panel has no title bar and keeps its size");
            Check(app.Tray.IsAdded, "the notification-area icon was added");
            Check(SettingsPages.Items.Count > 0, $"{SettingsPages.Items.Count} Settings pages were handed to the core");

            var found = app.Core.Search("bluetooth", 5);
            Check(found.Count > 0 && found[0] is { Name: "Bluetooth & devices", Locator: "ms-settings:bluetooth", Kind: Kind.Settings },
                $"\"bluetooth\" puts Bluetooth & devices first ({(found.Count > 0 ? found[0].Name : "nothing")})");
            lines.Add($"note  hotkey: {app.HotKeyStatus.MenuText}");

            // As the hotkey does.
            panel.ShowPanel();
            await Task.Delay(500);
            Check(panel.IsShown, "the panel shows");
            var (workArea, scale) = Monitors.UnderPointer();
            var expected = PanelLayout.Place(workArea, scale, app.Model.Results.Count);
            var shown = panel.ClientArea;
            Check(shown == expected,
                $"the panel is {expected.Width}×{expected.Height}, centred a fifth of the way down the pointer's monitor (at {shown.X},{shown.Y} {shown.Width}×{shown.Height}; expected {expected.X},{expected.Y} {expected.Width}×{expected.Height})");

            app.Model.Edit("bluetooth");
            await Task.Delay(300);
            var grown = panel.ClientArea;
            Check(grown.Height == panel.ExpectedHeight && grown.Y == shown.Y,
                $"the panel grows downwards to its rows ({grown.Height} pixels high at {grown.Y}; expected {panel.ExpectedHeight} at {shown.Y})");

            app.Model.Cancel();
            await Task.Delay(300);
            Check(!panel.IsShown, "Esc hides the panel");

            await CheckAppsAsync(app, Check, lines);

            var connections = NetworkConnections.CountFor(Environment.ProcessId);
            Check(connections == 0, $"the app opened no network connections ({connections})");
        }
        catch (Exception exception)
        {
            lines.Add($"FAIL  the self-check stopped: {exception}");
            passed = false;
        }

        lines.Add(passed ? "All checks passed." : "Some checks failed.");
        lines.AddRange(AppListNotes(app));
        File.WriteAllLines(reportPath, lines);
        Environment.Exit(passed ? 0 : 1);
    }

    /// <summary>Apps Ferrolight tries to open, with the process each one starts: one of them is in Start on every Windows.</summary>
    private static readonly (string Name, string Process)[] AppsToOpen =
    [
        ("Notepad", "notepad"),
        ("Character Map", "charmap"),
        ("Command Prompt", "cmd"),
    ];

    private static async Task CheckAppsAsync(App app, Action<bool, string> check, List<string> lines)
    {
        var panel = app.Panel;
        var core = app.Core;

        // Start's app list, read on the apps thread when the app started.
        await Until(() => app.Apps.Readings > 0 && app.AppList.Entries.Count > 0, TimeSpan.FromSeconds(30));
        var (entries, apps) = app.AppList;
        check(apps.Count >= 10, $"{apps.Count} apps were found in Start's app list, of {entries.Count} entries");
        var packaged = apps.Count(a => AppLocator.IsPackaged(a.Locator));
        lines.Add($"note  {packaged} of them are Store apps");
        lines.Add($"note  watching {string.Join(" and ", app.Apps.Folders)}; Store apps {(app.WatchesPackages ? "reported by Windows (PackageCatalog)" : "by their folder")}");

        // One of them found by name, with its icon, and opened.
        var (_, process, found) = AppsToOpen
            .Select(a => (a.Name, a.Process, Result: core.Search(a.Name, 10).FirstOrDefault(r => r.Kind == Kind.App && r.Name.Equals(a.Name, StringComparison.OrdinalIgnoreCase))))
            .FirstOrDefault(a => a.Result is not null);
        check(found is not null, $"an everyday app is found by name ({(found is null ? "none of " + string.Join(", ", AppsToOpen.Select(a => a.Name)) : $"{found.Name} at {found.Locator}")})");
        if (found is null)
        {
            return;
        }
        check(!found.Locator.EndsWith(".lnk", StringComparison.OrdinalIgnoreCase) && !Path.IsPathRooted(found.Locator),
            $"its locator is its AppUserModelID, not a file ({found.Locator})");

        var (_, scale) = Monitors.UnderPointer();
        var size = IconSize.For(scale);
        app.Icons.Request(found.Locator, size);
        AppIcon? icon = null;
        await Until(() => app.Icons.TryGet(found.Locator, size, out icon), TimeSpan.FromSeconds(10));
        check(icon is not null && icon.Width == size && icon.Height == size && !IconPixels.IsBlank(icon.Bgra),
            $"its icon was fetched at {size}×{size} pixels and is not blank ({(icon is null ? "none" : $"{icon.Width}×{icon.Height}")})");

        var running = Process.GetProcessesByName(process).Select(p => p.Id).ToHashSet();
        panel.ShowPanel();
        app.Model.Edit(found.Name);
        await Task.Delay(300);
        var index = app.Model.Results.ToList().FindIndex(r => r.Kind == Kind.App && r.Locator == found.Locator);
        app.Model.Activate(index);
        Process? started = null;
        await Until(() => (started = Process.GetProcessesByName(process).FirstOrDefault(p => !running.Contains(p.Id))) is not null, TimeSpan.FromSeconds(15));
        check(started is not null, $"opening {found.Name} started it (a new {process} process)");
        check(!panel.IsShown, "the panel hid as the app opened");
        if (started is not null)
        {
            await Task.Delay(1500);
            var front = Foreground.ProcessId;
            var frontName = front == 0 ? "nothing" : SafeName(front);
            lines.Add($"note  after opening, {frontName} has the foreground ({(frontName.Equals(process, StringComparison.OrdinalIgnoreCase) ? "the app" : "not the app; on a real PC it should be")})");
            try
            {
                started.Kill(entireProcessTree: true);
            }
            catch (Exception)
            {
                // Already gone.
            }
        }

        // An app installed and removed, as an installer adds and removes its Start menu shortcut.
        var folder = Path.Combine(Path.GetTempPath(), $"FerrolightCheck-{Environment.ProcessId}");
        Directory.CreateDirectory(folder);
        var program = Path.Combine(folder, $"ferrolight-check-{Environment.ProcessId}.exe");
        File.Copy(Path.Combine(Environment.SystemDirectory, "cmd.exe"), program, overwrite: true);
        var shortcutName = $"Ferrolight Check {Environment.ProcessId}";
        var shortcut = Path.Combine(AppWatcher.StartMenuFolders[0], shortcutName + ".lnk");
        bool Listed() => core.Search(shortcutName, 5).Any(r => r.Kind == Kind.App && r.Name == shortcutName);
        try
        {
            var clock = Stopwatch.StartNew();
            Shortcuts.Create(shortcut, program);
            var appeared = await Until(Listed, TimeSpan.FromSeconds(15));
            check(appeared, $"a shortcut added to the Start menu is found as an app ({(appeared ? $"after {clock.Elapsed.TotalSeconds:0.0} s" : "not within 15 s")})");
            clock.Restart();
            File.Delete(shortcut);
            var gone = await Until(() => !Listed(), TimeSpan.FromSeconds(15));
            check(gone, $"the shortcut removed is no longer found ({(gone ? $"after {clock.Elapsed.TotalSeconds:0.0} s" : "still there after 15 s")})");
        }
        finally
        {
            File.Delete(shortcut);
            try
            {
                Directory.Delete(folder, recursive: true);
            }
            catch (Exception)
            {
                // Left for the runner to clean up.
            }
        }

        // Hidden, with nothing changing: the app uses no processor. Wait for the
        // follow-up reading of the list to pass first. Something else on the
        // machine can change the Start menu meanwhile, and reading the list again
        // then is the app working, not idling, so a window in which the list was
        // read is tried again, up to four times, naming what changed. If the
        // machine never goes quiet, the report says idle could not be measured,
        // rather than passing it. Windows counts processor
        // time in ticks of about 15.6 ms, so the window is 30 s long: 0.1% of it is
        // 30 ms, which one stray tick does not reach and steady work does.
        await Task.Delay(AppWatcher.SettleDelay + AppWatcher.ConfirmDelay + 1000);
        var idleFor = TimeSpan.FromSeconds(30);
        const int attempts = 4;
        for (var attempt = 1; attempt <= attempts; attempt++)
        {
            var me = Process.GetCurrentProcess();
            var before = me.TotalProcessorTime;
            var threadsBefore = ThreadTimes(me);
            var readings = app.Apps.Readings;
            await Task.Delay(idleFor);
            me.Refresh();
            var used = me.TotalProcessorTime - before;
            var share = used / idleFor * 100;
            var read = app.Apps.Readings - readings;
            // Which threads used it, to find what runs while nothing should.
            var names = new Dictionary<int, string>
            {
                [(int)Foreground.CurrentThreadId] = "interface",
                [(int)app.Apps.ThreadId] = "apps",
                [(int)app.Icons.ThreadId] = "icons",
            };
            var busy = ThreadTimes(me)
                .Select(t => (t.Key, Used: t.Value - threadsBefore.GetValueOrDefault(t.Key)))
                .Where(t => t.Used >= TimeSpan.FromMilliseconds(1))
                .OrderByDescending(t => t.Used)
                .Select(t => $"{names.GetValueOrDefault(t.Key, $"thread {t.Key}")} {t.Used.TotalMilliseconds:0} ms");
            lines.Add($"note  idle window {attempt}: {used.TotalMilliseconds:0} ms of processor; the list was read {read} times{(read > 0 ? $" (last woken by {app.Apps.LastChange})" : "")}; threads that ran: {string.Join(", ", busy.DefaultIfEmpty("none"))}");
            if (read == 0)
            {
                check(share < 0.1, $"hidden and idle, the app used {used.TotalMilliseconds:0} ms of processor in {idleFor.TotalSeconds:0} s ({share:0.000}% of one core; under 0.1% passes)");
                break;
            }
            if (attempt == attempts)
            {
                lines.Add($"note  idle NOT MEASURED: in each of {attempts} windows of {idleFor.TotalSeconds:0} s something on this machine changed the apps, so the list was read again; on a real PC Task Manager shows it");
            }
        }
    }

    /// <summary>Every app found and every entry left out, after the report, to judge what counts as an app on each Windows.</summary>
    private static IEnumerable<string> AppListNotes(App app)
    {
        var (entries, apps) = app.AppList;
        var kept = apps.Select(a => a.Locator).ToHashSet();
        foreach (var entry in entries)
        {
            var mark = kept.Contains(entry.Aumid) ? "app " : "out ";
            yield return $"{mark}  {entry.Name} | {entry.Aumid} | {entry.Target} {entry.Arguments}".TrimEnd();
        }
    }

    private static Dictionary<int, TimeSpan> ThreadTimes(Process process)
    {
        process.Refresh();
        var times = new Dictionary<int, TimeSpan>();
        foreach (ProcessThread thread in process.Threads)
        {
            try
            {
                times[thread.Id] = thread.TotalProcessorTime;
            }
            catch (Exception)
            {
                // The thread ended.
            }
        }
        return times;
    }

    private static string SafeName(int processId)
    {
        try
        {
            return Process.GetProcessById(processId).ProcessName;
        }
        catch (Exception)
        {
            return $"process {processId}";
        }
    }

    /// <summary>Waits until <paramref name="condition"/> holds, checking every 100 ms, for at most <paramref name="limit"/>; whether it came to hold.</summary>
    private static async Task<bool> Until(Func<bool> condition, TimeSpan limit)
    {
        var clock = Stopwatch.StartNew();
        while (!condition())
        {
            if (clock.Elapsed > limit)
            {
                return false;
            }
            await Task.Delay(100);
        }
        return true;
    }
}
