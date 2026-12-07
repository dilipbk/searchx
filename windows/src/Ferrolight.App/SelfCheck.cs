using System.Diagnostics;
using Ferrolight.Boundary;
using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Input;
using CoreLibrary = Ferrolight.Boundary.Core;

namespace Ferrolight.App;

/// <summary>
/// <c>Ferrolight.exe --self-check report.txt</c>: starts as normal, then checks
/// what can be checked without a person, pressing keys as a person does — the
/// core, the panel's window, the notification-area icon, the Settings pages,
/// Alt+Space, typing, the arrows and Esc, starting a second copy, and that no
/// network connection was open whenever it looked — and exits 0 when all pass.
/// </summary>
internal static class SelfCheck
{
    /// <summary>How long Windows is given to deliver keys and redraw the panel before it is looked at.</summary>
    private static readonly TimeSpan Settle = TimeSpan.FromMilliseconds(500);

    public static async Task RunAsync(App app, CheckReport report)
    {
        // Each time it looks, the network connections the app holds; none are allowed (ADR 0006).
        var looks = new List<(string When, int Connections)>();
        void LookAtNetwork(string when) => looks.Add((when, NetworkConnections.CountFor(Environment.ProcessId)));

        try
        {
            var panel = app.Panel;
            var model = app.Model;
            // Nothing else on the runner may take the panel away mid-check.
            panel.HidesWhenDeactivated = false;
            var presenter = (OverlappedPresenter)panel.AppWindow.Presenter;
            LookAtNetwork("after starting");
            // Each time the panel's window is activated or deactivated, for the report.
            var activations = new List<string>();
            panel.Activated += (_, args) => activations.Add(args.WindowActivationState == WindowActivationState.Deactivated ? "deactivated" : "activated");

            report.Check(CoreLibrary.AbiVersion == CoreLibrary.ExpectedAbiVersion, $"the core speaks boundary version {CoreLibrary.AbiVersion}");
            report.Check(!panel.IsShown, "the panel starts hidden");
            report.Check(!panel.AppWindow.IsShownInSwitchers, "the panel is left out of the taskbar and Alt+Tab");
            report.Check(WindowStyle.IsToolWindow(panel.Handle), "the panel is a tool window");
            report.Check(presenter.IsAlwaysOnTop, "the panel stays on top");
            report.Check(!presenter.HasTitleBar && !presenter.IsResizable, "the panel has no title bar and keeps its size");
            report.Check(app.Tray.IsAdded, "the notification-area icon was added");
            report.Check(SettingsPages.Items.Count > 0, $"{SettingsPages.Items.Count} Settings pages were handed to the core");

            var found = app.Core.Search("bluetooth", 5);
            report.Check(found.Count > 0 && found[0] is { Name: "Bluetooth & devices", Locator: "ms-settings:bluetooth", Kind: Kind.Settings },
                $"\"bluetooth\" puts Bluetooth & devices first ({(found.Count > 0 ? found[0].Name : "nothing")})");
            report.Note($"hotkey: {app.HotKeyStatus.MenuText}");
            report.Note($"text size: {panel.TextScale:0.##}×");
            // What had the keys before the panel was asked for, in case it keeps them.
            NoteKeyboard(report, panel, "before Alt+Space");

            if (app.HotKeyStatus.State == HotKeyState.Registered)
            {
                // As a person presses it: Alt is let go only after the panel is up, so the panel sees Alt released.
                Keyboard.Hold(Key.Alt);
                Keyboard.Press(Key.Space);
                await Task.Delay(Settle);
                NoteField(report, panel, "with Alt still down");
                Keyboard.Release(Key.Alt);
                await Task.Delay(Settle);
                report.Check(panel.IsShown, "Alt+Space shows the panel");
            }
            else
            {
                report.Note("Alt+Space is not this app's here, so the panel is shown as the hotkey would show it");
                panel.ShowPanel();
                await Task.Delay(Settle);
                report.Check(panel.IsShown, "the panel shows");
            }
            report.Check(WindowStyle.IsInFront(panel.Handle), "the panel is in front, so what is typed goes to it");
            report.Note($"the panel's window was {(activations.Count > 0 ? string.Join(", then ", activations) : "never activated")}");
            if (!report.Check(panel.SearchFieldHasKeyboard, "the search field has the keyboard, so what is typed goes into it"))
            {
                NoteField(report, panel, "after Alt was let go");
                // Only to say why, for the next change: the field is asked for the keyboard once more.
                var taken = panel.FocusSearchField();
                await Task.Delay(Settle);
                report.Note($"asked once more, the field {(taken ? "took" : "refused")} the keyboard, and has it now: {(panel.SearchFieldHasKeyboard ? "yes" : "no")}");
            }
            NoteKeyboard(report, panel, "before typing");
            LookAtNetwork("with the panel shown");

            var (workArea, scale) = Monitors.UnderPointer();
            CheckPlace(report, panel, PanelLayout.Place(workArea, scale, model.Results.Count, panel.TextScale),
                "centred a fifth of the way down the pointer's monitor");

            Keyboard.Type("bluetooth");
            await Task.Delay(Settle);
            if (!report.Check(model.Query == "bluetooth", $"what is typed goes into the search field (\"{model.Query}\")"))
            {
                NoteKeyboard(report, panel, "after typing");
            }
            report.Check(model.Selected is { Name: "Bluetooth & devices" },
                $"the first row, selected, is Bluetooth & devices ({model.Selected?.Name ?? "nothing"})");
            CheckPlace(report, panel, PanelLayout.Place(workArea, scale, model.Results.Count, panel.TextScale),
                $"grown downwards to its {Math.Min(model.Results.Count, PanelLayout.VisibleRows)} rows");
            LookAtNetwork("after typing");

            Keyboard.Press(Key.DownArrow);
            await Task.Delay(Settle);
            var next = Math.Min(1, model.Results.Count - 1);
            report.Check(model.SelectedIndex == next, $"the down arrow selects row {next + 1} (row {(model.SelectedIndex ?? -1) + 1} is selected)");

            Keyboard.Press(Key.Escape);
            await Task.Delay(Settle);
            report.Check(!panel.IsShown, "Esc hides the panel");

            await CheckSecondCopyAsync(report, panel);
            LookAtNetwork("at the end");

            var open = looks.Where(look => look.Connections > 0).ToList();
            report.Check(open.Count == 0, open.Count == 0
                ? $"no network connection was open at any of its {looks.Count} looks ({string.Join(", ", looks.Select(look => look.When))})"
                : $"network connections were open {string.Join(", ", open.Select(look => $"{look.When} ({look.Connections})"))}");
        }
        catch (Exception exception)
        {
            report.Fail($"the self-check stopped: {exception}");
        }

        report.WriteAndExit();
    }

    /// <summary>Notes, <paramref name="when"/>, whether the search field is loaded and has the keyboard.</summary>
    private static void NoteField(CheckReport report, PanelWindow panel, string when) =>
        report.Note($"search field {when}: loaded: {(panel.SearchFieldIsLoaded ? "yes" : "no")}; has the keyboard: {(panel.SearchFieldHasKeyboard ? "yes" : "no")}");

    /// <summary>Notes where the keys go <paramref name="when"/>, so a check that what is typed arrives says why when it fails.</summary>
    private static void NoteKeyboard(CheckReport report, PanelWindow panel, string when) =>
        report.Note($"keys {when}: {KeyboardFocus.Describe(panel.Handle)}; search field has the keyboard: {(panel.SearchFieldHasKeyboard ? "yes" : "no")}; access keys shown: {(AccessKeyManager.IsDisplayModeEnabled ? "yes" : "no")}");

    /// <summary>Checks the panel, as seen, is exactly at <paramref name="expected"/>.</summary>
    private static void CheckPlace(CheckReport report, PanelWindow panel, PixelRect expected, string how)
    {
        var shown = panel.ClientArea;
        report.Check(shown == expected,
            $"the panel is {expected.Width}×{expected.Height}, {how} (at {shown.X},{shown.Y} {shown.Width}×{shown.Height}; expected {expected.X},{expected.Y} {expected.Width}×{expected.Height})");
    }

    /// <summary>Starts Ferrolight again, as a person might from the Start menu: it should end at once and have this one show its panel.</summary>
    private static async Task CheckSecondCopyAsync(CheckReport report, PanelWindow panel)
    {
        using var second = Process.Start(Environment.ProcessPath!)!;
        using var waited = new CancellationTokenSource(TimeSpan.FromSeconds(30));
        try
        {
            await second.WaitForExitAsync(waited.Token);
        }
        catch (OperationCanceledException)
        {
            second.Kill();
            report.Fail("a second Ferrolight, started while this one runs, did not end within 30 seconds");
            return;
        }
        report.Check(second.ExitCode == 0, $"a second Ferrolight, started while this one runs, ends (exit code {second.ExitCode})");
        await Task.Delay(Settle);
        report.Check(panel.IsShown, "and this one shows its panel instead");
        panel.HidePanel();
    }
}
