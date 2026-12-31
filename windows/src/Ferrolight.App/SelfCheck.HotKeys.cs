using Ferrolight.Boundary;
using Ferrolight.Shell;
using Ferrolight.Win32;

namespace Ferrolight.App;

/// <summary>The hotkey of an Item (ADR 0020), given and pressed as a person does.</summary>
internal static partial class SelfCheck
{
    /// <summary>
    /// Calculator, an ordinary app on the x64 runner and a Store app on the ARM64 one,
    /// is given a Keyword and Ctrl+Shift+K from the panel's list of actions, with the
    /// keyboard alone. The Keyword finds it first. Its hotkey opens it, minimises it in
    /// front, brings it back, and brings it out from behind another window. Taken away
    /// in the settings window, its keys are let go.
    /// </summary>
    private static async Task CheckItemHotKeysAsync(App app, CheckReport report)
    {
        const string Keys = "Ctrl+Shift+K";
        if (app.Settings is not SettingsModel settings || app.AppList.Entries.FirstOrDefault(entry => entry.Name == "Calculator") is not { } calculator)
        {
            report.Fail("the settings could not be read, or Start lists no Calculator, so an app's hotkey could not be checked");
            return;
        }
        var (panel, model) = (app.Panel, app.Model);
        nint[] Windows() => AppWindows.All().Where(window => AppWindowRules.IsOf(calculator.Aumid, AppWindows.OwnerOf(window), app.AppList.Entries)).ToArray();
        foreach (var open in Windows())
        {
            TopWindows.Close(open);
        }
        await Until(() => Windows().Length == 0, TimeSpan.FromSeconds(5));
        try
        {
            await TypeQueryAsync(app, "calculator");
            report.Check(model.Selected?.Locator == calculator.Aumid, $"\"calculator\" selects Calculator ({model.Selected?.Name ?? "nothing"})");
            await PressWithControlAsync(Key.K);
            var set = model.ActionList?.Actions.ToList().IndexOf(ResultAction.SetKeys) ?? -1;
            for (var i = 0; i < set; i++)
            {
                Keyboard.Press(Key.DownArrow);
            }
            await Task.Delay(Settle);
            Keyboard.Press(Key.Enter);
            await Until(() => app.SettingsWindowShown?.KeyboardIn == "Keyword", TimeSpan.FromSeconds(5));
            await Task.Delay(Settle);
            var window = app.SettingsWindowShown;
            if (!report.Check(!panel.IsShown && window is { KeyboardIn: "Keyword", ItemTyped.Name: "Calculator" } && WindowStyle.IsInFront(Ui.Handle(window)),
                $"Set keyword or hotkey shows Calculator in the settings window, in front, its Keyword ready to type (the keyboard is in {window?.KeyboardIn ?? "no window"})"))
            {
                return;
            }
            Keyboard.Type("cq");
            await Until(() => window!.ItemTyped?.Keyword == "cq", TimeSpan.FromSeconds(3));
            Keyboard.Press(Key.Tab);
            Keyboard.Press(Key.Space);
            await Until(() => settings.RecordingHotKey == SettingKeys.Items, TimeSpan.FromSeconds(3));
            await PressWithControlAsync(Key.K, shift: true);
            await Until(() => !settings.IsRecordingHotKey, TimeSpan.FromSeconds(3));
            report.Check(HotKeyKeys.Same(settings.FormHotKey, Keys), $"{Keys} pressed there is its hotkey, not saved yet ({settings.FormHotKey}; {settings.Notice?.Text ?? "nothing refused"})");
            // Past Remove, to Save.
            Keyboard.Press(Key.Tab);
            Keyboard.Press(Key.Tab);
            Keyboard.Press(Key.Space);
            await Until(() => settings.ItemEdit is null, TimeSpan.FromSeconds(3));
            await Task.Delay(Settle);
            var saved = settings.Settings.Items.FirstOrDefault(item => item.Locator == calculator.Aumid);
            if (!report.Check(saved is { Keyword: "cq", Gone: false } && HotKeyKeys.Same(saved.Hotkey, Keys) && settings.ItemHotKeyProblem(saved.Hotkey) is null
                    && !HotKey.IsFree(app.MessageHandle, Keys) && window!.KeyboardIn == "Edit Calculator",
                $"Save keeps both, registers the hotkey, and gives its row the keyboard ({saved}; {settings.ItemHotKeyProblem(Keys) ?? "no problem"}; the keyboard is in {window!.KeyboardIn})"))
            {
                return;
            }

            await TypeQueryAsync(app, "cq");
            report.Check(model.Selected is { Name: "Calculator" } first && ResultText.Subtitle(first)?.StartsWith("cq · ", StringComparison.Ordinal) == true,
                $"its Keyword puts it first, and is under its name ({model.Selected?.Name ?? "nothing"}, \"{(model.Selected is { } shown ? ResultText.Subtitle(shown) : "")}\")");
            panel.HidePanel();
            await Task.Delay(Settle);

            nint Calculator() => Windows().FirstOrDefault();
            bool InFront() => Calculator() is var now and not 0 && AppWindows.Front == now;
            bool Minimised() => Calculator() is var now and not 0 && AppWindows.IsMinimised(now);
            await PressForAsync("not running", "opens it", () => Calculator() == 0, InFront, () => { }, 20);
            await PressForAsync("in front", "minimises it", InFront, Minimised, Raise, 5);
            await PressForAsync("minimised", "brings it back to the front", Minimised, InFront, () => AppWindows.Minimise(Calculator()), 5);
            await PressForAsync("behind another window", "brings it to the front", () => !InFront() && !Minimised(), InFront,
                () => { Raise(); AppWindows.BringToFront(Ui.Handle(window!)); }, 5);
            report.Check(Windows().Length == 1, $"one Calculator is open, however often its hotkey was pressed ({Windows().Length})");
            void Raise()
            {
                Keyboard.NudgePointer();
                AppWindows.BringToFront(Calculator());
            }

            settings.RemoveItem(saved!);
            await Until(() => HotKey.IsFree(app.MessageHandle, Keys), TimeSpan.FromSeconds(3));
            report.Check(settings.Settings.Items.Count == 0 && HotKey.IsFree(app.MessageHandle, Keys), "removed, its keys are let go");
        }
        finally
        {
            settings.CancelItem();
            foreach (var item in settings.Settings.Items)
            {
                settings.RemoveItem(item);
            }
            foreach (var open in Windows())
            {
                TopWindows.Close(open);
            }
            app.SettingsWindowShown?.Close();
            if (panel.IsShown)
            {
                panel.HidePanel();
            }
        }

        // Presses the hotkey with the app as `before` says, and checks that it comes to be as `after` says. A window of the
        // runner's own can come in front between the two (#121), which changes what the hotkey is to do: then it is noted, the
        // app is put `back` as it was, and the hotkey pressed again, up to three times.
        async Task PressForAsync(string state, string does, Func<bool> before, Func<bool> after, Action back, int seconds)
        {
            var done = false;
            for (var tries = 1; tries <= 3 && !done; tries++)
            {
                if (!before())
                {
                    back();
                    await Until(before, TimeSpan.FromSeconds(3));
                    await Task.Delay(Settle);
                }
                if (!before())
                {
                    report.Note($"Calculator is not {state} ({tries} of 3; {KeyboardFocus.Describe(panel.Handle)})");
                    continue;
                }
                await PressWithControlAsync(Key.K, shift: true);
                done = await Until(after, TimeSpan.FromSeconds(seconds));
                if (!done)
                {
                    report.Note($"Calculator {state}: the hotkey was pressed, and then ({tries} of 3): {KeyboardFocus.Describe(panel.Handle)}");
                }
            }
            report.Check(done && !panel.IsShown, $"Calculator {state}: its hotkey {does}, without the panel");
            await Task.Delay(Settle);
        }
    }
}
