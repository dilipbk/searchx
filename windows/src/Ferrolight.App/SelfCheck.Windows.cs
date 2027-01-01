using System.Diagnostics;
using Ferrolight.Boundary;
using Ferrolight.Shell;
using Ferrolight.Win32;

namespace Ferrolight.App;

/// <summary>The open windows (ADR 0022), listed, switched to, minimized and closed as a person does.</summary>
internal static partial class SelfCheck
{
    /// <summary>
    /// With two windows of Character Map open, Ctrl+Shift+K lists the windows: the one behind
    /// first and the one in front last, and pressed again hides the panel. Enter switches to the
    /// first. Ctrl+K minimizes it, which its row then says, and Enter brings it back. Ctrl+W
    /// closes the other with the panel staying. Ordinary search finds the one left by its title,
    /// and no longer once the setting is off.
    /// </summary>
    private static async Task CheckWindowsAsync(App app, CheckReport report)
    {
        const string Keys = "Ctrl+Shift+K", Title = "Character Map";
        if (app.Settings is not SettingsModel settings)
        {
            report.Fail("the settings could not be read, so the open windows could not be checked");
            return;
        }
        var (panel, model) = (app.Panel, app.Model);
        nint[] Maps() => AppWindows.All().Where(window => TopWindows.Title(window) == Title).ToArray();
        string Listed() => string.Join(", ", model.Results.Select(result => result.Name == Title ? $"{Title} ({result.WindowId}; {result.Note})" : "another"));
        var started = new List<Process>();
        try
        {
            for (var i = 1; i <= 2; i++)
            {
                started.Add(Process.Start("charmap.exe"));
                await Until(() => Maps().Length == i, TimeSpan.FromSeconds(10));
            }
            if (!report.Check(Maps().Length == 2, $"two windows of Character Map are open ({Maps().Length})"))
            {
                return;
            }
            var (behind, front) = (Maps()[1], Maps()[0]);
            settings.SetWindowsHotKey(Keys);
            report.Check(app.WindowsHotKeyStatus is { State: HotKeyState.Registered }, $"{Keys} is registered for them ({app.WindowsHotKeyStatus?.WindowsMenuText ?? "not registered"})");

            var clock = Stopwatch.StartNew();
            var found = AppWindows.Listed(_ => ("", ""));
            report.Note($"{found.Count} open windows were read in {clock.Elapsed.TotalMilliseconds:F1} ms");

            // Presses the hotkey with `window` in front; a window of the runner's own can come in front meanwhile (#121).
            async Task ListOverAsync(nint window)
            {
                for (var tries = 1; tries <= 3; tries++)
                {
                    if (panel.IsShown)
                    {
                        panel.HidePanel();
                    }
                    Keyboard.NudgePointer();
                    AppWindows.BringToFront(window);
                    await Until(() => AppWindows.Front == window, TimeSpan.FromSeconds(3));
                    await Task.Delay(Settle);
                    await PressWithControlAsync(Key.K, shift: true);
                    await Until(() => panel.IsShown && model.ShowsWindows, TimeSpan.FromSeconds(3));
                    await Task.Delay(Settle);
                    if (panel.IsShown && panel.ShownOver == window)
                    {
                        return;
                    }
                    report.Note($"the panel was not shown over the window meant ({tries})");
                }
            }

            await ListOverAsync(front);
            report.Check(panel.IsShown && model.Results is [{ Name: Title } first, ..] && first.WindowId == (ulong)behind && model.Results[^1].WindowId == (ulong)front && model.SelectedIndex == 0,
                $"its hotkey lists the window behind first, selected, and the one in front last ({Listed()})");
            report.Check(model.Selected is { } map && ResultText.Subtitle(map) == "Open window" && map.Locator.Length > 0, $"titled as its app, its row says what it is instead of the name twice, and has the app's icon ({model.Selected?.Note}, {model.Selected?.Locator})");
            await PressWithControlAsync(Key.K, shift: true);
            report.Check(await Until(() => !panel.IsShown, TimeSpan.FromSeconds(3)), "pressed again, it hides the panel");

            await ListOverAsync(front);
            Keyboard.Press(Key.Enter);
            report.Check(await Until(() => AppWindows.Front == behind && !panel.IsShown, TimeSpan.FromSeconds(5)), "Enter switches to the window selected");

            // The one just switched to is in front now, so the other is first: it is minimized, then brought back.
            await ListOverAsync(behind);
            await PressWithControlAsync(Key.K);
            await Until(() => model.ActionList is not null, TimeSpan.FromSeconds(3));
            Keyboard.Press(Key.DownArrow);
            Keyboard.Press(Key.DownArrow);
            await Task.Delay(Settle);
            Keyboard.Press(Key.Enter);
            report.Check(await Until(() => AppWindows.IsMinimised(front) && model.Selected?.Note == "Open window · Minimized", TimeSpan.FromSeconds(3)) && panel.IsShown,
                $"Minimize window minimizes it, its row says so, and the panel stays ({Listed()})");
            await KeepInFrontAsync(app);
            Keyboard.Press(Key.Enter);
            report.Check(await Until(() => AppWindows.Front == front && !AppWindows.IsMinimised(front), TimeSpan.FromSeconds(5)), "Enter brings it back from the taskbar");

            await ListOverAsync(front);
            await PressWithControlAsync(Key.W);
            report.Check(await Until(() => model.Results.All(result => result.WindowId != (ulong)behind), TimeSpan.FromSeconds(3)) && !AppWindows.IsOpen(behind) && panel.IsShown && model.SelectedIndex == 0,
                $"Ctrl+W closes the window selected, its row goes, and the panel stays ({Listed()})");

            // Minimized, as ordinary search leaves the one in front out.
            panel.HidePanel();
            AppWindows.Minimise(front);
            await Until(() => AppWindows.IsMinimised(front), TimeSpan.FromSeconds(3));
            await TypeQueryAsync(app, "character m");
            report.Check(model.Results.Any(result => result.Kind == Kind.Window && result.WindowId == (ulong)front), $"ordinary search finds it by its title ({Listed()})");
            settings.SetShowWindowsInSearch(false);
            await TypeQueryAsync(app, "character ma");
            report.Check(model.Results.Count > 0 && model.Results.All(result => result.Kind != Kind.Window), $"and not once the setting is off ({Listed()})");
        }
        finally
        {
            settings.SetWindowsHotKey("");
            settings.SetShowWindowsInSearch(true);
            if (panel.IsShown)
            {
                panel.HidePanel();
            }
            foreach (var process in started)
            {
                if (!process.HasExited)
                {
                    process.Kill();
                }
                process.Dispose();
            }
        }
        report.Check(HotKey.IsFree(app.MessageHandle, Keys), "removed, its keys are let go");
    }
}
