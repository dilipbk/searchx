using System.Collections.Concurrent;
using System.Diagnostics;
using System.Text;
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
/// removed, the user folder indexed by the core's Windows rules and kept
/// current, file and folder icons, opening a file and a folder with Enter, using
/// no processor while hidden even as apps write in AppData, what is learned from
/// what is chosen and forgetting it, in a data folder of its own, Instant
/// Answers drawn in the field and copied with Enter, the Calculation History,
/// Scopes, the clipboard history recorded and pasted from, Commands, the actions
/// Ctrl+K lists, Ctrl and a number, the web search row with the engine chosen
/// in settings, a Snippet pasted with Enter and its hotkey, and that no network connection was open whenever it looked, with the
/// exchange-rate download turned off; then it turns the download on and sees
/// the rates arrive, shows a mistake in settings.toml and resets it, and checks
/// for updates once — and exits 0 when all pass. First-run setup, the settings
/// window and start at login are checked in SelfCheck.Settings.cs.
/// </summary>
internal static partial class SelfCheck
{
    /// <summary>How long Windows is given to deliver keys and redraw the panel before it is looked at.</summary>
    private static readonly TimeSpan Settle = TimeSpan.FromMilliseconds(500);

    /// <summary>Where each self-check writes start at login, under a key named for its process, never the per-user Run key.</summary>
    internal const string SelfCheckRunKeys = @"Software\Ferrolight Self-Check";

    /// <summary>The report of the self-check running, for notes from helpers that are not handed it.</summary>
    private static CheckReport? s_report;

    public static async Task RunAsync(App app, CheckReport report)
    {
        s_report = report;
        // Said before the app ends of it, as it would leave nothing in the report.
        app.UnhandledException += (_, args) => report.Fail($"the app stopped: {args.Message} {args.Exception}");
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
            FollowKeys(report, panel);

            // As "Check for updates" compares it; the Release workflow checks this line names the release's version.
            report.Note($"version: {App.AppVersion}");
            report.Check(CoreLibrary.AbiVersion == CoreLibrary.ExpectedAbiVersion, $"the core speaks boundary version {CoreLibrary.AbiVersion}");
            report.Check(!panel.IsShown, "the panel starts hidden");
            report.Check(!panel.AppWindow.IsShownInSwitchers, "the panel is left out of the taskbar and Alt+Tab");
            report.Check(WindowStyle.IsToolWindow(panel.Handle), "the panel is a tool window");
            report.Check(presenter.IsAlwaysOnTop, "the panel stays on top");
            report.Check(!presenter.HasTitleBar && !presenter.IsResizable, "the panel has no title bar and keeps its size");
            report.Check(app.Tray.IsAdded, "the notification-area icon was added");
            // Ferrolight's icon (#156): on the exe at every size it carries, on the panel, and the tray glyph for the taskbar as it is.
            var exe = Environment.ProcessPath ?? "";
            int[] iconSizes = [16, 20, 24, 32, 40, 48, 64, 256];
            var carried = iconSizes.Where(size => AppIcon.FromFile(exe, size) is { } icon && icon.Width == size && icon.Bgra.Any(value => value != 0)).ToList();
            report.Check(carried.Count == iconSizes.Length, $"Ferrolight.exe carries its icon, read from the file as Explorer reads it, at {string.Join(", ", carried)} px");
            report.Check(AppIcon.IsSetOn(panel.Handle), "the panel's window has Ferrolight's icon");
            report.Check(app.Tray.Theme == TrayIcon.TaskbarNow(),
                $"the notification area shows the glyph for a {app.Tray.Theme.ToString().ToLowerInvariant()} taskbar, as Windows is set"
                + $" (Windows' mode: {(CommandRunner.SystemUsesLightTheme() is bool systemLight ? systemLight ? "light" : "dark" : "unset")}, contrast theme: {(TrayIcon.ContrastThemeOn() ? "on" : "off")})");
            report.Check(SettingsPages.Items.Count > 0, $"{SettingsPages.Items.Count} Settings pages were handed to the core");

            var found = app.Core.Search("bluetooth", 5);
            report.Check(found.Count > 0 && found[0] is { Name: "Bluetooth & devices", Locator: "ms-settings:bluetooth", Kind: Kind.Settings },
                $"\"bluetooth\" puts Bluetooth & devices first ({(found.Count > 0 ? found[0].Name : "nothing")})");
            // First-run setup shows at launch, the data folder being new; Alt+Space is the hotkey again after it.
            await CheckSetupAsync(app, report);
            LookAtNetwork("after setup");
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

            var typingSeenBefore = panel.TypingSeen;
            Keyboard.Type("bluetooth");
            var typed = await Timed(() => model.Query == "bluetooth", TimeSpan.FromSeconds(3));
            if (!report.Check(typed.Held, $"what is typed goes into the search field (\"{model.Query}\", {typed.Text("after")})"))
            {
                NoteKeyboard(report, panel, "after typing");
            }
            // Noted every time: "typing kept" says the model was drawn before the field reported the typing (#107).
            report.Note($"the search field had seen, before typing: {typingSeenBefore}; after: {panel.TypingSeen}");
            await Task.Delay(Settle);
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
            LookAtNetwork("after the apps");
            await CheckFilesAsync(app, report);
            LookAtNetwork("after the files");
            await CheckIdleAsync(app, report);
            await CheckLearningAsync(app, report);
            await CheckAnswersAsync(app, report);
            await CheckScopesAsync(app, report);
            await CheckClipboardAsync(app, report);
            await CheckCommandsAsync(app, report);
            LookAtNetwork("after the Commands");
            await CheckActionsAsync(app, report);
            LookAtNetwork("after Ctrl+K's actions");
            await CheckRowShortcutsAsync(app, report);
            await CheckWebSearchAsync(app, report, LookAtNetwork);
            await CheckQuicklinksAsync(app, report);
            await CheckItemHotKeysAsync(app, report);
            await CheckSnippetsAsync(app, report);
            await CheckWindowsAsync(app, report);
            await CheckSettingsAsync(app, report);
            LookAtNetwork("at the end");

            var open = looks.Where(look => look.Connections > 0).ToList();
            report.Check(open.Count == 0, open.Count == 0
                ? $"no network connection was open at any of its {looks.Count} looks ({string.Join(", ", looks.Select(look => look.When))})"
                : $"network connections were open {string.Join(", ", open.Select(look => $"{look.When} ({look.Connections})"))}");
            // The one request Ferrolight makes on its own, once it is allowed: last, after the looks.
            await CheckExchangeRatesAsync(app, report);
            await CheckSettingsFileAsync(app, report);
            // The other request, made only when "Check for updates" is chosen (ADR 0006).
            await CheckUpdatesAsync(app, report);
        }
        catch (Exception exception)
        {
            report.Fail($"the self-check stopped: {exception}");
        }

        // The self-check's own Run key, so nothing it wrote is left in the registry.
        RunAtLogin.DeleteKey(SelfCheckRunKeys);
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

    /// <summary>
    /// Instant Answers (#53), typed as a person types: an answer that fits is
    /// drawn in the field after the Query, selected first, with no row of its
    /// own, above a file the Query also finds, made for the check; Down moves
    /// into the rows and Up back to it; Enter copies it, hides the panel and
    /// keeps the calculation, which "Show calculation history" then lists first.
    /// </summary>
    private static async Task CheckAnswersAsync(App app, CheckReport report)
    {
        var panel = app.Panel;
        var model = app.Model;
        const string Query = "120 + 15%";

        // A file the Query finds too, so the answer drawn in the field has a row under it to move to.
        var profile = app.IndexedFolder ?? "";
        var documents = Path.Combine(profile, "Documents");
        var receipt = Path.Combine(Directory.Exists(documents) ? documents : profile, $"{Query} receipt {Environment.ProcessId}.txt");
        try
        {
            File.WriteAllText(receipt, "Ferrolight's self-check");
            var found = await Until(() => app.Core.Search(Query, 10).Any(r => r.Kind == Kind.File && r.Locator == receipt), TimeSpan.FromSeconds(5));
            report.Check(found, $"a file named after the Query is found by it, so the answer has a row under it ({receipt})");

            await ShowInFrontAsync(app);
            Keyboard.Type(Query);
            await Until(() => model.Query == Query, TimeSpan.FromSeconds(3));
            await Task.Delay(Settle);
            report.Check(model.SelectedIndex == 0 && model.Selected is { Kind: Kind.Answer, Name: "138" },
                $"typing \"{Query}\" selects its answer, 138, first ({model.Selected?.Name ?? "nothing"}, typed \"{model.Query}\")");
            report.Check(panel.ShowsAnswerInField && panel.AnswerInField.Answer == "= 138",
                $"the answer is drawn in the field after the Query (\"{model.Query}{InlineAnswer.QueryGap}{panel.AnswerInField.Answer}\")");
            report.Check(model.Results.Count >= 2 && panel.RowCount == model.Results.Count - 1,
                $"the answer drawn in the field has no row ({model.Results.Count} Results, {panel.RowCount} rows)");
            CheckPlace(report, panel, panel.Placement, $"sized for its {panel.RowCount} rows");

            Keyboard.Press(Key.DownArrow);
            await Task.Delay(Settle);
            report.Check(model.SelectedIndex == 1, $"the down arrow moves from the answer to the first row ({model.Selected?.Name ?? "nothing"})");
            Keyboard.Press(Key.UpArrow);
            await Task.Delay(Settle);
            report.Check(model.SelectedIndex == 0 && model.Selected is { Kind: Kind.Answer },
                $"the up arrow moves back to the answer ({model.Selected?.Name ?? "nothing"})");

            Clipboard.CopyText(panel.Handle, "not the answer");
            Keyboard.Press(Key.Enter);
            report.Check(await Until(() => !panel.IsShown, TimeSpan.FromSeconds(2)), "Enter on the answer hides the panel");
            var copied = Clipboard.ReadText(panel.Handle);
            report.Check(copied == "138", $"and puts the answer on the clipboard (\"{copied}\")");
            report.Check(app.CopiedLine?.Shown == "Copied 138", $"and \"Copied 138\" is said where the panel was (\"{app.CopiedLine?.Shown}\")");
            report.Check(app.CopiedLine is { } line && !WindowStyle.IsInFront(Ui.Handle(line)), "without taking the keyboard");
            report.Check(await Until(() => app.CopiedLine?.Shown is null, Tokens.Motion.Message.Shows + TimeSpan.FromSeconds(2)), "and is gone again soon after");
        }
        finally
        {
            if (!await Until(() => TryDelete(receipt), TimeSpan.FromSeconds(5)))
            {
                report.Note($"the file made for the answer's row could not be deleted: {receipt}");
            }
        }

        await ShowInFrontAsync(app, app.ShowCalculationHistory);
        report.Check(panel.IsShown && model.Query == SearchModel.CalculationHistoryQuery,
            $"\"Show calculation history\" shows the panel with = typed (\"{model.Query}\")");
        report.Check(model.Selected is { Kind: Kind.Answer, Name: "138", Lead: "120 + 15% =" },
            $"and lists the calculation just copied first ({model.Selected?.Lead} {model.Selected?.Name})");
        report.Check(!panel.ShowsAnswerInField, "a recalled calculation is a row, not drawn in the field");
        Keyboard.Press(Key.Escape);
        await Task.Delay(Settle);
    }

    /// <summary>
    /// Scopes, Completion and Suggestions (#54), typed and pressed as a person
    /// does: the letters of a Scope's name offer it first, Tab enters it, Esc
    /// goes back to what was typed, and Backspace at the start puts that back
    /// before the words; a Scope named with "/" is entered by a space, which a
    /// second joins; several that fit are offered, and Enter on one enters it; a
    /// path enters none. The Completion of a Query whose first Result was chosen before is
    /// drawn after it, Tab types it, and neither Tab nor Shift+Tab takes the
    /// keyboard out of the field. A past Query is offered as a Suggestion until
    /// the Query History is cleared, as the menu clears it. Shown again within a
    /// minute, a Scope is written out, and typing replaces the whole Query.
    /// </summary>
    private static async Task CheckScopesAsync(App app, CheckReport report)
    {
        var panel = app.Panel;
        var model = app.Model;

        // Shown as after a minute hidden, so nothing typed before is kept.
        async Task ShowEmptyAsync()
        {
            panel.HidePanel();
            await Task.Delay(Settle);
            model.PanelHidden(DateTimeOffset.Now - SearchModel.KeepsQueryFor - TimeSpan.FromSeconds(1));
            await ShowInFrontAsync(app);
        }

        async Task TypeAsync(string text, string query)
        {
            Keyboard.Type(text);
            await Until(() => model.Query == query, TimeSpan.FromSeconds(3));
            await Task.Delay(Settle);
        }

        await ShowEmptyAsync();
        await TypeAsync("clip", "clip");
        report.Check(panel.ChipText.Length == 0 && panel.FieldShows == "clip" && model.Results is [{ Kind: Kind.Scope, Name: "Clipboard history" }, ..],
            $"typing \"clip\" stays in the field and offers Clipboard history first (field \"{panel.FieldShows}\", {string.Join(", ", model.Results.Take(3).Select(r => r.Name))}; \"{model.Selected?.Name}\" selected)");
        Keyboard.Press(Key.Tab);
        await Until(() => panel.ChipText.Length > 0, TimeSpan.FromSeconds(2));
        await Task.Delay(Settle);
        report.Check(panel.ChipText == "Clipboard history" && panel.FieldShows.Length == 0 && panel.SearchFieldHasKeyboard && model.Results.All(r => r.Kind != Kind.Scope),
            $"Tab enters it, empties the field and keeps the keyboard in it (\"{panel.ChipText}\", field \"{panel.FieldShows}\", \"{panel.PlaceholderShown}\")");
        Keyboard.Press(Key.Escape);
        await Until(() => model.Query == "clip", TimeSpan.FromSeconds(2));
        await Task.Delay(Settle);
        report.Check(panel.IsShown && panel.ChipText.Length == 0 && panel.FieldShows == "clip",
            $"Esc goes back to \"clip\" and keeps the panel (\"{panel.ChipText}\", field \"{panel.FieldShows}\")");
        Keyboard.Press(Key.Tab);
        await Until(() => panel.ChipText.Length > 0, TimeSpan.FromSeconds(2));
        await Task.Delay(Settle);
        Keyboard.Press(Key.Backspace);
        await Until(() => model.Query == "clip", TimeSpan.FromSeconds(2));
        await Task.Delay(Settle);
        report.Check(panel.ChipText.Length == 0 && panel.FieldShows == "clip",
            $"Backspace in the empty field puts \"clip\" back too (\"{panel.ChipText}\", field \"{panel.FieldShows}\")");

        await ShowEmptyAsync();
        await TypeAsync("/settings bluetooth", "/settings bluetooth");
        report.Check(panel.ChipText == "Settings pages" && panel.FieldShows == "bluetooth",
            $"typing \"/settings bluetooth\" enters Settings pages before \"bluetooth\" (Scope \"{panel.ChipText}\", field \"{panel.FieldShows}\", Query \"{model.Query}\")");
        report.Check(model.Selected is { Name: "Bluetooth & devices" } && model.Results.All(r => r.Kind == Kind.Settings),
            $"and lists only Settings pages, Bluetooth & devices first ({model.Selected?.Name ?? "nothing"})");
        Keyboard.Press(Key.Home);
        Keyboard.Press(Key.Backspace);
        await Until(() => panel.ChipText.Length == 0, TimeSpan.FromSeconds(2));
        await Task.Delay(Settle);
        report.Check(panel.ChipText.Length == 0 && model.Query == "bluetooth" && panel.FieldShows == "bluetooth",
            $"Home then Backspace leaves the Scope and keeps \"bluetooth\" (Scope \"{panel.ChipText}\", field \"{panel.FieldShows}\", Query \"{model.Query}\")");

        await ShowEmptyAsync();
        await TypeAsync("/f", "/f");
        report.Check(Snapshots.OffersFileAndFolderFirst(model.Results),
            $"\"/f\" offers Files and Folders first ({string.Join(", ", model.Results.Take(3).Select(r => r.Name))})");
        Keyboard.Press(Key.Enter);
        await Until(() => panel.ChipText.Length > 0, TimeSpan.FromSeconds(2));
        await Task.Delay(Settle);
        report.Check(panel.IsShown && panel.ChipText == "Files" && panel.FieldShows.Length == 0 && panel.PlaceholderShown == "Search files",
            $"Enter on Files keeps the panel and enters it, the field empty and saying \"Search files\" (Scope \"{panel.ChipText}\", field \"{panel.FieldShows}\", \"{panel.PlaceholderShown}\")");

        await ShowEmptyAsync();
        await TypeAsync("/usr/local", "/usr/local");
        report.Check(panel.ChipText.Length == 0 && panel.FieldShows == "/usr/local",
            $"a path enters no Scope (Scope \"{panel.ChipText}\", field \"{panel.FieldShows}\")");

        // A second space after the Scope joins the text that names the Scope: the
        // field stays empty and takes what is typed next.
        await ShowEmptyAsync();
        await TypeAsync("/app ", "/app ");
        await TypeAsync(" ", "/app  ");
        report.Check(panel.ChipText == "Apps" && panel.FieldShows.Length == 0,
            $"a second space after \"/app \" keeps Apps entered and the field empty (Scope \"{panel.ChipText}\", field \"{panel.FieldShows}\", Query \"{model.Query}\")");
        await TypeAsync("calc", "/app  calc");
        report.Check(panel.ChipText == "Apps" && panel.FieldShows == "calc",
            $"and \"calc\" typed after it is in the field (Scope \"{panel.ChipText}\", field \"{panel.FieldShows}\", Query \"{model.Query}\")");

        // Bluetooth & devices chosen for "bluet", as Enter records a Pick: "blu" is then completed, and "bluet" suggested.
        var bluetooth = app.Core.Search("bluetooth", 5).FirstOrDefault(r => r.Name == "Bluetooth & devices");
        report.Check(bluetooth is not null && app.Core.RecordPick("bluet", bluetooth), "choosing Bluetooth & devices for \"bluet\" is recorded");
        await ShowEmptyAsync();
        await TypeAsync("blu", "blu");
        await Until(() => panel.CompletionShown.Length > 0, TimeSpan.FromSeconds(2));
        report.Check(panel.CompletionShown == "etooth & devices",
            $"typing \"blu\" draws \"etooth & devices\" after it (\"{panel.CompletionShown}\"; {panel.CompletionPlacement})");
        report.Check(model.Results.Any(r => r is { Kind: Kind.Suggestion, Name: "bluet" }),
            $"and offers the past Query \"bluet\" as a Suggestion ({string.Join(", ", model.Results.Take(4).Select(r => r.Name))})");
        Keyboard.Press(Key.Tab);
        await Until(() => model.Query == "bluetooth & devices", TimeSpan.FromSeconds(2));
        await Task.Delay(Settle);
        report.Check(panel.FieldShows == "bluetooth & devices" && panel.CompletionShown.Length == 0,
            $"Tab types the Completion (field \"{panel.FieldShows}\", still drawn: \"{panel.CompletionShown}\")");
        report.Check(panel.SearchFieldHasKeyboard, "Tab leaves the keyboard in the search field");
        Keyboard.Hold(Key.Shift);
        Keyboard.Press(Key.Tab);
        Keyboard.Release(Key.Shift);
        await Task.Delay(Settle);
        report.Check(panel.SearchFieldHasKeyboard && model.Query == "bluetooth & devices",
            $"Shift+Tab with no Completion changes nothing and leaves the keyboard in the field (\"{model.Query}\")");

        // As "Pause query history" and "Clear query history" in the menu do.
        report.Check(model.SetQueryHistoryPaused(true) && model.QueryHistoryPaused, "\"Pause query history\" pauses it");
        await ShowEmptyAsync();
        await TypeAsync("blu", "blu");
        report.Check(model.ClearQueryHistory() && !model.Results.Any(r => r.Kind == Kind.Suggestion),
            $"\"Clear query history\" takes the past Query off the list at once ({string.Join(", ", model.Results.Take(4).Select(r => r.Name))})");
        report.Check(model.SetQueryHistoryPaused(false) && !model.QueryHistoryPaused, "and it can be taken up again");

        await ShowEmptyAsync();
        await TypeAsync("/settings blue", "/settings blue");
        panel.HidePanel();
        await Task.Delay(Settle);
        await ShowInFrontAsync(app);
        report.Check(panel.ChipText.Length == 0 && panel.FieldShows == "/settings blue",
            $"shown again within a minute, the whole Query is written out with no Scope before it (Scope \"{panel.ChipText}\", field \"{panel.FieldShows}\")");
        await TypeAsync("calc", "calc");
        report.Check(model.Query == "calc" && panel.ChipText.Length == 0, $"and typing replaces all of it (\"{model.Query}\")");
        Keyboard.Press(Key.Escape);
        await Task.Delay(Settle);
    }

    /// <summary>
    /// The clipboard history (#55), as a person uses it: off at first, its Notice
    /// says where to turn it on; turned on, as the menu does, it keeps its key
    /// protected in the data folder, records text, rich text, a bitmap and files
    /// copied in another app, refuses what a password manager conceals, and lists
    /// the newest first. Enter pastes an entry into the window that was in front
    /// as plain text, and Alt+Enter with its formatting; Ctrl+P pins one first and
    /// Ctrl+Delete deletes one. Paused, it records nothing, and it is still paused,
    /// its entries still there, when turned off and on again, which reads its key back.
    /// </summary>
    private static async Task CheckClipboardAsync(App app, CheckReport report)
    {
        var panel = app.Panel;
        var model = app.Model;
        report.Check(!app.KeepsClipboardHistory && !app.ClipboardIsOpen, "the clipboard history is off until it is turned on");
        model.ShowClipboardHistory();
        report.Check(model.Results is [{ Name: "Clipboard history is off", Note: var how }] && how.Contains("notification area", StringComparison.Ordinal),
            $"while it is off, /clipboard says where to turn it on ({string.Join(", ", model.Results.Select(r => r.Name))})");

        app.SetKeepClipboardHistory(true);
        await app.ClipboardOpened;
        if (!report.Check(app.ClipboardIsOpen, $"\"Keep clipboard history\" opens it ({app.ClipboardMenu.Problem ?? "no problem"})"))
        {
            return;
        }
        var keyFile = Path.Combine(app.DataFolder!, ClipboardKeyFile.FileName);
        report.Check(File.Exists(keyFile) && new FileInfo(keyFile).Length > CoreLibrary.ClipboardKeyLength,
            "its key is kept in the data folder, protected for the person, not as it is");

        var outcomes = new ConcurrentQueue<RecordClipboardOutcome>();
        void Recorded(RecordClipboardOutcome outcome) => outcomes.Enqueue(outcome);
        app.ClipboardRecorded += Recorded;
        var file = Path.Combine(Path.GetTempPath(), $"Ferrolight copied file {Environment.ProcessId}.txt");
        try
        {
            File.WriteAllText(file, "Ferrolight's self-check");

            // Put on the clipboard as another app puts it, then handed to the core.
            async Task<RecordClipboardOutcome?> CopyAsync(string what, IReadOnlyList<(string Format, byte[] Data)> forms)
            {
                var before = outcomes.Count;
                var put = ClipboardContent.PutAsAnotherApp(panel.Handle, forms);
                if (!report.Check(put == CopyOutcome.Copied, $"{what} is put on the clipboard ({put})"))
                {
                    return null;
                }
                return await Until(() => outcomes.Count > before, TimeSpan.FromSeconds(5)) ? outcomes.ElementAt(before) : null;
            }
            static byte[] Text(string text) => Encoding.Unicode.GetBytes(text + "\0");

            const string Plain = "Ferrolight plain text", Bold = "Ferrolight bold text";
            var copies = new (string What, (string, byte[])[] Forms, RecordClipboardOutcome Expected)[]
            {
                ("text", [(ClipboardFormatNames.UnicodeText, Text(Plain))], RecordClipboardOutcome.Added),
                ("rich text", [
                    (ClipboardFormatNames.UnicodeText, Text(Bold)),
                    (ClipboardFormatNames.Html, Encoding.UTF8.GetBytes($"Version:0.9\r\nStartHTML:0\r\n<b>{Bold}</b>\0")),
                    (ClipboardFormatNames.Rtf, Encoding.ASCII.GetBytes($@"{{\rtf1\ansi\b {Bold}\b0}}" + "\0")),
                ], RecordClipboardOutcome.Added),
                ("a bitmap", [(ClipboardFormatNames.Dib, ClipboardImages.DibFromBgra(4, 3, Enumerable.Repeat((byte)0x80, 4 * 3 * 4).ToArray()))], RecordClipboardOutcome.Added),
                ("a file", [(ClipboardFormatNames.Hdrop, ClipboardWriting.DropFiles(new[] { file }))], RecordClipboardOutcome.Added),
                ("a password, as a password manager marks it", [
                    (ClipboardFormatNames.UnicodeText, Text("hunter2")),
                    (ClipboardFormatNames.ExcludeFromMonitoring, [0]),
                ], RecordClipboardOutcome.Concealed),
            };
            foreach (var (what, forms, expected) in copies)
            {
                var outcome = await CopyAsync(what, forms);
                report.Check(outcome == expected, $"{what} copied is {(expected == RecordClipboardOutcome.Added ? "recorded" : "not recorded")} ({outcome?.ToString() ?? "never handed to the core"})");
            }

            model.ShowClipboardHistory();
            var listed = model.Results.Select(r => r.Entry?.Content).ToArray();
            report.Check(listed.SequenceEqual(new ContentKind?[] { ContentKind.Files, ContentKind.Image, ContentKind.RichText, ContentKind.Text }),
                $"/clipboard lists the four copies kept, the newest first ({string.Join(", ", model.Results.Select(r => r.Name))})");
            report.Check(model.Results.Count > 1 && model.Results[0].Name.Contains(Path.GetFileName(file), StringComparison.Ordinal)
                    && model.Results[1].Name == "Image 4 × 3",
                "the file is listed by its name, and the bitmap, kept as a PNG, by its size");
            report.Note($"the copies were said to come from: {string.Join(", ", model.Results.Select(r => r.Entry?.SourceApp is { Length: > 0 } source ? source : "no app").Distinct())}");

            // Pasted into a rich edit window, which is in front when the panel is shown. Made while the
            // panel is in front, so Windows lets it come in front of it, and Ferrolight bring it back later.
            await ShowInFrontAsync(app, app.ShowClipboardHistory);
            using var target = new PasteTarget("Ferrolight self-check paste target");
            if (report.Check(target.Handle != 0, "a rich edit window is made to paste into"))
            {
                async Task<bool> PasteAsync(bool keepFormatting)
                {
                    target.Clear();
                    var cleared = target.Text;
                    ForegroundApp.BringToFront(target.Handle);
                    if (!await Until(() => ForegroundApp.Window == target.Handle, TimeSpan.FromSeconds(2)))
                    {
                        report.Note($"the rich edit window did not come in front before pasting ({TopWindows.Title(ForegroundApp.Window)} was)");
                    }
                    await ShowInFrontAsync(app, app.ShowClipboardHistory, over: target.Handle);
                    var shownOver = panel.ShownOver == target.Handle ? "the rich edit window" : TopWindows.Title(panel.ShownOver);
                    // The rich text, third.
                    Keyboard.Press(Key.DownArrow);
                    Keyboard.Press(Key.DownArrow);
                    await Task.Delay(Settle);
                    if (keepFormatting)
                    {
                        Keyboard.Hold(Key.Alt);
                        Keyboard.Press(Key.Enter);
                        Keyboard.Release(Key.Alt);
                    }
                    else
                    {
                        Keyboard.Press(Key.Enter);
                    }
                    var pasted = await Until(() => target.Text.Trim() == Bold, TimeSpan.FromSeconds(3));
                    report.Note($"{(keepFormatting ? "Alt+Enter" : "Enter")}: the window held \"{cleared}\" once emptied; the panel, shown over {shownOver}, read Enter as {panel.LastEnterKey} and is {(panel.IsShown ? "shown" : "hidden")}; "
                        + $"the clipboard then held {string.Join(", ", ClipboardContent.FormatNames(panel.Handle))}");
                    return pasted;
                }
                report.Check(await PasteAsync(keepFormatting: false) && !target.AllBold && !panel.IsShown,
                    $"Enter hides the panel and pastes the rich text into the window in front, as plain text (\"{target.Text.Trim()}\", {(target.AllBold ? "bold" : "not bold")}, {app.LastPasteNotice?.Text ?? "no notification"})");
                report.Check(await PasteAsync(keepFormatting: true) && target.AllBold,
                    $"Alt+Enter pastes it with its formatting (\"{target.Text.Trim()}\", {(target.AllBold ? "bold" : "not bold")}, {app.LastPasteNotice?.Text ?? "no notification"})");
                report.Check(outcomes.Count == copies.Length, $"what Ferrolight pastes is not recorded again ({outcomes.Count} copies handed to the core)");
            }

            // The oldest, the plain text, pinned with Ctrl+P: listed first.
            await ShowInFrontAsync(app, app.ShowClipboardHistory);
            for (var i = 0; i < 3; i++)
            {
                Keyboard.Press(Key.DownArrow);
            }
            await Task.Delay(Settle);
            Keyboard.Hold(Key.Control);
            Keyboard.Press(Key.P);
            Keyboard.Release(Key.Control);
            await Until(() => model.Results.FirstOrDefault()?.Entry?.Pinned == true, TimeSpan.FromSeconds(2));
            report.Check(model.Results is [{ Name: Plain, Entry.Pinned: true }, ..] && model.SelectedIndex == 0,
                $"Ctrl+P pins the selected entry, listed first and still selected ({model.Results.FirstOrDefault()?.Name}, row {(model.SelectedIndex ?? -1) + 1})");

            // The file, now second, deleted with Ctrl+Delete.
            Keyboard.Press(Key.DownArrow);
            await Task.Delay(Settle);
            Keyboard.Hold(Key.Control);
            Keyboard.Press(Key.Delete);
            Keyboard.Release(Key.Control);
            await Until(() => model.Results.All(r => r.Entry?.Content != ContentKind.Files), TimeSpan.FromSeconds(2));
            report.Check(model.Results.Count == 3 && model.Results.All(r => r.Entry?.Content != ContentKind.Files),
                $"Ctrl+Delete deletes the selected entry ({string.Join(", ", model.Results.Select(r => r.Name))})");
            report.Check(panel.FieldNoteShown == SearchField.UndoOffer, $"and the field says how to undo it (\"{panel.FieldNoteShown}\")");
            Keyboard.Hold(Key.Control);
            Keyboard.Press(Key.Z);
            Keyboard.Release(Key.Control);
            await Until(() => model.Results.Count == 4, TimeSpan.FromSeconds(2));
            report.Check(model.Results.Count == 4 && model.SelectedIndex == 1 && model.Selected?.Entry?.Content == ContentKind.Files && panel.FieldNoteShown.Length == 0,
                $"Ctrl+Z puts it back where it was, selected ({string.Join(", ", model.Results.Select(r => r.Name))})");
            Keyboard.Hold(Key.Control);
            Keyboard.Press(Key.Delete);
            Keyboard.Release(Key.Control);
            await Until(() => model.Results.Count == 3, TimeSpan.FromSeconds(2));
            report.Check(await Until(() => panel.FieldNoteShown.Length == 0, Tokens.Motion.Message.Reads + TimeSpan.FromSeconds(2)) && !model.UndoDelete(),
                "deleted again, the offer to undo it goes away after a few seconds");
            Keyboard.Press(Key.Escape);
            await Task.Delay(Settle);

            // Paused, as the menu pauses it: a copy is not recorded, and it stays paused when opened again.
            app.SetClipboardPaused(true);
            report.Check(model.ClipboardPaused && app.ClipboardMenu.Paused, "\"Pause clipboard history\" pauses it");
            var paused = await CopyAsync("text copied while paused", new[] { (ClipboardFormatNames.UnicodeText, Text("Ferrolight paused copy")) });
            report.Check(paused == RecordClipboardOutcome.Paused, $"and a copy is then not recorded ({paused?.ToString() ?? "never handed to the core"})");

            app.SetKeepClipboardHistory(false);
            model.ShowClipboardHistory();
            report.Check(!app.ClipboardIsOpen && model.Results is [{ Name: "Clipboard history is off" }],
                "turned off, it is closed and /clipboard says it is off");
            app.SetKeepClipboardHistory(true);
            await app.ClipboardOpened;
            model.ShowClipboardHistory();
            report.Check(app.ClipboardIsOpen && model.ClipboardPaused && model.Results.Count == 3,
                $"turned on again, its key is read back: it is still paused and lists its {model.Results.Count} entries");
            app.SetClipboardPaused(false);
            report.Check(!model.ClipboardPaused, "and it can be resumed");
        }
        finally
        {
            app.ClipboardRecorded -= Recorded;
            app.SetKeepClipboardHistory(false);
            if (!TryDelete(file))
            {
                report.Note($"the file made to be copied could not be deleted: {file}");
            }
        }
    }

    /// <summary>
    /// The exchange-rate download (ADR 0006): turned off for the self-check, the
    /// rates are not due, so nothing was asked for; turned on, as the menu does,
    /// they are downloaded at once and converted with. If they do not arrive, the
    /// check fails, saying why the download failed when it did: a conversion
    /// never checked is not a pass.
    /// </summary>
    private static async Task CheckExchangeRatesAsync(App app, CheckReport report)
    {
        var core = app.Core;
        report.Check(!app.DownloadExchangeRates && !core.ExchangeRatesDue(),
            "with \"Download exchange rates\" off, the rates are not due, so they were never asked for");
        var download = app.SetDownloadExchangeRates(true);
        report.Check(app.DownloadExchangeRates, "\"Download exchange rates\" turns the download on");
        if (!report.Check(download is not null, "turned on, the rates are downloaded at once, being due"))
        {
            return;
        }
        var clock = Stopwatch.StartNew();
        await Task.WhenAny(download!, Task.Delay(TimeSpan.FromSeconds(45)));
        if (!core.ExchangeRatesDue())
        {
            var converted = core.Search("100 usd in eur", 5).FirstOrDefault();
            report.Check(converted is { Kind: Kind.Answer },
                $"the rates arrived after {clock.Elapsed.TotalSeconds:0.0} s, and \"100 usd in eur\" is answered ({converted?.Name ?? "nothing"}{(converted?.Note is { Length: > 0 } note ? $", {note}" : "")})");
        }
        else if (app.ExchangeRatesProblem is string problem)
        {
            report.Fail($"the exchange rates were asked for but did not arrive, so currency conversions could not be checked: {problem}");
        }
        else
        {
            report.Fail($"the exchange rates neither arrived nor failed within {clock.Elapsed.TotalSeconds:0} s");
        }
    }

    /// <summary>
    /// Keeps a trail of the keys sent and the keys the panel read, with where the
    /// keys went and the modifiers held, and the panel's window activated and
    /// deactivated; under each failed check, notes what was added to it since the
    /// last (#121). Before each key is sent, brings the panel back in front if it is
    /// shown and another app's window has come in front of it, noting which.
    /// </summary>
    private static void FollowKeys(CheckReport report, PanelWindow panel)
    {
        var trail = new KeyTrail(capacity: 40);
        var clock = Stopwatch.StartNew();
        Keyboard.Sent += sent => trail.Add(clock.Elapsed,
            $"sent {sent}; {KeyboardFocus.Describe(panel.Handle)}; held: {Keyboard.HeldNow()} to Windows");
        panel.KeyRead += read => trail.Add(clock.Elapsed, read);
        panel.Activated += (_, args) => trail.Add(clock.Elapsed, $"the panel's window was {(args.WindowActivationState == WindowActivationState.Deactivated ? "deactivated" : "activated")}");
        // Before each key: another app's window may have come in front of the panel shown since
        // the last one, as the runner's console does after a window closes or the theme changes.
        // Keys are also sent from other threads, such as the one answering a question while the
        // panel's thread waits on it, so this asks Windows only, never WinUI.
        Keyboard.BeforeSending = () =>
        {
            if (!WindowStyle.IsVisible(panel.Handle) || WindowStyle.IsInFront(panel.Handle) || Foreground.ProcessId == Environment.ProcessId)
            {
                return;
            }
            var front = KeyboardFocus.Describe(panel.Handle);
            Keyboard.NudgePointer();
            var back = WindowStyle.BringToFront(panel.Handle);
            trail.Add(clock.Elapsed, $"before sending keys, another app was in front of the panel ({front}); brought back: {(back ? "yes" : "no")}");
            report.Note($"before sending keys, another app was in front of the panel ({front}); brought back: {(back ? "yes" : "no")}");
        };
        report.Failed += () =>
        {
            var lines = trail.TakeNew();
            report.Note(lines.Count == 0 ? "keys since the last failure: none sent or read" : "keys since the last failure, the newest 40 at most:");
            foreach (var line in lines)
            {
                report.Note("  " + line);
            }
        };
    }

    /// <summary>
    /// Shows the panel with <paramref name="show"/> (as the hotkey does, when not
    /// given) and makes sure it is in front, so what is typed next goes to it.
    /// Another window can come in front meanwhile: on the ARM64 runner, Windows
    /// Terminal did, a second after dark mode was turned off, and the name typed
    /// next went to it (#121). Then it is noted, and the panel shown again, after
    /// input of the self-check's own, which lets Windows bring it in front; up to
    /// three times. The panel, shown again, takes the window then in front as the
    /// one it is shown over, which Enter pastes into; so when it is to be shown
    /// over <paramref name="over"/>, that window is brought back in front first.
    /// </summary>
    private static async Task ShowInFrontAsync(App app, Action? show = null, nint over = 0)
    {
        show ??= app.Panel.ShowPanel;
        show();
        await Task.Delay(Settle);
        await KeepInFrontAsync(app, show, over);
    }

    /// <summary>
    /// If another window has come in front of the panel since it was shown, notes
    /// which, and shows the panel again with <paramref name="show"/> (as the hotkey
    /// does, when not given), which keeps what was typed; up to three times.
    /// </summary>
    private static async Task KeepInFrontAsync(App app, Action? show = null, nint over = 0)
    {
        var panel = app.Panel;
        show ??= panel.ShowPanel;
        for (var tries = 1; tries <= 3 && !(panel.IsShown && WindowStyle.IsInFront(panel.Handle)); tries++)
        {
            s_report?.Note($"the panel, shown, was not in front ({KeyboardFocus.Describe(panel.Handle)}), so it is shown again ({tries} of 3)");
            Keyboard.NudgePointer();
            if (over != 0)
            {
                ForegroundApp.BringToFront(over);
                var back = await Until(() => ForegroundApp.Window == over, TimeSpan.FromSeconds(2));
                s_report?.Note($"the window it is shown over was brought back in front first: {(back ? "yes" : $"no, {TopWindows.Title(ForegroundApp.Window)} was")}");
            }
            show();
            await Task.Delay(Settle);
        }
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

    /// <summary>How long a shortcut added to or removed from the Start menu is given to be listed, or no longer: past the app list's readings after a change.</summary>
    private static readonly TimeSpan ListingLimit = TimeSpan.FromMilliseconds(AppWatcher.RereadDelays.Sum() + 5000);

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

        // One app and three files and folders were opened above, so Affinity could now put files first, and the
        // drives hold many named "network" or "blu…". Another app chosen keeps Settings pages above them, as on the first day.
        var notepad = core.Search("Notepad", 5).FirstOrDefault(r => r.Kind == Kind.App);
        report.Check(notepad is not null && core.RecordPick("Notepad", notepad) && core.RecordPick("Notepad", notepad), "choosing Notepad twice more is recorded");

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

        await ShowInFrontAsync(app);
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
        await ShowInFrontAsync(app);
        report.Check(model.Query == "network", $"reopened within a minute, the Query is still there (\"{model.Query}\")");
        report.Check(model.Results.Count > 0 && model.Results[0].IsSame(picked) && model.Results[0].Forgettable,
            $"and asked for again, so {picked.Name}, chosen while hidden, is first and can be forgotten ({(model.Results.Count > 0 ? model.Results[0].Name : "nothing")} first)");
        Keyboard.Press(Key.Escape);
        await Task.Delay(Settle);

        // As if a minute had passed since the panel was hidden.
        model.PanelHidden(DateTimeOffset.Now - SearchModel.KeepsQueryFor - TimeSpan.FromSeconds(1));
        await ShowInFrontAsync(app);
        report.Check(model.Query.Length == 0, $"reopened after a minute, nothing is typed (\"{model.Query}\")");
        var shown = string.Join(", ", model.Results.Take(5).Select(r => r.Name));
        var at = model.Results.ToList().FindIndex(r => r.IsSame(picked));
        var opened = model.Results.Count(r => r.Forgettable);
        report.Check(at >= 0 && model.Results[at].Forgettable,
            $"with nothing typed, {picked.Name}, opened before, is listed and can be forgotten (listed: {shown})");
        report.Check(opened >= 2, $"with nothing typed, more than one thing opened before is listed, so holding the key down could forget more than one ({opened})");
        report.Check(model.SelectedIndex is null, $"with nothing typed, nothing is selected until the down arrow selects the first ({(model.Selected is { } selected ? $"{selected.Name} selected" : "none selected")})");
        // The first press selects the first row.
        for (var i = 0; i <= at; i++)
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
        var (seen, answered, account) = await AskToForgetAsync(app, forget: false, report);
        report.Check(seen, $"\"Forget what Ferrolight learned…\" asks first ({account})");
        report.Check(answered, $"Enter answers the question at once ({account})");
        var kept = core.Search("network", 10);
        report.Check(kept.Count > 0 && kept[0].IsSame(picked), $"Enter, with Cancel chosen, forgets nothing ({(kept.Count > 0 ? kept[0].Name : "nothing")} first for \"network\")");

        (seen, answered, account) = await AskToForgetAsync(app, forget: true, report);
        report.Check(seen && answered, $"its Forget button answers the question ({account})");
        var stillListed = core.Search("", 20).Where(r => r.Kind is Kind.App or Kind.File or Kind.Folder or Kind.Settings).Select(r => r.Name).ToList();
        report.Check(stillListed.Count == 0, $"after forgetting everything, nothing is listed with nothing typed ({(stillListed.Count == 0 ? "none" : string.Join(", ", stillListed.Take(5)))})");
        var again = core.Search("network", 10);
        report.Check(again.Count > 0 && again[0].IsSame(listed[0]), $"and \"network\" ranks as on the first day ({(again.Count > 0 ? again[0].Name : "nothing")} first)");
    }

    /// <summary>
    /// Chooses "Forget what Ferrolight learned…", whose question holds this
    /// thread until it is answered, while another thread answers it: with its
    /// Forget button, or with Enter, which answers whatever is chosen. That
    /// thread looks for the question by this thread, not by what is in front,
    /// until the menu's choice returns, and closes it, as Cancel, if it shows
    /// late or the answer does not take, so the check goes on. Should the
    /// choice still not return, the check fails and the self-check ends
    /// at once, rather than wait for CI's six-minute limit. Whether the question
    /// was seen, whether it went away as answered, and what happened to it.
    /// </summary>
    private static async Task<(bool Seen, bool Answered, string Account)> AskToForgetAsync(App app, bool forget, CheckReport report)
    {
        var thread = Foreground.CurrentThreadId;
        using var returned = new ManualResetEventSlim();
        var watching = Task.Run(async () =>
        {
            var watch = new QuestionWatch();
            var clock = Stopwatch.StartNew();
            var front = "";
            while (true)
            {
                var hasReturned = returned.IsSet;
                var open = OpenDialogs.FindOn(thread);
                var step = watch.Next(clock.Elapsed, open, hasReturned);
                if (step == QuestionStep.Answer)
                {
                    if (forget)
                    {
                        OpenDialogs.Press(watch.Handle, ConfirmBox.DoButton);
                    }
                    else
                    {
                        WindowStyle.BringToFront(watch.Handle);
                        front = KeyboardFocus.Describe(nint.Zero);
                        Keyboard.Press(Key.Enter);
                    }
                }
                else if (step == QuestionStep.Close)
                {
                    OpenDialogs.Close(watch.Handle);
                }
                if (watch.Finished)
                {
                    break;
                }
                await Task.Delay(100);
            }
            var account = watch.Answered ? watch.Account : $"{watch.Account}; {OpenDialogs.DescribeOn(thread)}";
            if (!watch.Answered && front.Length > 0)
            {
                account += $"; as Enter was pressed, {front}";
            }
            if (watch.GaveUp)
            {
                // This thread is still held by the question: nothing after it can run.
                report.Fail($"\"Forget what Ferrolight learned…\" returns once its question is answered or closed ({account}; now {KeyboardFocus.Describe(nint.Zero)})");
                report.WriteAndExit();
            }
            return (watch.Seen, watch.Answered, account);
        });
        app.ForgetLearned();
        returned.Set();
        return await watching;
    }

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
        await CheckIconAsync(app, report, IconKey.App(found.Locator), "its icon");

        var running = Process.GetProcessesByName(process).Select(p => p.Id).ToHashSet();
        await ShowInFrontAsync(app);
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
            Shortcuts.Create(shortcut, program);
            // Windows lists a new shortcut on its own schedule: on the ARM64 runner, at times after more than 5 s (#121).
            var appeared = await Timed(Listed, ListingLimit);
            report.Check(appeared.Held, $"a shortcut added to the Start menu is found as an app ({appeared.Text()}{(appeared.Held ? $", {app.Apps.Readings} readings in all" : "")})");
            File.Delete(shortcut);
            var gone = await Timed(() => !Listed(), ListingLimit);
            report.Check(appeared.Held && gone.Held, $"the shortcut removed is no longer found ({(appeared.Held ? gone.Text("still there after") : "it was never found")})");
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

    }

    /// <summary>Fetches the icon for <paramref name="key"/> at the monitor's size and checks it is square at that size and not blank.</summary>
    private static async Task CheckIconAsync(App app, CheckReport report, IconKey key, string what)
    {
        var (_, scale) = Monitors.UnderPointer();
        var size = IconSize.For(scale);
        app.Icons.Request(key, size);
        IconImage? icon = null;
        await Until(() => app.Icons.TryGet(key, size, out icon), TimeSpan.FromSeconds(10));
        report.Check(icon is not null && icon.Width == size && icon.Height == size && !IconPixels.IsBlank(icon.Bgra),
            $"{what} was fetched at {size}×{size} pixels and is not blank ({(icon is null ? "none" : $"{icon.Width}×{icon.Height}")})");
    }

    /// <summary>
    /// The user folder, indexed by the core as the app started: it is read and
    /// then watched; what the core's Windows rules leave out is not found; files
    /// made, renamed and deleted are followed; nothing written in AppData is
    /// found; the index is saved in the data folder; icons of a file type, the
    /// folder and the person's own Documents are fetched; and Enter opens a file
    /// in its app and a folder in Explorer.
    /// </summary>
    private static async Task CheckFilesAsync(App app, CheckReport report)
    {
        var core = app.Core;
        var profile = app.IndexedFolder ?? "";
        report.Note($"user folder: {profile}; data folder: {app.DataFolder}; temporary folder: {Path.GetTempPath()}");
        var reported = await Timed(() => app.Indexing is not null, TimeSpan.FromSeconds(30));
        if (!report.Check(app.Indexing == IndexFolderOutcome.Started, $"indexing the user folder started ({app.Indexing?.ToString() ?? reported.Text()})"))
        {
            return;
        }
        // A GitHub PC's drives hold some 400,000 files and folders, on a slow disk not read before.
        var caughtUp = await Timed(() => core.IndexStatus().State == IndexState.Watching, TimeSpan.FromSeconds(420));
        var status = core.IndexStatus();
        report.Check(caughtUp.Held, $"the user folder and the built-in drives were read and are watched ({caughtUp.Text($"still {status.State} after")}): "
            + $"{status.Files:N0} files and {status.Folders:N0} folders, {status.UnreadableFolders} folders unreadable, {status.NonUnicodeNames} names not Unicode, saved index loaded: {(status.LoadedSavedIndex ? "yes" : "no")}");
        report.Check(app.IndexLine.EndsWith(" indexed", StringComparison.Ordinal), $"the menu says \"{app.IndexLine}\"");

        await CheckDrivesAsync(report, core, profile);

        // The core's Windows rules, on the real user folder: what is found elsewhere on the drives is not looked at.
        const int All = 100_000;
        bool InProfile(Result r) => r.Locator.StartsWith(profile + Path.DirectorySeparatorChar, StringComparison.OrdinalIgnoreCase);
        var appData = Path.Combine(profile, "AppData");
        var inAppData = appData + Path.DirectorySeparatorChar;
        report.Check(core.Search("AppData", All).Any(r => r.Kind == Kind.Folder && r.Locator == appData), $"AppData is found as a folder ({appData})");
        var fromAppData = new[] { "AppData", "Roaming", "Local", "Temp", "Microsoft", "Packages" }
            .SelectMany(query => core.Search(query, All))
            .Where(r => r.Locator.StartsWith(inAppData, StringComparison.OrdinalIgnoreCase))
            .Select(r => r.Locator)
            .Distinct()
            .ToList();
        report.Check(fromAppData.Count == 0, $"nothing inside AppData is found ({(fromAppData.Count == 0 ? "none" : string.Join(", ", fromAppData.Take(5)))})");
        foreach (var name in new[] { "NTUSER.DAT", "desktop.ini", "Application Data", "My Documents", "Local Settings" })
        {
            var left = core.Search(name, All).Where(r => InProfile(r) && r.Name.StartsWith(name, StringComparison.OrdinalIgnoreCase)).Select(r => r.Locator).ToList();
            report.Check(left.Count == 0, $"\"{name}\", which Windows marks Hidden or System, is not found ({(left.Count == 0 ? "none" : string.Join(", ", left.Take(3)))})");
        }
        var documents = Path.Combine(profile, "Documents");
        if (Directory.Exists(documents))
        {
            var found = core.Search("Documents", All).Count(r => InProfile(r) && r.Kind == Kind.Folder && r.Name == "Documents");
            report.Check(found == 1, $"Documents is found once, not again through the old My Documents junction ({found} found)");
        }

        // The index is saved in the data folder once it has caught up.
        var saved = app.DataFolder is string data ? Path.Combine(data, "file-index.bin") : "";
        report.Check(await Until(() => File.Exists(saved), TimeSpan.FromSeconds(30)), $"the index was saved ({saved})");

        // Files made, renamed and deleted are followed.
        var place = Directory.Exists(documents) ? documents : profile;
        var tag = $"{Environment.ProcessId}";
        var folder = Path.Combine(place, $"Ferrolight check {tag}");
        bool Found(string name, Kind kind, string path) => core.Search(name, 20).Any(r => r.Kind == kind && r.Locator == path);
        try
        {
            Directory.CreateDirectory(folder);
            var needle = Path.Combine(folder, $"ferrolight needle {tag}.txt");
            File.WriteAllText(needle, "Ferrolight's self-check");
            var made = await Timed(() => Found($"ferrolight needle {tag}", Kind.File, needle) && Found($"Ferrolight check {tag}", Kind.Folder, folder), TimeSpan.FromSeconds(5));
            report.Check(made.Held, $"a folder and a file made in {place} are found ({made.Text()})");
            var renamed = Path.Combine(folder, $"ferrolight renamed {tag}.txt");
            File.Move(needle, renamed);
            var moved = await Timed(() => Found($"ferrolight renamed {tag}", Kind.File, renamed) && !Found($"ferrolight needle {tag}", Kind.File, needle), TimeSpan.FromSeconds(5));
            report.Check(moved.Held, $"the file renamed is found by its new name only ({moved.Text()})");

            // Enter on the file opens it in its app.
            await CheckOpensAsync(app, report, $"ferrolight renamed {tag}", renamed, Kind.File);

            // An app that opened it can hold it a moment after it ends.
            var freed = await Until(() => TryDelete(renamed), TimeSpan.FromSeconds(10));
            report.Check(freed, $"the file opened could be deleted once its app had ended{(freed ? "" : ": still in use after 10 s")}");
            var deleted = await Timed(() => !Found($"ferrolight renamed {tag}", Kind.File, renamed), TimeSpan.FromSeconds(5));
            report.Check(deleted.Held, $"the file deleted is no longer found ({deleted.Text("still there after")})");

            // Enter on the folder opens it in Explorer.
            await CheckOpensAsync(app, report, $"Ferrolight check {tag}", folder, Kind.Folder);

            await CheckLongPathAsync(app, report, folder, tag);

            var gone = Opener.OpenPath(Path.Combine(folder, "never there.txt"));
            report.Check(gone == Opener.Gone, $"a path that is no longer there is not handed to Windows, so no error box opens (returned {gone})");
        }
        finally
        {
            try
            {
                Directory.Delete(folder, recursive: true);
            }
            catch (Exception)
            {
                // Left for the runner to clean up.
            }
        }

        // What apps write in AppData, here the temporary folder, is never found. A file made after it in
        // the user folder is waited for, so a slow index cannot pass for one that leaves AppData out.
        var temporary = Path.Combine(Path.GetTempPath(), $"ferrolight temporary {tag}.txt");
        var after = Path.Combine(place, $"ferrolight after temporary {tag}.txt");
        try
        {
            File.WriteAllText(temporary, "");
            File.WriteAllText(after, "");
            var laterFound = await Timed(() => Found($"ferrolight after temporary {tag}", Kind.File, after), TimeSpan.FromSeconds(5));
            report.Check(laterFound.Held, $"a file made in {place} after one in the temporary folder is found ({laterFound.Text()})");
            // By its path: the later file's name holds every word of the query too.
            var leaked = core.Search($"ferrolight temporary {tag}", 10).Where(r => r.Locator.StartsWith(inAppData, StringComparison.OrdinalIgnoreCase)).Select(r => r.Locator).ToList();
            report.Check(laterFound.Held && leaked.Count == 0, $"a file written in the temporary folder, inside AppData, is not found once a later one is ({temporary}{(leaked.Count == 0 ? "" : $"; found {string.Join(", ", leaked)}")})");
        }
        finally
        {
            File.Delete(temporary);
            File.Delete(after);
        }

        // Icons of a file type, the folder, and the person's own Documents.
        await CheckIconAsync(app, report, IconKey.FileType(".txt"), "the icon of text files");
        await CheckIconAsync(app, report, IconKey.Folder, "the folder icon");
        if (KnownFolders.WithOwnIcons().FirstOrDefault(path => path.EndsWith(@"\Documents", StringComparison.OrdinalIgnoreCase)) is string own)
        {
            await CheckIconAsync(app, report, IconKey.OwnIcon(own), $"the icon of {own}");
        }
        LogIndexed(report, core);
    }

    /// <summary>
    /// The PC's built-in drives, indexed with the user folder: a folder made at the
    /// top of each, and a picture put in it, are found, and nothing in Windows' own
    /// folder or another person's is.
    /// </summary>
    private static async Task CheckDrivesAsync(CheckReport report, CoreLibrary core, string profile)
    {
        var drives = BuiltInDrives.Folders().ToArray();
        report.Check(drives.Length > 0, $"the built-in drives are {string.Join(", ", drives)}, of {string.Join(", ", DriveInfo.GetDrives().Select(drive => $"{drive.Name} ({drive.DriveType})"))}");
        foreach (var drive in drives)
        {
            var name = $"Sayusha {Environment.ProcessId}";
            var folder = Directory.CreateDirectory(Path.Combine(drive, name)).FullName;
            try
            {
                var picture = Path.Combine(folder, $"imagebaby {Environment.ProcessId}.jpg");
                File.WriteAllText(picture, "");
                var found = await Timed(() => core.Search(name, 20).Any(r => r.Locator == folder) && core.Search(Path.GetFileName(picture), 20).Any(r => r.Locator == picture), TimeSpan.FromSeconds(10));
                report.Check(found.Held, $"a folder made at the top of {drive} and a picture in it are found ({found.Text()})");
            }
            finally
            {
                Directory.Delete(folder, recursive: true);
            }
        }
        var windows = Environment.GetFolderPath(Environment.SpecialFolder.Windows) + Path.DirectorySeparatorChar;
        var others = Path.GetDirectoryName(profile) + Path.DirectorySeparatorChar;
        var wrong = new[] { "System32", "explorer.exe", "Public", "Downloads", "desktop.ini" }
            .SelectMany(query => core.Search(query, 100_000))
            .Select(r => r.Locator)
            .Where(path => path.StartsWith(windows, StringComparison.OrdinalIgnoreCase)
                || (path.StartsWith(others, StringComparison.OrdinalIgnoreCase) && !path.StartsWith(profile + Path.DirectorySeparatorChar, StringComparison.OrdinalIgnoreCase)))
            .Distinct().ToList();
        report.Check(wrong.Count == 0, $"nothing in Windows' own folder, or beside the user folder, is found ({(wrong.Count == 0 ? "none" : string.Join(", ", wrong.Take(5)))})");
    }

    /// <summary>
    /// A process of one of <paramref name="apps"/>, not among <paramref name="running"/>, whose window
    /// is titled with <paramref name="file"/>'s name: the one opening it started. Only that one is ended
    /// afterwards, as on a person's PC a new Notepad can be their own.
    /// </summary>
    private static Process? OpenedIn(string[] apps, HashSet<int> running, string file)
    {
        var name = Path.GetFileNameWithoutExtension(file);
        return apps.SelectMany(Process.GetProcessesByName)
            .FirstOrDefault(p => !running.Contains(p.Id) && p.MainWindowTitle.Contains(name, StringComparison.OrdinalIgnoreCase));
    }

    /// <summary>Notes how many files and folders the user folder holds as indexed, for the runner's numbers.</summary>
    private static void LogIndexed(CheckReport report, CoreLibrary core)
    {
        var status = core.IndexStatus();
        report.Note($"indexed at the end: {status.Files:N0} files, {status.Folders:N0} folders, state {status.State}");
    }

    /// <summary>
    /// A file and a program over 260 characters deep in <paramref name="folder"/>,
    /// which the core indexes: the file is found and Enter opens it in its app,
    /// and the program is drawn with its own icon, not its type's (#90). Both work
    /// by path, as the shell takes one this long.
    /// </summary>
    private static async Task CheckLongPathAsync(App app, CheckReport report, string folder, string tag)
    {
        // Windows lifts the 260-character limit for an app only if it says so in its manifest, which
        // Ferrolight does not, and this is set; noted, as a person's PC may differ from CI's.
        var longPaths = Microsoft.Win32.Registry.GetValue(@"HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Control\FileSystem", "LongPathsEnabled", null);
        report.Note($"LongPathsEnabled on this machine: {longPaths ?? "not set"}");
        var deep = Path.Combine(folder, new string('d', 100), new string('e', 100), new string('f', 60));
        Directory.CreateDirectory(deep);
        var note = Path.Combine(deep, $"ferrolight deep note {tag}.txt");
        File.WriteAllText(note, "Ferrolight's self-check, far down");
        var program = Path.Combine(deep, $"ferrolight deep program {tag}.exe");
        File.Copy(Path.Combine(Environment.SystemDirectory, "cmd.exe"), program, overwrite: true);
        var found = await Timed(() => app.Core.Search($"ferrolight deep note {tag}", 20).Any(r => r.Kind == Kind.File && r.Locator == note), TimeSpan.FromSeconds(5));
        report.Check(found.Held, $"a file at a {note.Length}-character path is found ({found.Text()})");
        if (found.Held)
        {
            await CheckOpensAsync(app, report, $"ferrolight deep note {tag}", note, Kind.File);
        }

        var (_, scale) = Monitors.UnderPointer();
        var size = IconSize.For(scale);
        IconImage? own = null, ofType = null;
        app.Icons.Request(IconKey.OwnIcon(program), size);
        app.Icons.Request(IconKey.FileType(".exe"), size);
        await Until(() => app.Icons.TryGet(IconKey.OwnIcon(program), size, out own) && app.Icons.TryGet(IconKey.FileType(".exe"), size, out ofType), TimeSpan.FromSeconds(10));
        report.Check(own is not null && ofType is not null && !own.Bgra.AsSpan().SequenceEqual(ofType.Bgra),
            $"a program at a {program.Length}-character path is drawn with its own icon, not its type's ({(own is null ? "none" : ofType is not null && own.Bgra.AsSpan().SequenceEqual(ofType.Bgra) ? "its type's" : "its own")})");

        // An app that opened the file can hold it a moment after it ends.
        await Until(() => TryDelete(note), TimeSpan.FromSeconds(10));
    }

    /// <summary>
    /// Shows the panel, types <paramref name="query"/>, checks the <paramref name="kind"/>
    /// at <paramref name="path"/> is selected, presses Enter, and checks it opened: a
    /// file in a new process of its app, a folder in an Explorer window, then closed.
    /// </summary>
    private static async Task CheckOpensAsync(App app, CheckReport report, string query, string path, Kind kind)
    {
        var panel = app.Panel;
        string[] apps = ["notepad", "OpenWith"];
        var running = apps.SelectMany(Process.GetProcessesByName).Select(p => p.Id).ToHashSet();
        await ShowInFrontAsync(app);
        Keyboard.Type(query);
        await Task.Delay(Settle);
        var selected = app.Model.Selected;
        report.Check(selected is not null && selected.Kind == kind && selected.Locator == path,
            $"typing \"{query}\" selects the {(kind == Kind.File ? "file" : "folder")} first ({selected?.Locator ?? "nothing"})");
        Keyboard.Press(Key.Enter);
        var clock = Stopwatch.StartNew();
        var hid = await Until(() => !panel.IsShown, TimeSpan.FromSeconds(2));
        if (!hid)
        {
            // It hides once Windows has taken what is opened, so this says how long Windows took.
            await Until(() => !panel.IsShown, TimeSpan.FromSeconds(20));
            report.Note($"the panel was {(panel.IsShown ? "still shown" : "hidden")} {clock.Elapsed.TotalSeconds:0.0} s after Enter");
        }
        report.Check(hid, "the panel hid as it opened");
        if (kind == Kind.File)
        {
            Process? started = null;
            await Until(() => (started = OpenedIn(apps, running, path)) is not null, TimeSpan.FromSeconds(15));
            report.Check(started is not null, $"Enter on the file opened it in its app ({(started is null ? $"no new notepad or OpenWith window titled \"{Path.GetFileNameWithoutExtension(path)}\"" : $"a new {started.ProcessName} process, \"{started.MainWindowTitle}\"")})");
            try
            {
                // Waited for, so the file it opened is let go before it is deleted.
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
            var title = Path.GetFileName(path);
            nint window = 0;
            // Windows 11 titles it "<folder> - File Explorer".
            await Until(() => (window = TopWindows.Find("CabinetWClass", title)) != 0, TimeSpan.FromSeconds(15));
            report.Check(window != 0, $"Enter on the folder opened it in an Explorer window ({(window != 0 ? $"\"{TopWindows.Title(window)}\"" : $"none titled \"{title}\": {string.Join(", ", TopWindows.Titles("CabinetWClass").Select(t => $"\"{t}\"").DefaultIfEmpty("no Explorer window"))}")})");
            if (window != 0)
            {
                TopWindows.Close(window);
                await Task.Delay(Settle);
            }
        }
    }

    /// <summary>
    /// Hidden, with nothing changing for it: the app uses no processor, even as
    /// another program writes in the temporary folder inside AppData every half
    /// second, as apps write there all day, and in the person's part of the
    /// registry, under the self-check's own key, which Windows saves in
    /// ntuser.dat.LOG1 and LOG2 in the user folder, files the index leaves out
    /// (#85); whether those files were written meanwhile is noted. The first windows wait for the app
    /// list's follow-up reading to pass. Something else on the machine can
    /// change the Start menu meanwhile, and reading the list again then is the
    /// app working, not idling, so a window in which the list was read is tried
    /// again, up to four times, naming what changed. Each window starts only
    /// once the shell has settled after the list's last reading, as it works on
    /// inside the app for a moment after each (#219). A window past the bar in
    /// which Windows was installing Store apps is tried again too, as each step
    /// of it wakes the app, and so, once, is one past the bar in which the index
    /// was saved. If the machine never goes
    /// quiet, the report says idle could not be measured, rather than passing it.
    /// The time is counted in cycles (<see cref="ProcessorTime"/>), as Windows'
    /// clock ticks of 15.6 ms are too coarse for so little (<see cref="IdleReading"/>,
    /// #129). Time used by threads that
    /// ended within the window is noted apart, as no thread still running shows it.
    /// </summary>
    private static async Task CheckIdleAsync(App app, CheckReport report)
    {
        // Start menu shortcuts added and removed above are still being read again for a while (#121).
        report.Note($"waiting {app.Apps.QuietIn.TotalSeconds:0} s for the app list's last reading after the shortcut removed");
        // And Windows and the index work on for a moment after the files opened above.
        await Task.Delay(app.Apps.QuietIn + IdleReading.ShellSettles);
        var idleFor = IdleReading.Window;
        const int attempts = 4;
        var writeFor = (idleFor + TimeSpan.FromSeconds(1)) * attempts + TimeSpan.FromSeconds(10);
        // Another program, so its work is not counted as the app's, writes in AppData all along.
        using var writer = WriteInAppData(writeFor);
        report.Note($"while idle, another program writes {Path.Combine(Path.GetTempPath(), "ferrolight-idle-noise.txt")} every half second ({(writer is null ? "it could not be started" : "started")})");
        var registryKey = $@"{SelfCheckRunKeys}\Idle {Environment.ProcessId}";
        using var registryWriter = WriteInRegistry(registryKey, writeFor);
        report.Note($@"and another writes HKEY_CURRENT_USER\{registryKey} every half second ({(registryWriter is null ? "it could not be started" : "started")})");
        var logs = new[] { "ntuser.dat.LOG1", "ntuser.dat.LOG2" }.Select(name => Path.Combine(app.IndexedFolder ?? "", name)).ToArray();
        var logsBefore = logs.Select(File.GetLastWriteTimeUtc).ToArray();
        var index = Path.Combine(app.DataFolder ?? "", "file-index.bin");
        var savedBefore = false;
        for (var attempt = 1; attempt <= attempts; attempt++)
        {
            // The shell works on inside the app for a moment after each reading of the list (#219).
            await Task.Delay(IdleReading.WaitBefore(TimeSpan.FromMilliseconds(Environment.TickCount64 - app.Apps.LastReadAt)));
            var me = Process.GetCurrentProcess();
            var indexBefore = File.GetLastWriteTimeUtc(index);
            var before = ProcessorTime.OfProcess();
            var threadsBefore = ThreadTimes(me);
            var readings = app.Apps.Readings;
            var packageEvents = app.PackageEvents;
            await Task.Delay(idleFor);
            var used = ProcessorTime.OfProcess() - before;
            var saved = File.GetLastWriteTimeUtc(index) != indexBefore;
            var read = app.Apps.Readings - readings;
            var heard = app.PackageEvents - packageEvents;
            // Which threads used it, to find what runs while nothing should.
            // The core's threads carry the names Rust gave them, such as the index's and its watcher's.
            var names = new Dictionary<int, string>
            {
                [(int)Foreground.CurrentThreadId] = "interface",
                [(int)app.Apps.ThreadId] = "apps",
                [(int)app.Icons.ThreadId] = "icons",
            };
            foreach (var thread in app.PackageEventThreads)
            {
                names.TryAdd((int)thread, $"thread {thread} (Store package events)");
            }
            var running = ThreadTimes(me)
                .Select(t => (t.Key, Used: t.Value - threadsBefore.GetValueOrDefault(t.Key)))
                .ToList();
            var ended = IdleReading.UsedByEndedThreads(used, running.Select(t => t.Used));
            var busy = running
                .Where(t => t.Used >= TimeSpan.FromMilliseconds(1))
                .OrderByDescending(t => t.Used)
                .Select(t => $"{names.GetValueOrDefault(t.Key) ?? ThreadNames.Of((uint)t.Key) ?? $"thread {t.Key} (started at {ThreadNames.StartOf((uint)t.Key) ?? "?"})"} {t.Used.TotalMilliseconds:0.0} ms");
            var sinceRead = TimeSpan.FromMilliseconds(Environment.TickCount64 - app.Apps.LastReadAt);
            report.Note($"idle window {attempt}: {used.TotalMilliseconds:0.0} ms of processor; the index was {(saved ? "saved" : "not saved")}; the list was read {read} times{(read > 0 ? $" (last woken by {app.Apps.LastChange})" : "")}, last {sinceRead.TotalSeconds:0} s before the window ended; Windows reported {heard} Store package events{(heard > 0 ? $" (last: {app.LastPackageEvent})" : "")}; threads still running that ran: {string.Join(", ", busy.DefaultIfEmpty("none"))}; threads that ended in the window: {ended.TotalMilliseconds:0.0} ms");
            var reading = new IdleReading(used, idleFor);
            if (reading.Counts(read, heard, saved, savedBefore))
            {
                report.Check(reading.Passes, reading.Check);
                break;
            }
            savedBefore = saved;
            if (attempt == attempts)
            {
                report.Note($"idle NOT MEASURED: in each of {attempts} windows of {idleFor.TotalSeconds:0} s something on this machine changed the apps, or installed Store apps while the app used more than the bar; on a real PC Task Manager shows it");
            }
        }
        var written = logs.Where((_, at) => File.GetLastWriteTimeUtc(logs[at]) != logsBefore[at]).Select(Path.GetFileName).ToList();
        report.Note($"the registry's logs in the user folder written while idle: {(written.Count == 0 ? "none, so Windows had not saved the registry yet" : string.Join(", ", written))}");
    }

    /// <summary>
    /// Starts another program that sets a value under <paramref name="key"/>, in
    /// the person's part of the registry, every half second for
    /// <paramref name="length"/>, as Settings and other apps do; it is ended when
    /// disposed, and the key is deleted with the self-check's own at the end. Null
    /// if it could not be started.
    /// </summary>
    private static IDisposable? WriteInRegistry(string key, TimeSpan length)
    {
        var times = (int)(length.TotalSeconds * 2);
        var path = $@"HKCU:\{key}";
        try
        {
            var writer = Process.Start(new ProcessStartInfo
            {
                FileName = "powershell.exe",
                ArgumentList = { "-NoProfile", "-NonInteractive", "-Command", $"New-Item -Path '{path}' -Force | Out-Null; 1..{times} | ForEach-Object {{ Set-ItemProperty -LiteralPath '{path}' -Name 'Written' -Value $_; Start-Sleep -Milliseconds 500 }}" },
                CreateNoWindow = true,
                UseShellExecute = false,
            });
            return writer is null ? null : new Ended(writer);
        }
        catch (Exception)
        {
            return null;
        }
    }

    /// <summary>
    /// Starts another program that writes a file in the temporary folder, inside
    /// AppData, every half second for <paramref name="length"/>, as apps write
    /// there all day; it is ended when disposed. Null if it could not be started.
    /// </summary>
    private static IDisposable? WriteInAppData(TimeSpan length)
    {
        var times = (int)(length.TotalSeconds * 2);
        var file = Path.Combine(Path.GetTempPath(), "ferrolight-idle-noise.txt");
        try
        {
            var writer = Process.Start(new ProcessStartInfo
            {
                FileName = "powershell.exe",
                ArgumentList = { "-NoProfile", "-NonInteractive", "-Command", $"1..{times} | ForEach-Object {{ Set-Content -LiteralPath '{file}' -Value $_; Start-Sleep -Milliseconds 500 }}; Remove-Item -LiteralPath '{file}'" },
                CreateNoWindow = true,
                UseShellExecute = false,
            });
            return writer is null ? null : new Ended(writer);
        }
        catch (Exception)
        {
            return null;
        }
    }

    /// <summary>Ends a process when disposed.</summary>
    private sealed class Ended(Process process) : IDisposable
    {
        public void Dispose()
        {
            try
            {
                process.Kill(entireProcessTree: true);
            }
            catch (Exception)
            {
                // Already ended.
            }
            process.Dispose();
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
            // None once the thread has ended.
            if (ProcessorTime.OfThread((uint)thread.Id) is TimeSpan used)
            {
                times[thread.Id] = used;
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

    /// <summary>
    /// Deletes <paramref name="path"/>; false while another process holds it,
    /// which Windows reports as the file in use or, while the process that had it
    /// is still letting it go, as access denied. Tried again by the caller, for
    /// a few seconds at most.
    /// </summary>
    private static bool TryDelete(string path)
    {
        try
        {
            File.Delete(path);
            return true;
        }
        catch (Exception exception) when (exception is IOException or UnauthorizedAccessException)
        {
            return false;
        }
    }

    /// <summary>How a wait ended: whether its condition came to hold, how long that took, and its limit.</summary>
    private readonly record struct Waited(bool Held, TimeSpan Took, TimeSpan Limit)
    {
        /// <summary>"after 1.2 s" when it held; otherwise <paramref name="missed"/> and the limit, such as "not within 5 s".</summary>
        public string Text(string missed = "not within") => Held ? $"after {Took.TotalSeconds:0.0} s" : $"{missed} {Limit.TotalSeconds:0} s";
    }

    /// <summary><see cref="Until"/>, timed, so a check can say how long it waited from the same limit it waited for.</summary>
    private static async Task<Waited> Timed(Func<bool> condition, TimeSpan limit)
    {
        var clock = Stopwatch.StartNew();
        var held = await Until(condition, limit);
        return new(held, clock.Elapsed, limit);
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
