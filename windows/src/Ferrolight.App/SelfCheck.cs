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
/// and that no network connection was opened — writes a line for each check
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

            var connections = NetworkConnections.CountFor(Environment.ProcessId);
            Check(connections == 0, $"the app opened no network connections ({connections})");
        }
        catch (Exception exception)
        {
            lines.Add($"FAIL  the self-check stopped: {exception}");
            passed = false;
        }

        lines.Add(passed ? "All checks passed." : "Some checks failed.");
        File.WriteAllLines(reportPath, lines);
        Environment.Exit(passed ? 0 : 1);
    }
}
