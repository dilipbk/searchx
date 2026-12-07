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
/// Alt+Space, typing, the arrows and Esc, starting a second copy, the apps
/// Start shows, their icons, opening one with Enter, seeing an app installed and
/// removed, using no processor while hidden, what is learned from what is chosen
/// and forgetting it, in a data folder of its own, and that no network connection
/// was open whenever it looked — and exits 0 when all pass.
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

            await CheckAppsAsync(app, report);
            await CheckLearningAsync(app, report);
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

        foreach (var line in AppListNotes(app))
        {
            report.Note(line);
        }
        if (app.DataFolder is string data && data.StartsWith(Path.GetTempPath(), StringComparison.OrdinalIgnoreCase))
        {
            try
            {
                Directory.Delete(data, recursive: true);
            }
            catch (Exception)
            {
                // Left for the runner to clean up.
            }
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

    /// <summary>Apps Ferrolight tries to open, with the process each one starts: one of them is in Start on every Windows.</summary>
    private static readonly (string Name, string Process)[] AppsToOpen =
    [
        ("Notepad", "notepad"),
        ("Character Map", "charmap"),
        ("Command Prompt", "cmd"),
    ];

    /// <summary>
    /// What is learned, through the panel's keys, in the self-check's own data
    /// folder: a Pick saved there, kept across a restart and put first for its
    /// Query; Ctrl+Shift+Delete forgetting it and leaving the field alone; the
    /// Query kept, and asked for again, when reopened within a minute; with nothing
    /// typed after a minute, what was opened listed, and Ctrl+Shift+Delete held down
    /// forgetting only the selected one; then the menu's "Forget what Ferrolight
    /// learned…", whose question Enter answers Cancel, and its Forget button
    /// forgetting everything.
    /// </summary>
    private static async Task CheckLearningAsync(App app, CheckReport report)
    {
        var panel = app.Panel;
        var model = app.Model;
        var core = app.Core;

        if (!report.Check(app.DataFolder is string folder && folder.StartsWith(Path.GetTempPath(), StringComparison.OrdinalIgnoreCase),
            $"the self-check learns in a folder of its own, not in a person's ({app.DataFolder ?? "none"})"))
        {
            return;
        }
        var data = app.DataFolder!;

        // A Settings page chosen for "network": Advanced network settings, in a worse Tier than Network &
        // internet, so only the Pick puts it first, and forgetting the Pick puts the better match back on top.
        // It is recorded with the core directly, as Enter records it; Enter itself recorded the app opened above.
        var listed = core.Search("network", 10).Where(r => r.Kind == Kind.Settings).ToList();
        if (!report.Check(listed.Count >= 2, $"\"network\" lists {listed.Count} Settings pages, enough to pick the second"))
        {
            return;
        }
        var picked = listed[1];
        report.Check(core.RecordPick("network", picked), $"choosing {picked.Name} for \"network\" is recorded and saved");
        var learned = Path.Combine(data, "learned.txt");
        var saved = File.Exists(learned) ? File.ReadAllText(learned) : "";
        report.Check(saved.Contains(picked.Locator, StringComparison.Ordinal), $"what is learned is saved in plain text in the data folder ({learned})");
        using (var restarted = new CoreLibrary())
        {
            restarted.SetDataDirectory(data);
            restarted.ReplaceItems(Kind.Settings, SettingsPages.Items);
            var firstThen = restarted.Search("network", 10).FirstOrDefault();
            report.Check(firstThen is not null && firstThen.IsSame(picked),
                $"a core started again over the data folder puts it first, so it survives a restart ({firstThen?.Name ?? "nothing"} first)");
        }

        panel.ShowPanel();
        await Task.Delay(Settle);
        Keyboard.Type("network");
        await Task.Delay(Settle);
        report.Check(model.Selected is { Forgettable: true } first && first.IsSame(picked),
            $"typing \"network\" again selects {picked.Name} first, which can be forgotten ({model.Selected?.Name ?? "nothing"})");
        var forgettable = model.Results.Count(r => r.Forgettable);
        report.Check(forgettable == 1, $"no other row can be forgotten ({forgettable} can)");

        PressForget();
        await Task.Delay(Settle);
        report.Note($"the panel read Delete as: {panel.LastDeleteKey}");
        report.Check(model.Query == "network", $"Ctrl+Shift+Delete leaves the search field as it was (\"{model.Query}\")");
        report.Check(!model.Results.Any(r => r.Forgettable) && model.Results.Any(r => r.IsSame(picked)),
            $"Ctrl+Shift+Delete forgets the Pick: {picked.Name} is still listed, and nothing listed is left to forget");
        report.Check(model.Selected?.IsSame(picked) == true && model.Results[0].IsSame(listed[0]),
            $"{picked.Name} stays selected, back below the better match {listed[0].Name} ({model.Results[0].Name} first, {model.Selected?.Name ?? "nothing"} selected)");

        // Chosen again while the panel is hidden, as Enter would just before hiding it: reopened, the kept Query shows it first.
        Keyboard.Press(Key.Escape);
        await Task.Delay(Settle);
        report.Check(core.RecordPick("network", picked), $"choosing {picked.Name} for \"network\" again is recorded");
        panel.ShowPanel();
        await Task.Delay(Settle);
        report.Check(model.Query == "network", $"reopened within a minute, the Query is still there (\"{model.Query}\")");
        report.Check(model.Results.Count > 0 && model.Results[0].IsSame(picked) && model.Results[0].Forgettable,
            $"and asked for again, so {picked.Name}, chosen while hidden, is first and can be forgotten ({(model.Results.Count > 0 ? model.Results[0].Name : "nothing")} first)");
        Keyboard.Press(Key.Escape);
        await Task.Delay(Settle);

        // As if a minute had passed since the panel was hidden.
        model.PanelHidden(DateTimeOffset.Now - SearchModel.KeepsQueryFor - TimeSpan.FromSeconds(1));
        panel.ShowPanel();
        await Task.Delay(Settle);
        report.Check(model.Query.Length == 0, $"reopened after a minute, nothing is typed (\"{model.Query}\")");
        var shown = string.Join(", ", model.Results.Take(5).Select(r => r.Name));
        var at = model.Results.ToList().FindIndex(r => r.IsSame(picked));
        var opened = model.Results.Count(r => r.Forgettable);
        report.Check(at >= 0 && model.Results[at].Forgettable,
            $"with nothing typed, {picked.Name}, opened before, is listed and can be forgotten (listed: {shown})");
        report.Check(opened >= 2, $"with nothing typed, more than one thing opened before is listed, so holding the key down could forget more than one ({opened})");
        for (var i = 0; i < at; i++)
        {
            Keyboard.Press(Key.DownArrow);
        }
        await Task.Delay(Settle);
        if (at >= 0 && model.Selected?.IsSame(picked) == true)
        {
            var repeatsBefore = panel.DeleteRepeatsSeen;
            await HoldForgetAsync(repeats: 3);
            await Task.Delay(Settle);
            var repeats = panel.DeleteRepeatsSeen - repeatsBefore;
            report.Note($"the panel read the last Delete as: {panel.LastDeleteKey}");
            report.Check(!model.Results.Any(r => r.IsSame(picked)), $"Ctrl+Shift+Delete takes {picked.Name} off the list shown with nothing typed");
            // Unless the repeats reached the panel, forgetting only one would prove nothing.
            report.Check(repeats > 0, $"the key, held down, reached the panel as repeats ({repeats} of 3)");
            var left = model.Results.Count(r => r.Forgettable);
            report.Check(left == opened - 1, $"held down, it forgets only the selected one, not the ones that took its place ({opened} listed, {left} left)");
        }
        else
        {
            report.Fail($"{picked.Name} could not be selected to forget it ({model.Selected?.Name ?? "nothing"} is selected)");
        }
        Keyboard.Press(Key.Escape);
        await Task.Delay(Settle);

        // "Forget what Ferrolight learned…" in the icon's menu. Its question holds this thread
        // until answered, so another thread answers it: first with Enter, where Cancel is chosen.
        report.Check(core.RecordPick("network", picked), $"choosing {picked.Name} for \"network\" once more is recorded");
        var answer = AnswerQuestionAsync(forget: false);
        app.ForgetLearned();
        var (seen, answered) = await answer;
        report.Check(seen, "\"Forget what Ferrolight learned…\" asks first");
        report.Check(answered, "Enter answers the question at once");
        var kept = core.Search("network", 10);
        report.Check(kept.Count > 0 && kept[0].IsSame(picked), $"Enter, with Cancel chosen, forgets nothing ({(kept.Count > 0 ? kept[0].Name : "nothing")} first for \"network\")");

        answer = AnswerQuestionAsync(forget: true);
        app.ForgetLearned();
        (seen, answered) = await answer;
        report.Check(seen && answered, "its Forget button answers the question");
        var stillListed = core.Search("", 20).Where(r => r.Kind is Kind.App or Kind.File or Kind.Folder or Kind.Settings).Select(r => r.Name).ToList();
        report.Check(stillListed.Count == 0, $"after forgetting everything, nothing is listed with nothing typed ({(stillListed.Count == 0 ? "none" : string.Join(", ", stillListed.Take(5)))})");
        var again = core.Search("network", 10);
        report.Check(again.Count > 0 && again[0].IsSame(listed[0]), $"and \"network\" ranks as on the first day ({(again.Count > 0 ? again[0].Name : "nothing")} first)");
    }

    /// <summary>
    /// Answers, from another thread, the question <see cref="App.ForgetLearned"/> is
    /// about to ask: with its Forget button, or with Enter, which answers whatever
    /// is chosen. Whether the question was seen, and whether it went away as
    /// answered; if it did not, it is closed, as Cancel, so the check goes on.
    /// </summary>
    private static Task<(bool Seen, bool Answered)> AnswerQuestionAsync(bool forget) => Task.Run(async () =>
    {
        OpenDialog? found = null;
        for (var tries = 0; tries < 50 && (found = OpenDialogs.Find()) is null; tries++)
        {
            await Task.Delay(100);
        }
        if (found is not { } dialog)
        {
            return (false, false);
        }
        await Task.Delay(400);
        if (forget)
        {
            OpenDialogs.Press(dialog.Handle, ConfirmBox.DoButton);
        }
        else
        {
            WindowStyle.BringToFront(dialog.Handle);
            Keyboard.Press(Key.Enter);
        }
        var answered = await Until(() => !OpenDialogs.IsOpen(dialog.Handle), TimeSpan.FromSeconds(2));
        if (!answered)
        {
            OpenDialogs.Close(dialog.Handle);
        }
        return (true, answered);
    });

    /// <summary>Ctrl+Shift+Delete, held and let go in the order a person presses it.</summary>
    private static void PressForget()
    {
        Keyboard.Hold(Key.Control);
        Keyboard.Hold(Key.Shift);
        Keyboard.Press(Key.Delete);
        Keyboard.Release(Key.Shift);
        Keyboard.Release(Key.Control);
    }

    /// <summary>
    /// Ctrl+Shift+Delete held down: Delete is sent down <paramref name="repeats"/>
    /// more times before it is let go, apart as a held key repeats, which Windows
    /// marks as repeats since the key is already down.
    /// </summary>
    private static async Task HoldForgetAsync(int repeats)
    {
        Keyboard.Hold(Key.Control);
        Keyboard.Hold(Key.Shift);
        Keyboard.Hold(Key.Delete);
        for (var i = 0; i < repeats; i++)
        {
            // Windows' fastest repeat is about 33 ms apart, after a first delay of at least 250 ms.
            await Task.Delay(i == 0 ? 300 : 50);
            Keyboard.Hold(Key.Delete);
        }
        await Task.Delay(50);
        Keyboard.Release(Key.Delete);
        Keyboard.Release(Key.Shift);
        Keyboard.Release(Key.Control);
    }

    private static async Task CheckAppsAsync(App app, CheckReport report)
    {
        var panel = app.Panel;
        var core = app.Core;

        // Start's app list, read on the apps thread when the app started.
        await Until(() => app.Apps.Readings > 0 && app.AppList.Entries.Count > 0, TimeSpan.FromSeconds(30));
        var (entries, apps) = app.AppList;
        report.Check(apps.Count >= 10, $"{apps.Count} apps were found in Start's app list, of {entries.Count} entries");
        var packaged = apps.Count(a => AppLocator.IsPackaged(a.Locator));
        report.Note($"{packaged} of them are Store apps");
        report.Note($"watching {string.Join(" and ", app.Apps.Folders)}; Store apps {(app.WatchesPackages ? "reported by Windows (PackageCatalog)" : "by their folder")}");

        // One of them found by name, with its icon, and opened.
        var (_, process, found) = AppsToOpen
            .Select(a => (a.Name, a.Process, Result: core.Search(a.Name, 10).FirstOrDefault(r => r.Kind == Kind.App && r.Name.Equals(a.Name, StringComparison.OrdinalIgnoreCase))))
            .FirstOrDefault(a => a.Result is not null);
        report.Check(found is not null, $"an everyday app is found by name ({(found is null ? "none of " + string.Join(", ", AppsToOpen.Select(a => a.Name)) : $"{found.Name} at {found.Locator}")})");
        if (found is null)
        {
            return;
        }
        report.Check(!found.Locator.EndsWith(".lnk", StringComparison.OrdinalIgnoreCase) && !Path.IsPathRooted(found.Locator),
            $"its locator is its AppUserModelID, not a file ({found.Locator})");

        var (_, scale) = Monitors.UnderPointer();
        var size = IconSize.For(scale);
        app.Icons.Request(found.Locator, size);
        AppIcon? icon = null;
        await Until(() => app.Icons.TryGet(found.Locator, size, out icon), TimeSpan.FromSeconds(10));
        report.Check(icon is not null && icon.Width == size && icon.Height == size && !IconPixels.IsBlank(icon.Bgra),
            $"its icon was fetched at {size}×{size} pixels and is not blank ({(icon is null ? "none" : $"{icon.Width}×{icon.Height}")})");

        var running = Process.GetProcessesByName(process).Select(p => p.Id).ToHashSet();
        panel.ShowPanel();
        await Task.Delay(Settle);
        Keyboard.Type(found.Name);
        await Task.Delay(Settle);
        report.Check(app.Model.Selected?.IsSame(found) == true,
            $"typing \"{found.Name}\" selects it first ({app.Model.Selected?.Name ?? "nothing"})");
        Keyboard.Press(Key.Enter);
        Process? started = null;
        await Until(() => (started = Process.GetProcessesByName(process).FirstOrDefault(p => !running.Contains(p.Id))) is not null, TimeSpan.FromSeconds(15));
        report.Check(started is not null, $"opening {found.Name} started it (a new {process} process)");
        var hid = await Until(() => !panel.IsShown, TimeSpan.FromSeconds(2));
        report.Check(hid, "the panel hid as the app opened");
        if (started is not null)
        {
            await Task.Delay(1500);
            var front = Foreground.ProcessId;
            var frontName = front == 0 ? "nothing" : SafeName(front);
            report.Note($"after opening, {frontName} has the foreground ({(frontName.Equals(process, StringComparison.OrdinalIgnoreCase) ? "the app" : "not the app; on a real PC it should be")})");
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
            report.Check(appeared, $"a shortcut added to the Start menu is found as an app ({(appeared ? $"after {clock.Elapsed.TotalSeconds:0.0} s" : "not within 15 s")})");
            clock.Restart();
            File.Delete(shortcut);
            var gone = await Until(() => !Listed(), TimeSpan.FromSeconds(15));
            report.Check(gone, $"the shortcut removed is no longer found ({(gone ? $"after {clock.Elapsed.TotalSeconds:0.0} s" : "still there after 15 s")})");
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
            report.Note($"idle window {attempt}: {used.TotalMilliseconds:0} ms of processor; the list was read {read} times{(read > 0 ? $" (last woken by {app.Apps.LastChange})" : "")}; threads that ran: {string.Join(", ", busy.DefaultIfEmpty("none"))}");
            if (read == 0)
            {
                report.Check(share < 0.1, $"hidden and idle, the app used {used.TotalMilliseconds:0} ms of processor in {idleFor.TotalSeconds:0} s ({share:0.000}% of one core; under 0.1% passes)");
                break;
            }
            if (attempt == attempts)
            {
                report.Note($"idle NOT MEASURED: in each of {attempts} windows of {idleFor.TotalSeconds:0} s something on this machine changed the apps, so the list was read again; on a real PC Task Manager shows it");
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
            var mark = kept.Contains(entry.Aumid) ? "app" : "out";
            yield return $"{mark} {entry.Name} | {entry.Aumid} | {entry.Target} {entry.Arguments}".TrimEnd();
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
