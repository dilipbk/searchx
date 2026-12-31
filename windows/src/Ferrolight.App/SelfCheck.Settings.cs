using Ferrolight.Boundary;
using Ferrolight.Shell;
using Ferrolight.Win32;
using Microsoft.UI.Xaml;
using CoreLibrary = Ferrolight.Boundary.Core;

namespace Ferrolight.App;

/// <summary>
/// The settings window, first-run setup and "Check for updates" (#57), checked as
/// a person meets them: setup at the first launch, with Alt+Space held by another
/// app; the hotkey recorded from keys pressed in the settings window; the theme;
/// start at login, written under a Run key of the self-check's own; a mistake in
/// settings.toml and resetting it; and, last, one real request to GitHub.
/// </summary>
internal static partial class SelfCheck
{
    /// <summary>
    /// First-run setup, shown at launch over the self-check's new data folder.
    /// Another window takes Alt+Space, as Copilot or PowerToys Run would, and the
    /// hotkey is registered again: the hotkey page, after the welcome, says Alt+Space is
    /// used by another app and Win+Alt+Space is chosen instead, which Enter takes. Every
    /// page is answered from the keyboard alone (#157), Enter moves on, and
    /// Done finishes setup; then Alt+Space is let go and made the hotkey again for
    /// the checks after.
    /// </summary>
    private static async Task CheckSetupAsync(App app, CheckReport report)
    {
        var core = app.Core;
        report.Check(core.SetupDue, "with a new data folder, setup is due");
        if (!report.Check(app.Setup is not null && app.SetupWindowShown is not null, "first-run setup shows at launch") || app.Settings is not SettingsModel settings)
        {
            return;
        }
        var setup = app.Setup!;
        // Another holder of the keys, as Copilot or PowerToys Run would be: this thread with no window, as Windows allows, since the app has its one message window.
        const nint holder = 0;
        try
        {
            var held = HotKey.Register(holder, HotKeyStatus.DefaultKeys);
            if (!report.Check(held.State == HotKeyState.Registered || app.HotKeyStatus.State == HotKeyState.Registered,
                "another window can hold Alt+Space while the app lets it go"))
            {
                return;
            }
            if (held.State != HotKeyState.Registered)
            {
                // The app has it: let go, so the other window takes it, and the app asks again, as at a launch where it was taken.
                HotKey.Unregister(app.MessageHandle);
                held = HotKey.Register(holder, HotKeyStatus.DefaultKeys);
                report.Check(held.State == HotKeyState.Registered, $"another window takes Alt+Space ({held.MenuText})");
            }
            app.RegisterHotKey();
            await Task.Delay(Settle);
            report.Check(HotKeyKeys.Same(setup.HotKey, "Win+Alt+Space") && app.HotKeyStatus is { State: HotKeyState.Registered } registered && HotKeyKeys.Same(registered.Keys, "Win+Alt+Space"),
                $"with Alt+Space held by another app, setup chooses Win+Alt+Space, and it is registered ({setup.HotKey}; {app.HotKeyStatus.MenuText})");
            report.Check(setup.HotKeyProblem?.Contains("Alt+Space is used by another app", StringComparison.Ordinal) == true,
                $"the hotkey page says Alt+Space is used by another app ({setup.HotKeyProblem ?? "nothing"})");

            var window = app.SetupWindowShown!;
            report.Check(setup.Page == SetupPage.Welcome && window.KeyboardDescribed.StartsWith("Button \"Continue\"", StringComparison.Ordinal),
                $"setup opens with its welcome page, Continue with the keyboard ({setup.Page}; {window.KeyboardDescribed})");
            await PressEnterAsync(window, report);
            await Until(() => setup.Page == SetupPage.Hotkey, TimeSpan.FromSeconds(3));
            report.Check(setup.Page == SetupPage.Hotkey && window.WordsShown.Contains(setup.HotKeyProblem ?? ""),
                $"Enter continues to the hotkey page, which says so ({setup.Page})");
            await PressEnterAsync(window, report);
            await Until(() => setup.Page == SetupPage.Files, TimeSpan.FromSeconds(3));
            if (!report.Check(setup.Page == SetupPage.Files, $"Enter continues to the files page ({setup.Page})"))
            {
                return;
            }
            report.Check(window.WordsShown.Contains(setup.FilesLine) && setup.FilesLine.Contains(app.IndexedFolder ?? "~", StringComparison.OrdinalIgnoreCase),
                $"the files page names the folder indexed ({setup.FilesLine})");
            await PressEnterAsync(window, report);
            await Until(() => setup.Page == SetupPage.Clipboard, TimeSpan.FromSeconds(3));
            report.Check(setup.Page == SetupPage.Clipboard && !setup.CanContinue, "the clipboard page waits for an answer");
            await Task.Delay(Settle);
            report.Note($"on the clipboard page, before an answer, the keyboard is with {window.KeyboardDescribed}");
            // Where the keyboard is as soon as the answer is drawn: never with Back, however slow the computer.
            var asDrawn = new List<string>();
            void LookAsDrawn() => asDrawn.Add(window.KeyboardDescribed);
            settings.Changed += LookAsDrawn;
            Keyboard.Press(Key.Space);
            await Task.Delay(Settle);
            settings.Changed -= LookAsDrawn;
            report.Check(asDrawn.Count > 0 && asDrawn.All(with => with.Contains("\"Keep clipboard history\"", StringComparison.Ordinal)),
                $"the keyboard is with the choice as soon as the answer is drawn ({string.Join("; ", asDrawn)})");
            report.Check(settings.Settings.KeepClipboardHistory == true && window.KeyboardDescribed.Contains("\"Keep clipboard history\"", StringComparison.Ordinal),
                $"Space keeps a history, and the keyboard stays on the choice ({window.KeyboardDescribed})");
            // In the list of how long to keep it, Enter takes the item, not Continue.
            var kept = settings.Settings.ClipboardKeepDays;
            Keyboard.Press(Key.Tab);
            await Task.Delay(Settle);
            var list = window.KeyboardDescribed;
            foreach (var key in new[] { Key.Space, Key.DownArrow, Key.Enter })
            {
                Keyboard.Press(key);
                await Task.Delay(Settle);
            }
            report.Check(setup.Page == SetupPage.Clipboard && settings.Settings.ClipboardKeepDays != kept,
                $"Tab, Space, the arrow and Enter choose how long it is kept, on the same page ({setup.Page}; {kept} days, then {settings.Settings.ClipboardKeepDays}; from {list} to {window.KeyboardDescribed})");
            // Pressed as the page is drawn anew, before its new choices have loaded, as on a slow computer.
            settings.SetClipboardKeepDays(kept);
            Keyboard.Hold(Key.Shift);
            Keyboard.Press(Key.Tab);
            Keyboard.Release(Key.Shift);
            await Task.Delay(Settle);
            report.Check(window.KeyboardDescribed.Contains("\"Keep clipboard history\"", StringComparison.Ordinal), $"Shift+Tab goes back to the choice made ({window.KeyboardDescribed})");
            Keyboard.Press(Key.DownArrow);
            await Task.Delay(Settle);
            report.Check(settings.Settings.KeepClipboardHistory == false, $"the arrow chooses to keep none ({window.KeyboardDescribed})");
            var keyboard = window.KeyboardDescribed;
            await PressEnterAsync(window, report);
            await Until(() => setup.Page == SetupPage.StartAtLogin, TimeSpan.FromSeconds(3));
            report.Check(setup.Page == SetupPage.StartAtLogin, $"answered, Enter continues to start at login ({setup.Page}; the keyboard was with {keyboard})");
            await Task.Delay(Settle);
            Keyboard.Press(Key.Tab);
            await Task.Delay(Settle);
            report.Check(window.KeyboardDescribed.Contains("\"Only when I open it\"", StringComparison.Ordinal), $"Tab goes to the choice made ({window.KeyboardDescribed})");
            Keyboard.Press(Key.UpArrow);
            await Task.Delay(Settle);
            report.Check(settings.Settings.StartAtLogin, $"Tab and the arrow choose to start at login ({window.KeyboardDescribed})");
            var command = RunAtLogin.Read(app.RunKey);
            report.Check(command == StartAtLogin.Command(App.ExePath),
                $"start at login writes the Run value, under the self-check's own key, naming this program ({command ?? "nothing"})");
            await PressEnterAsync(window, report);
            await Until(() => setup.Page == SetupPage.Done, TimeSpan.FromSeconds(3));
            report.Check(setup.IsFinished && !core.SetupDue, "reaching the last page records setup as finished");
            report.Check(window.WordsShown.Contains(setup.TryItText) && HotKeyKeys.Same(setup.HotKey, "Win+Alt+Space"),
                $"the last page says \"{setup.TryItText}\"");
            await PressEnterAsync(window, report);
            await Until(() => app.SetupWindowShown is null, TimeSpan.FromSeconds(3));
            report.Check(app.SetupWindowShown is null, "Done closes setup");
            var file = core.SettingsPath is string path ? File.ReadAllText(path) : "";
            report.Check(file.Contains("keep_history = false", StringComparison.Ordinal) && file.Contains("start_at_login = true", StringComparison.Ordinal),
                "settings.toml keeps setup's answers");
        }
        finally
        {
            HotKey.Unregister(holder);
            app.Setup?.Settings.CancelRecordingHotKey();
            app.SetupWindowShown?.Close();
            settings.SetHotKey(HotKeyStatus.DefaultKeys);
            await Task.Delay(Settle);
            report.Check(app.HotKeyStatus is { State: HotKeyState.Registered } status && HotKeyKeys.Same(status.Keys, HotKeyStatus.DefaultKeys),
                $"let go by the other app, Alt+Space is the hotkey again ({app.HotKeyStatus.MenuText})");
        }
    }

    private static void PressCtrlShiftK()
    {
        Keyboard.Hold(Key.Control);
        Keyboard.Hold(Key.Shift);
        Keyboard.Press(Key.K);
        Keyboard.Release(Key.Shift);
        Keyboard.Release(Key.Control);
    }

    /// <summary>Presses Enter in setup, as a person would with it in front, noting when Windows kept another window in front.</summary>
    private static async Task PressEnterAsync(SetupWindow window, CheckReport report)
    {
        var handle = Ui.Handle(window);
        WindowStyle.BringToFront(handle);
        await Task.Delay(Settle);
        if (!WindowStyle.IsInFront(handle))
        {
            report.Note($"setup was not in front for Enter; the keyboard was with {window.KeyboardDescribed}");
        }
        Keyboard.Press(Key.Enter);
    }

    /// <summary>
    /// The settings window: a hotkey recorded from Ctrl, Shift and K pressed in it,
    /// which the menu then names; Light and Dark drawn on the panel; and start at
    /// login written and taken away again.
    /// </summary>
    private static async Task CheckSettingsAsync(App app, CheckReport report)
    {
        if (app.Settings is not SettingsModel settings)
        {
            report.Fail("the settings could not be read, so the settings window could not be checked");
            return;
        }
        app.ShowSettings();
        await Task.Delay(Settle);
        if (!report.Check(app.SettingsWindowShown is not null, "\"Settings…\" shows the settings window"))
        {
            return;
        }
        var window = app.SettingsWindowShown!;
        try
        {
            report.Check(window.HotKeyButtonText == HotKeyStatus.DefaultKeys && window.BannerTitle.Length == 0,
                $"the window shows the hotkey, and no banner ({window.HotKeyButtonText}; {(window.BannerTitle.Length == 0 ? "no banner" : window.BannerTitle)})");

            settings.StartRecordingHotKey();
            WindowStyle.BringToFront(Ui.Handle(window));
            await Task.Delay(Settle);
            report.Check(window.HotKeyButtonText == "Type the new hotkey…", "recording, the hotkey's button asks for the new keys");
            PressCtrlShiftK();
            await Until(() => !settings.IsRecordingHotKey, TimeSpan.FromSeconds(3));
            await Task.Delay(Settle);
            report.Check(HotKeyKeys.Same(settings.Settings.Hotkey, "Ctrl+Shift+K") && app.HotKeyStatus is { State: HotKeyState.Registered } recorded && HotKeyKeys.Same(recorded.Keys, "Ctrl+Shift+K"),
                $"Ctrl+Shift+K pressed in the window is the new hotkey, registered ({settings.Settings.Hotkey}; {app.HotKeyStatus.MenuText})");
            report.Check(app.HotKeyStatus.MenuText == $"Hotkey: {settings.Settings.Hotkey}", $"the menu names it (\"{app.HotKeyStatus.MenuText}\")");
            settings.SetHotKey(HotKeyStatus.DefaultKeys);
            await Task.Delay(Settle);
            report.Check(app.HotKeyStatus is { State: HotKeyState.Registered } back && HotKeyKeys.Same(back.Keys, HotKeyStatus.DefaultKeys),
                $"Alt+Space is the hotkey again ({app.HotKeyStatus.MenuText})");

            settings.StartRecordingHotKey(SettingKeys.ClipboardHotkey);
            WindowStyle.BringToFront(Ui.Handle(window));
            await Task.Delay(Settle);
            PressCtrlShiftK();
            await Until(() => !settings.IsRecordingHotKey, TimeSpan.FromSeconds(3));
            await Task.Delay(Settle);
            report.Check(app.ClipboardHotKeyStatus is { State: HotKeyState.Registered } clipboard && HotKeyKeys.Same(clipboard.Keys, "Ctrl+Shift+K"),
                $"Ctrl+Shift+K pressed in the window is the clipboard history's hotkey, registered ({app.ClipboardHotKeyStatus?.ClipboardMenuText ?? "none"})");
            PressCtrlShiftK();
            await Task.Delay(Settle);
            report.Check(app.Panel.IsShown && app.Panel.ChipText == "Clipboard history",
                $"pressed, it shows the panel in the clipboard history (shown: {(app.Panel.IsShown ? "yes" : "no")}; in \"{app.Panel.ChipText}\")");
            PressCtrlShiftK();
            await Task.Delay(Settle);
            report.Check(!app.Panel.IsShown, "pressed again, it hides the panel");
            settings.SetClipboardHotKey("");
            await Task.Delay(Settle);
            report.Check(app.ClipboardHotKeyStatus is null && HotKey.IsFree(app.MessageHandle, "Ctrl+Shift+K"), "removed, its keys are let go");

            foreach (var (theme, drawn) in new[] { ("dark", ElementTheme.Dark), ("light", ElementTheme.Light) })
            {
                settings.SetTheme(theme);
                await Task.Delay(Settle);
                report.Check(app.Panel.DrawnTheme == drawn, $"the theme {theme} is drawn on the panel ({app.Panel.DrawnTheme})");
            }
            settings.SetTheme("system");

            // A list's own arrows, closed and then open, as its items are made again on each change.
            var kept = settings.Settings.ClipboardKeepDays;
            uint once = 0, twice = 0;
            for (var tries = 1; tries <= 3; tries++)
            {
                settings.SetClipboardKeepDays(kept);
                WindowStyle.BringToFront(Ui.Handle(window));
                window.FocusKeepDays();
                await Task.Delay(Settle);
                Keyboard.Press(Key.UpArrow);
                await Task.Delay(Settle);
                once = settings.Settings.ClipboardKeepDays;
                foreach (var key in new[] { Key.Space, Key.UpArrow, Key.Enter })
                {
                    Keyboard.Press(key);
                    await Task.Delay(Settle);
                }
                await Until(() => settings.Settings.ClipboardKeepDays != once, TimeSpan.FromSeconds(3));
                twice = settings.Settings.ClipboardKeepDays;
                if (WindowStyle.IsInFront(Ui.Handle(window)))
                {
                    break;
                }
                // On the ARM64 runner a console's notice about WSL came in front between two of the keys, and took the rest (#121).
                report.Note($"the settings window was not in front for the keys ({TopWindows.Title(ForegroundApp.Window)} was), so they are pressed again ({tries} of 3)");
            }
            report.Check(once < kept && twice < once, $"the arrows choose how long the clipboard history is kept, in the list closed and open ({kept} days, then {once}, then {twice})");

            settings.SetStartAtLogin(true);
            report.Check(RunAtLogin.Read(app.RunKey) == StartAtLogin.Command(App.ExePath), "start at login ticked writes the Run value");
            settings.SetStartAtLogin(false);
            report.Check(RunAtLogin.Read(app.RunKey) is null, "start at login unticked takes the Run value away");
        }
        finally
        {
            settings.CancelRecordingHotKey();
        }
    }

    /// <summary>
    /// Quicklinks (ADR 0019), from the keyboard alone: one whose scheme no app opens
    /// is typed into the settings window and saved with Enter; chosen, it says so on
    /// its row, and Windows shows nothing of its own; "Edit in Settings" shows it in
    /// the settings window, where Esc leaves it as it is, and Remove takes it away.
    /// </summary>
    private static async Task CheckQuicklinksAsync(App app, CheckReport report)
    {
        if (app.Settings is not SettingsModel settings)
        {
            report.Fail("the settings could not be read, so Quicklinks could not be checked");
            return;
        }
        var (panel, model) = (app.Panel, app.Model);
        const string Address = "ferrolight-no-app-opens-this://find?q={query}";
        var before = settings.Settings.Quicklinks;
        app.ShowSettings();
        var window = app.SettingsWindowShown!;
        try
        {
            WindowStyle.BringToFront(Ui.Handle(window));
            await Task.Delay(Settle);
            settings.AddQuicklink();
            await Until(() => window.KeyboardIn == "Name", TimeSpan.FromSeconds(3));
            report.Check(window.KeyboardIn == "Name", $"adding a Quicklink gives its first field the keyboard ({window.KeyboardIn})");
            Keyboard.Type("Nowhere");
            Keyboard.Press(Key.Tab);
            Keyboard.Type("nw");
            Keyboard.Press(Key.Tab);
            Keyboard.Type(Address);
            await Until(() => window.QuicklinkTyped?.Address == Address, TimeSpan.FromSeconds(5));
            var typed = window.QuicklinkTyped;
            Keyboard.Press(Key.Enter);
            await Until(() => settings.QuicklinkEdit is null, TimeSpan.FromSeconds(3));
            await Task.Delay(Settle);
            report.Check(settings.Settings.Quicklinks.LastOrDefault() == new Quicklink("Nowhere", "nw", Address),
                $"typed with Tab between its fields, Enter saves it ({typed}; {settings.Notice?.Text ?? "nothing refused"})");
            report.Check(window.KeyboardIn == "Edit Nowhere", $"saved, its row has the keyboard ({window.KeyboardIn})");

            await TypeQueryAsync(app, "nw anything");
            Keyboard.Press(Key.Enter);
            await Until(() => model.Failure is not null, TimeSpan.FromSeconds(3));
            await Task.Delay(Settle);
            report.Check(panel.IsShown && model.Failure == new ActionFailure("Couldn't open Nowhere", "No app on this PC opens ferrolight-no-app-opens-this: addresses"),
                $"Enter on an address no app opens says so on its row, and the panel stays ({model.Failure?.ToString() ?? "no failure"}; shown: {(panel.IsShown ? "yes" : "no")})");
            report.Check(WindowStyle.IsInFront(panel.Handle), "Windows shows no window of its own about it");

            await TypeQueryAsync(app, "nw anything");
            await PressWithControlAsync(Key.K);
            var edit = model.ActionList?.Actions.ToList().IndexOf(ResultAction.EditInSettings) ?? -1;
            for (var i = 0; i < edit; i++)
            {
                Keyboard.Press(Key.DownArrow);
            }
            await Task.Delay(Settle);
            Keyboard.Press(Key.Enter);
            await Until(() => window.KeyboardIn == "Name", TimeSpan.FromSeconds(3));
            await Task.Delay(Settle);
            report.Check(!panel.IsShown && WindowStyle.IsInFront(Ui.Handle(window)) && window.QuicklinkTyped == new Quicklink("Nowhere", "nw", Address) && window.KeyboardIn == "Name",
                $"Edit in Settings shows it in the settings window, in front, ready to change ({window.QuicklinkTyped?.ToString() ?? "no fields"}; the keyboard is in {window.KeyboardIn})");
            Keyboard.Press(Key.Escape);
            await Until(() => settings.QuicklinkEdit is null, TimeSpan.FromSeconds(3));
            await Task.Delay(Settle);
            report.Check(settings.QuicklinkEdit is null && window.KeyboardIn == "Edit Nowhere", $"Esc leaves it as it is, and its row has the keyboard ({window.KeyboardIn})");
            Keyboard.Press(Key.Tab);
            Keyboard.Press(Key.Space);
            await Until(() => settings.Settings.Quicklinks.Count == before.Count, TimeSpan.FromSeconds(3));
            await Task.Delay(Settle);
            report.Check(settings.Settings.Quicklinks.SequenceEqual(before) && window.KeyboardIn == "Add quicklink…",
                $"Tab and Space on Remove take it away ({settings.Settings.Quicklinks.Count} left; the keyboard is in {window.KeyboardIn})");
        }
        finally
        {
            settings.CancelQuicklink();
            if (settings.Settings.Quicklinks.Any(link => link.Address == Address))
            {
                settings.RemoveQuicklink(Address);
            }
            window.Close();
            if (panel.IsShown)
            {
                panel.HidePanel();
            }
        }
    }

    /// <summary>
    /// A mistake made in settings.toml, as in Notepad, is shown in the settings
    /// window's banner once the file is read again; resetting replaces the file
    /// with the defaults and keeps the old one as settings.toml.old.
    /// </summary>
    private static async Task CheckSettingsFileAsync(App app, CheckReport report)
    {
        if (app.Settings is not SettingsModel settings || app.Core.SettingsPath is not string path)
        {
            report.Fail("the settings could not be read, so a mistake in settings.toml could not be checked");
            return;
        }
        app.ShowSettings();
        var window = app.SettingsWindowShown;
        try
        {
            var text = File.ReadAllText(path);
            File.WriteAllText(path, text.Replace("search_engine = ", "search_engine = 7 #", StringComparison.Ordinal));
            var shown = await Until(() => window?.BannerTitle.Contains("settings.toml could not be used", StringComparison.Ordinal) == true, TimeSpan.FromSeconds(10));
            report.Check(shown, $"a mistake made in settings.toml is shown in the window's banner once it is read again ({window?.BannerTitle ?? "no window"})");
            settings.Reset();
            await Task.Delay(Settle);
            report.Check(File.Exists(path + ".old") && File.ReadAllText(path + ".old").Contains("search_engine = 7", StringComparison.Ordinal),
                "resetting keeps the old settings as settings.toml.old");
            report.Check(window?.BannerTitle.Length == 0 && settings.Settings.Problems.Count == 0, "reset, the settings have no problem");
        }
        finally
        {
            window?.Close();
        }
    }

    /// <summary>
    /// "Check for updates" (ADR 0006): one real request to GitHub, made last, after
    /// the looks for open connections. Any answer the core reads counts; one it
    /// cannot read, or none, fails, saying why.
    /// </summary>
    private static async Task CheckUpdatesAsync(App app, CheckReport report)
    {
        app.CheckForUpdates();
        var answered = await Until(() => app.LastUpdateOutcome is not null, TimeSpan.FromSeconds(45));
        var outcome = app.LastUpdateOutcome;
        var screen = app.UpdateWindowShown?.Screen;
        report.Check(answered && outcome?.Kind is ReleaseOutcomeKind.UpToDate or ReleaseOutcomeKind.Newer or ReleaseOutcomeKind.NoReleaseYet or ReleaseOutcomeKind.RateLimited,
            answered
                ? $"\"Check for updates\" asked GitHub, and the core read its answer: {outcome!.Kind}{(outcome.Version is { Length: > 0 } version ? $" {version}" : "")}, shown as \"{screen?.Title}\"{(outcome.Reason is { Length: > 0 } reason ? $" ({reason})" : "")}"
                : "\"Check for updates\" had no answer from GitHub within 45 s");
        app.UpdateWindowShown?.Close();
    }
}
