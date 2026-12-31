using System.Diagnostics;
using Ferrolight.Boundary;
using Ferrolight.Shell;
using Ferrolight.Win32;

namespace Ferrolight.App;

/// <summary>
/// The self-check of Commands, the actions Ctrl+K lists, Ctrl and a number,
/// and the web search row (#56), pressed as a person presses them. Nothing locks,
/// sleeps, restarts or shuts down the runner, and nothing asks for administrator
/// rights: those are handed to a recorder in place of Windows. Emptying the
/// Recycle Bin and toggling dark mode, which are harmless there, are done for
/// real, dark mode twice so it ends as it started.
/// </summary>
internal static partial class SelfCheck
{
    /// <summary>Shows the panel as after a minute hidden, so nothing typed before is kept.</summary>
    private static async Task ShowEmptyAsync(App app)
    {
        if (app.Panel.IsShown)
        {
            Keyboard.Press(Key.Escape);
            await Task.Delay(Settle);
            if (app.Panel.IsShown)
            {
                // Esc stopped a Command asking, or closed the list Ctrl+K opened: once more hides the panel.
                Keyboard.Press(Key.Escape);
                await Task.Delay(Settle);
            }
        }
        app.Model.PanelHidden(DateTimeOffset.Now - SearchModel.KeepsQueryFor - TimeSpan.FromSeconds(1));
        await ShowInFrontAsync(app);
    }

    /// <summary>Shows the panel empty and types <paramref name="query"/>, waiting for the model to have it.</summary>
    private static async Task<bool> TypeQueryAsync(App app, string query)
    {
        await ShowEmptyAsync(app);
        Keyboard.Type(query);
        var typed = await Until(() => app.Model.Query == query, TimeSpan.FromSeconds(3));
        await Task.Delay(Settle);
        // The key pressed next acts on what was typed: another window may have come in front meanwhile (#121).
        await KeepInFrontAsync(app);
        return typed;
    }

    /// <summary>Presses <paramref name="key"/> with Ctrl held, and Shift too when <paramref name="shift"/>.</summary>
    private static async Task PressWithControlAsync(Key key, bool shift = false)
    {
        Keyboard.Hold(Key.Control);
        if (shift)
        {
            Keyboard.Hold(Key.Shift);
        }
        Keyboard.Press(key);
        if (shift)
        {
            Keyboard.Release(Key.Shift);
        }
        Keyboard.Release(Key.Control);
        await Task.Delay(Settle);
    }

    /// <summary>
    /// The Commands, through the panel: Lock and Sleep run at once; Restart, Shut
    /// down and Empty Recycle Bin ask in their row, Esc stops that, and the second
    /// Enter runs them; each chosen is then first for its Query. Restart and shut
    /// down would be allowed: the shutdown privilege can be turned on.
    /// </summary>
    private static async Task CheckCommandsAsync(App app, CheckReport report)
    {
        var panel = app.Panel;
        var model = app.Model;
        var ran = new List<SystemCommand>();
        var perform = model.Actions.Run;
        model.Actions.Run = command =>
        {
            ran.Add(command);
            // Harmless on a runner, so done for real; the others would end the check.
            if (command is SystemCommand.EmptyRecycleBin or SystemCommand.ToggleDarkMode)
            {
                perform(command);
            }
        };
        try
        {
            report.Note($"this PC's sleep states, as Windows says: {CommandRunner.SleepStates()}");
            report.Check(CommandRunner.SetShutdownPrivilege(true) && CommandRunner.SetShutdownPrivilege(false),
                "restart and shut down would be allowed: the shutdown privilege could be turned on, then off again");

            foreach (var (query, command) in new[] { ("lock", SystemCommand.Lock), ("sleep", SystemCommand.Sleep) })
            {
                await TypeQueryAsync(app, query);
                report.Check(model.Selected is { Kind: Kind.Command } selected && selected.Name == command.Name(),
                    $"\"{query}\" selects the Command {command.Name()} first ({model.Selected?.Name ?? "nothing"}, {model.Selected?.Kind.ToString() ?? "-"})");
                Keyboard.Press(Key.Enter);
                var done = await Until(() => ran.Contains(command) && !panel.IsShown, TimeSpan.FromSeconds(3));
                if (!report.Check(done, $"Enter on {command.Name()} hides the panel and runs it at once (recorded, not done: {string.Join(", ", ran)})"))
                {
                    // Where Enter went, for the next change: the panel's last Enter, and what has the keyboard.
                    report.Note($"the panel is {(panel.IsShown ? "shown" : "hidden")}, its last Enter: {panel.LastEnterKey}; selected: {model.Selected?.Name ?? "nothing"}");
                    NoteKeyboard(report, panel, $"after Enter on {command.Name()}");
                }
                report.Check(app.Core.Search(query, 5) is [{ Forgettable: true } first, ..] && first.Name == command.Name(),
                    $"{command.Name()}, chosen, is first for \"{query}\" as a Pick");
            }

            // A Command Windows would not perform: the panel, hidden before it ran, comes back to say so.
            var record = model.Actions.Run;
            model.Actions.Run = command => model.Fail(ActionFailure.Of(command));
            await TypeQueryAsync(app, "lock");
            Keyboard.Press(Key.Enter);
            var said = await Until(() => panel.IsShown && model.Failure is not null, TimeSpan.FromSeconds(3));
            report.Check(said && model.Query == "lock" && model.Selected is { Name: "Lock" },
                $"a Command that fails brings the panel back, its Query kept, to say so (\"{model.Failure?.What ?? "nothing"}\"; Query \"{model.Query}\")");
            Keyboard.Press(Key.Escape);
            report.Check(await Until(() => !panel.IsShown && model.Failure is null, TimeSpan.FromSeconds(3)), "Esc then hides the panel, and the failure goes");
            model.Actions.Run = record;

            await TypeQueryAsync(app, "restart");
            Keyboard.Press(Key.Enter);
            await Task.Delay(Settle);
            report.Check(panel.IsShown && model.Confirming is { Name: "Restart" } && !ran.Contains(SystemCommand.Restart),
                $"Enter on Restart only asks, in its row, and the panel stays (asking: {model.Confirming?.Name ?? "nothing"})");
            Keyboard.Press(Key.Escape);
            await Task.Delay(Settle);
            report.Check(panel.IsShown && model.Confirming is null, "Esc stops Restart asking and keeps the panel");
            Keyboard.Press(Key.Enter);
            await Task.Delay(Settle);
            Keyboard.Press(Key.Enter);
            var restarted = await Until(() => ran.Contains(SystemCommand.Restart) && !panel.IsShown, TimeSpan.FromSeconds(3));
            report.Check(restarted, "Enter twice on Restart runs it (recorded, not done) and hides the panel");

            await TypeQueryAsync(app, "shut down");
            Keyboard.Press(Key.Enter);
            await Task.Delay(Settle);
            var shutDownAsked = model.Confirming is { Name: "Shut down" } && !ran.Contains(SystemCommand.ShutDown);
            Keyboard.Press(Key.Enter);
            var shutDown = await Until(() => ran.Contains(SystemCommand.ShutDown), TimeSpan.FromSeconds(3));
            report.Check(shutDownAsked && shutDown, $"Shut down asks first, then runs on the second Enter (recorded, not done; asked: {shutDownAsked})");

            // Something in the bin, so emptying it can be seen.
            var recycled = Path.Combine(Path.GetTempPath(), $"Ferrolight recycled {Environment.ProcessId}.txt");
            File.WriteAllText(recycled, "Ferrolight's self-check");
            var inBin = CommandRunner.Recycle(recycled);
            var before = CommandRunner.RecycleBinItems();
            report.Check(inBin && before > 0, $"a file sent to the Recycle Bin is in it ({before?.ToString() ?? "unknown"} items)");
            await TypeQueryAsync(app, "empty recycle bin");
            Keyboard.Press(Key.Enter);
            await Task.Delay(Settle);
            report.Check(model.Confirming is { Name: "Empty Recycle Bin" } && CommandRunner.RecycleBinItems() == before,
                $"Enter on Empty Recycle Bin only asks ({CommandRunner.RecycleBinItems()?.ToString() ?? "unknown"} items still)");
            Keyboard.Press(Key.Enter);
            var emptied = await Until(() => CommandRunner.RecycleBinItems() == 0, TimeSpan.FromSeconds(10));
            report.Check(emptied, $"the second Enter empties the Recycle Bin ({CommandRunner.RecycleBinItems()?.ToString() ?? "unknown"} items)");

            // Dark mode, toggled through the panel and back again.
            var light = CommandRunner.AppsUseLightTheme() ?? true;
            report.Note($"before toggling: apps use the {(light ? "light" : "dark")} theme, Windows the {(CommandRunner.SystemUsesLightTheme() ?? true ? "light" : "dark")} one");
            foreach (var expected in new[] { !light, light })
            {
                await TypeQueryAsync(app, "toggle dark mode");
                Keyboard.Press(Key.Enter);
                var toggled = await Until(() => CommandRunner.AppsUseLightTheme() == expected && CommandRunner.SystemUsesLightTheme() == expected, TimeSpan.FromSeconds(5));
                report.Check(toggled, $"Toggle dark mode has apps and Windows use the {(expected ? "light" : "dark")} theme"
                    + $" (apps: {CommandRunner.AppsUseLightTheme()?.ToString() ?? "unset"}, Windows: {CommandRunner.SystemUsesLightTheme()?.ToString() ?? "unset"})");
                // The taskbar changed with Windows' mode, and the tray glyph follows it (#156).
                var taskbar = expected ? TaskbarTheme.Light : TaskbarTheme.Dark;
                var followed = await Until(() => app.Tray.Theme == taskbar, TimeSpan.FromSeconds(5));
                report.Check(followed, $"the tray glyph follows the taskbar: {(expected ? "the dark glyph on the light" : "the white glyph on the dark")} taskbar"
                    + $" (it shows the one for a {app.Tray.Theme.ToString().ToLowerInvariant()} taskbar)");
                // Other apps redraw in the new theme meanwhile: on the ARM64 runner, Windows Terminal
                // came in front within two seconds of each change (#121). Given time, so it does so now.
                await Task.Delay(TimeSpan.FromSeconds(3));
                report.Note($"three seconds after the change: {KeyboardFocus.Describe(panel.Handle)}");
                report.Note($"the panel's theme is now {panel.Contents.ActualTheme}");
            }
        }
        finally
        {
            model.Actions.Run = perform;
        }
    }

    /// <summary>
    /// The list Ctrl+K opens, on files of the check's own in Documents and on apps
    /// from Start: what each lists, Esc closing it, Ctrl+Shift+C and Copy name
    /// putting the path and the name on the clipboard, Ctrl+Enter opening Explorer
    /// on the file's folder, Open with opening the text file in Notepad, and
    /// Ctrl+Shift+Enter on a batch file and a PowerShell script asking Windows to
    /// run them as administrator (recorded, not done).
    /// </summary>
    private static async Task CheckActionsAsync(App app, CheckReport report)
    {
        var panel = app.Panel;
        var model = app.Model;
        var elevated = new List<ElevatedLaunch>();
        var elevate = model.Actions.RunAsAdministrator;
        model.Actions.RunAsAdministrator = elevated.Add;
        var profile = app.IndexedFolder ?? "";
        var documents = Path.Combine(profile, "Documents");
        var folder = Path.Combine(Directory.Exists(documents) ? documents : profile, $"Ferrolight actions {Environment.ProcessId}");
        var name = $"ferrolight actions {Environment.ProcessId}";
        var text = Path.Combine(folder, $"{name}.txt");
        var batch = Path.Combine(folder, $"{name}.cmd");
        var script = Path.Combine(folder, $"{name}.ps1");
        try
        {
            Directory.CreateDirectory(folder);
            File.WriteAllText(text, "Ferrolight's self-check");
            File.WriteAllText(batch, "@echo Ferrolight's self-check");
            File.WriteAllText(script, "Write-Output \"Ferrolight's self-check\"");
            var indexed = await Until(() => new[] { text, batch, script }.All(path => app.Core.Search(Path.GetFileName(path), 5).Any(r => r.Locator == path)), TimeSpan.FromSeconds(10));
            report.Check(indexed, $"the check's own text file, batch file and script are found ({folder})");

            // The text file: the list, Esc, then each action.
            await TypeQueryAsync(app, Path.GetFileName(text));
            report.Check(model.Selected?.Locator == text, $"typing the text file's name selects it ({model.Selected?.Locator ?? "nothing"})");
            await PressWithControlAsync(Key.K);
            var listed = model.ActionList?.Actions ?? Array.Empty<ResultAction>();
            report.Check(model.ActionList is not null && panel.EntriesShown == listed.Count
                    && listed.Take(4).SequenceEqual(new[] { ResultAction.Choose, ResultAction.RevealInExplorer, ResultAction.CopyPath, ResultAction.CopyName })
                    && !listed.Contains(ResultAction.RunAsAdministrator),
                $"Ctrl+K lists what can be done with the text file in place of the rows ({string.Join(", ", listed.Select(a => a.Title(model.Selected!)))}; {panel.EntriesShown} drawn)");
            var apps = model.ActionList?.Apps ?? Array.Empty<OpenWithApp>();
            report.Note($"Open with lists for a text file: {(apps.Count == 0 ? "nothing" : string.Join(", ", apps.Select(a => $"{a.Name}{(a.IsDefault ? " (default)" : "")} at {a.Path}")))}");
            Keyboard.Press(Key.Escape);
            await Task.Delay(Settle);
            report.Check(panel.IsShown && model.ActionList is null, "Esc closes the list and keeps the panel");

            // Alt+P, pressed as a person does: the text file's first lines beside the rows, the panel wider; again, as before (ADR 0012).
            var narrow = panel.ClientArea.Width;
            Keyboard.Hold(Key.Alt);
            Keyboard.Press(Key.P);
            Keyboard.Release(Key.Alt);
            var previewed = await Until(() => panel.PreviewNow is { Content: PreviewContent.Text, Details: not null }, TimeSpan.FromSeconds(5));
            await Task.Delay(Settle);
            var wide = panel.ClientArea.Width;
            report.Check(model.ShowsPreview && previewed && wide > narrow && panel.PreviewSpoken.StartsWith("Preview of " + Path.GetFileName(text), StringComparison.Ordinal),
                $"Alt+P shows the text file's first lines in the Preview, and the panel widens ({narrow} to {wide} pixels; \"{panel.PreviewSpoken}\"; {panel.LastActionKey})");
            Keyboard.Hold(Key.Alt);
            Keyboard.Press(Key.P);
            Keyboard.Release(Key.Alt);
            await Task.Delay(Settle);
            report.Check(!model.ShowsPreview && !app.Core.ShowsPreview && panel.PreviewNow is null && panel.ClientArea.Width == narrow,
                $"Alt+P again hides the Preview, and the panel is as narrow as before ({panel.ClientArea.Width} pixels)");

            await PressWithControlAsync(Key.C, shift: true);
            report.Check(!panel.IsShown && Clipboard.ReadText(panel.Handle) == text,
                $"Ctrl+Shift+C copies the file's path and hides the panel (\"{Clipboard.ReadText(panel.Handle)}\"; {panel.LastActionKey})");

            await TypeQueryAsync(app, Path.GetFileName(text));
            await PressWithControlAsync(Key.K);
            var copyName = model.ActionList?.Actions.ToList().IndexOf(ResultAction.CopyName) ?? -1;
            for (var i = 0; i < copyName; i++)
            {
                Keyboard.Press(Key.DownArrow);
            }
            await Task.Delay(Settle);
            Keyboard.Press(Key.Enter);
            await Task.Delay(Settle);
            report.Check(!panel.IsShown && Clipboard.ReadText(panel.Handle) == Path.GetFileName(text),
                $"Copy name, chosen in the list with Down and Enter, copies the file's name (\"{Clipboard.ReadText(panel.Handle)}\")");

            await TypeQueryAsync(app, Path.GetFileName(text));
            await PressWithControlAsync(Key.Enter);
            nint explorer = 0;
            var revealed = await Until(() => (explorer = TopWindows.Find("CabinetWClass", Path.GetFileName(folder))) != 0, TimeSpan.FromSeconds(15));
            report.Check(revealed && !panel.IsShown,
                $"Ctrl+Enter reveals the file in an Explorer window on its folder ({(revealed ? $"\"{TopWindows.Title(explorer)}\"" : string.Join(", ", TopWindows.Titles("CabinetWClass").Select(t => $"\"{t}\"").DefaultIfEmpty("no Explorer window")))}; {panel.LastActionKey})");
            if (explorer != 0)
            {
                TopWindows.Close(explorer);
                await Task.Delay(Settle);
            }

            // Open with, then Notepad from its list, if Windows offers it for a text file here.
            if (apps.FirstOrDefault(a => a.Path.EndsWith("notepad.exe", StringComparison.OrdinalIgnoreCase) || a.Name == "Notepad") is { } notepad)
            {
                var running = Process.GetProcessesByName("notepad").Select(p => p.Id).ToHashSet();
                await TypeQueryAsync(app, Path.GetFileName(text));
                await PressWithControlAsync(Key.K);
                var openWith = model.ActionList?.Actions.ToList().IndexOf(ResultAction.OpenWith) ?? -1;
                for (var i = 0; i < openWith; i++)
                {
                    Keyboard.Press(Key.DownArrow);
                }
                await Task.Delay(Settle);
                Keyboard.Press(Key.Enter);
                await Task.Delay(Settle);
                var shown = model.ActionList is { IsOpenWith: true } list ? list.Apps : Array.Empty<OpenWithApp>();
                report.Check(shown.Count > 0 && panel.EntriesShown == shown.Count && shown[0].IsDefault == apps.Any(a => a.IsDefault),
                    $"Open with lists {shown.Count} apps in place of the actions, the default first ({string.Join(", ", shown.Select(a => a.Name))})");
                var at = shown.ToList().FindIndex(a => a.Path == notepad.Path);
                for (var i = 0; i < at; i++)
                {
                    Keyboard.Press(Key.DownArrow);
                }
                await Task.Delay(Settle);
                Keyboard.Press(Key.Enter);
                Process? started = null;
                await Until(() => (started = OpenedIn(["notepad"], running, text)) is not null, TimeSpan.FromSeconds(15));
                report.Check(started is not null && !panel.IsShown, $"choosing Notepad there opens the file in Notepad ({(started is null ? $"no new notepad window titled \"{Path.GetFileNameWithoutExtension(text)}\"" : $"a new notepad process, \"{started.MainWindowTitle}\"")})");
                try
                {
                    started?.Kill(entireProcessTree: true);
                    started?.WaitForExit(TimeSpan.FromSeconds(5));
                }
                catch (Exception)
                {
                    // Already gone.
                }
            }
            else
            {
                report.Note("Windows offers no Notepad to open a text file with here, so opening with it is not checked");
            }

            // The batch file and the script run as administrator: Windows would ask, so it is recorded.
            await TypeQueryAsync(app, Path.GetFileName(batch));
            await PressWithControlAsync(Key.K);
            report.Check(model.ActionList?.Actions.Contains(ResultAction.RunAsAdministrator) == true,
                $"Ctrl+K on the batch file lists Run as administrator ({string.Join(", ", (model.ActionList?.Actions ?? Array.Empty<ResultAction>()).Select(a => a.ToString()))})");
            Keyboard.Press(Key.Escape);
            await Task.Delay(Settle);
            await PressWithControlAsync(Key.Enter, shift: true);
            report.Check(elevated.LastOrDefault() is { } runBatch && runBatch.File == batch && runBatch.Folder == folder && !panel.IsShown,
                $"Ctrl+Shift+Enter asks Windows to run the batch file as administrator, in its folder (recorded: {elevated.LastOrDefault()?.ToString() ?? "nothing"}; {panel.LastActionKey})");

            report.Note($"Windows runs PowerShell scripts with: {model.Actions.PowerShellCommand ?? "nothing registered"}");
            await TypeQueryAsync(app, Path.GetFileName(script));
            await PressWithControlAsync(Key.Enter, shift: true);
            if (model.Actions.PowerShellCommand is not null)
            {
                report.Check(elevated.LastOrDefault() is { } runScript && runScript.Arguments.Contains(script, StringComparison.Ordinal)
                        && runScript.File.Contains("powershell", StringComparison.OrdinalIgnoreCase),
                    $"Ctrl+Shift+Enter asks Windows to run the script as administrator through PowerShell (recorded: {elevated.LastOrDefault()?.ToString() ?? "nothing"})");
            }

            // Apps from Start: a desktop app reveals, copies and elevates its program; a Store app does not.
            if (app.AppList.Apps.FirstOrDefault(a => a.Name == "Command Prompt") is { } prompt)
            {
                await TypeQueryAsync(app, "command prompt");
                await PressWithControlAsync(Key.K);
                var actions = model.ActionList?.Actions ?? Array.Empty<ResultAction>();
                report.Check(actions.Contains(ResultAction.RevealInExplorer) && actions.Contains(ResultAction.RunAsAdministrator),
                    $"Ctrl+K on Command Prompt, a desktop app, lists Reveal, Copy path and Run as administrator ({string.Join(", ", actions)})");
                Keyboard.Press(Key.Escape);
                await Task.Delay(Settle);
                await PressWithControlAsync(Key.C, shift: true);
                report.Check(Clipboard.ReadText(panel.Handle)?.EndsWith("cmd.exe", StringComparison.OrdinalIgnoreCase) == true,
                    $"Ctrl+Shift+C copies the program Command Prompt starts (\"{Clipboard.ReadText(panel.Handle)}\")");
            }
            else
            {
                report.Note("Start lists no Command Prompt here, so a desktop app's actions are not checked");
            }
            if (app.AppList.Apps.FirstOrDefault(a => AppLocator.IsPackaged(a.Locator)) is { } store)
            {
                await TypeQueryAsync(app, store.Name);
                if (model.Selected?.Locator == store.Locator)
                {
                    await PressWithControlAsync(Key.K);
                    var actions = model.ActionList?.Actions ?? Array.Empty<ResultAction>();
                    report.Check(actions.SequenceEqual(new[] { ResultAction.Choose, ResultAction.CopyName, ResultAction.SetKeys, ResultAction.TogglePreview }),
                        $"Ctrl+K on {store.Name}, a Store app, lists only Open, Copy name, Set keyword or hotkey and Show Preview ({string.Join(", ", actions)})");
                }
            }
            else
            {
                report.Note("Start lists no Store app here, so a Store app's actions are not checked");
            }
            if (panel.IsShown)
            {
                Keyboard.Press(Key.Escape);
                await Task.Delay(Settle);
                Keyboard.Press(Key.Escape);
                await Task.Delay(Settle);
            }
        }
        finally
        {
            model.Actions.RunAsAdministrator = elevate;
            try
            {
                Directory.Delete(folder, recursive: true);
            }
            catch (Exception)
            {
                // Left for the runner to clean up.
            }
        }
    }

    /// <summary>
    /// Ctrl held shows Ctrl+1 to Ctrl+9 on the first nine rows; Ctrl and 3 opens
    /// the third; letting go, or Shift held too, hides them; and with an answer
    /// drawn in the field, Ctrl+1 opens the row under it.
    /// </summary>
    private static async Task CheckRowShortcutsAsync(App app, CheckReport report)
    {
        var panel = app.Panel;
        var model = app.Model;
        var opened = new List<Result>();
        var ran = new List<SystemCommand>();
        var perform = model.Actions.Run;
        model.Actions.Run = ran.Add;
        App.OpenInstead = opened.Add;
        var profile = app.IndexedFolder ?? "";
        var documents = Path.Combine(profile, "Documents");
        const string Calculation = "120 + 15%";
        var receipt = Path.Combine(Directory.Exists(documents) ? documents : profile, $"{Calculation} shortcut receipt {Environment.ProcessId}.txt");
        try
        {
            await TypeQueryAsync(app, "s");
            var rows = model.Results.Count;
            Keyboard.Hold(Key.Control);
            await Task.Delay(Settle);
            var shown = panel.RowShortcutsShown;
            report.Check(model.ShowsRowShortcuts && shown == Math.Min(RowShortcuts.Count, rows),
                $"holding Ctrl shows the first rows' shortcuts ({shown} of {rows} rows: {string.Join(", ", panel.RowShortcutLabels)})");
            Keyboard.Hold(Key.Shift);
            await Task.Delay(Settle);
            report.Check(panel.RowShortcutsShown == 0, $"with Shift held too, they are hidden ({panel.RowShortcutsShown} shown)");
            Keyboard.Release(Key.Shift);
            await Task.Delay(Settle);
            var third = rows >= 3 ? model.Results[2] : null;
            Keyboard.Press(Key.Digit3);
            await Task.Delay(Settle);
            Keyboard.Release(Key.Control);
            await Task.Delay(Settle);
            // A past Query offered as a Suggestion is put in the field when chosen; anything else is opened, run or asks first.
            var chose = third is not null
                && (third.Kind == Kind.Suggestion ? model.Query == third.Locator
                    : opened.Any(r => r.IsSame(third)) || ran.Any(c => c.Locator() == third.Locator) || model.Confirming?.IsSame(third) == true);
            report.Check(chose, $"Ctrl+3 chooses the third row ({third?.Name ?? "none"}, {third?.Kind.ToString() ?? "-"})");
            if (panel.IsShown)
            {
                report.Check(panel.RowShortcutsShown == 0, $"letting go of Ctrl hides the shortcuts ({panel.RowShortcutsShown} shown)");
            }

            // Under an answer drawn in the field, the rows are counted after it.
            File.WriteAllText(receipt, "Ferrolight's self-check");
            await Until(() => app.Core.Search(Calculation, 10).Any(r => r.Locator == receipt), TimeSpan.FromSeconds(5));
            await TypeQueryAsync(app, Calculation);
            opened.Clear();
            if (panel.ShowsAnswerInField)
            {
                await PressWithControlAsync(Key.Digit1);
                report.Check(opened.FirstOrDefault() is { Kind: Kind.File } first && first.Locator == model.Results[1].Locator,
                    $"with the answer drawn in the field, Ctrl+1 opens the first row under it ({opened.FirstOrDefault()?.Name ?? "nothing"})");
            }
            else
            {
                report.Note("the answer was not drawn in the field here, so Ctrl+1 under it is not checked");
            }
        }
        finally
        {
            App.OpenInstead = null;
            model.Actions.Run = perform;
            if (panel.IsShown)
            {
                Keyboard.Press(Key.Escape);
                await Task.Delay(Settle);
            }
            try
            {
                File.Delete(receipt);
            }
            catch (Exception)
            {
                // Left for the runner to clean up.
            }
        }
    }

    /// <summary>
    /// The web search row with the engine chosen in settings: DuckDuckGo chosen
    /// through the core, as the settings window will, names it and searches there,
    /// with no network connection open while it is shown; Enter opens its address
    /// (recorded, so no browser starts on the runner) and learns nothing. Then
    /// Bing, written into settings.toml as a person edits it, is followed at once.
    /// </summary>
    private static async Task CheckWebSearchAsync(App app, CheckReport report, Action<string> lookAtNetwork)
    {
        var panel = app.Panel;
        var model = app.Model;
        var opened = new List<Result>();
        App.OpenInstead = opened.Add;
        const string Query = "zzqqxx ferrolight";
        try
        {
            report.Check(app.Core.SetSetting("web.search_engine", "duckduckgo") == SetSettingOutcome.Saved, "DuckDuckGo is chosen as the search engine, in the check's own settings");
            await TypeQueryAsync(app, Query);
            var row = model.Results.LastOrDefault();
            report.Check(row is { Kind: Kind.WebSearch, Note: "DuckDuckGo" } && row.Locator == "https://duckduckgo.com/?q=zzqqxx+ferrolight",
                $"a Query nothing here matches offers to search DuckDuckGo for it ({row?.Note ?? "no row"}: {row?.Locator ?? "-"})");
            lookAtNetwork("with the web search row shown");
            Keyboard.Press(Key.Enter);
            await Task.Delay(Settle);
            report.Check(opened is [{ Kind: Kind.WebSearch } web] && web.Locator == row?.Locator && !panel.IsShown,
                $"Enter opens its address in the browser (recorded, not opened: {opened.FirstOrDefault()?.Locator ?? "nothing"}) and hides the panel");
            report.Check(!app.Core.Search(Query, 5).Any(r => r.Forgettable), "the web search is not an Item: nothing is learned from it");

            // As a person edits settings.toml, which the app follows.
            if (app.Core.SettingsPath is string file && File.Exists(file))
            {
                File.WriteAllText(file, File.ReadAllText(file).Replace("search_engine = \"duckduckgo\"", "search_engine = \"bing\"", StringComparison.Ordinal));
                var followed = await Until(() => app.Core.Search(Query, 5).LastOrDefault() is { Kind: Kind.WebSearch, Note: "Bing" }, TimeSpan.FromSeconds(10));
                report.Check(followed, $"Bing, written into settings.toml, is used at once ({app.Core.Search(Query, 5).LastOrDefault()?.Note ?? "no row"})");
            }
            else
            {
                report.Fail("the check's own settings.toml was not found");
            }
        }
        finally
        {
            App.OpenInstead = null;
            app.Core.SetSetting("web.search_engine", "google");
        }
    }
}
