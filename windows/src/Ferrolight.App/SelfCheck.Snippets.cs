using Ferrolight.Boundary;
using Ferrolight.Shell;
using Ferrolight.Win32;

namespace Ferrolight.App;

/// <summary>Snippets (ADR 0021), added, pasted and removed as a person does.</summary>
internal static partial class SelfCheck
{
    /// <summary>
    /// A Snippet of two lines is typed into the settings window with its Keyword and
    /// Ctrl+Shift+K, with the keyboard alone. Found by its Keyword, Enter pastes it into
    /// the window in front, the date filled in, and so does its hotkey, pressed with its
    /// modifiers held a moment longer, without the panel; on the clipboard it is marked
    /// for clipboard histories to leave alone. Removed, its keys are let go, and Undo,
    /// which has the keyboard, puts it back.
    /// </summary>
    private static async Task CheckSnippetsAsync(App app, CheckReport report)
    {
        const string Name = "Checked snippet", Keys = "Ctrl+Shift+K";
        if (app.Settings is not SettingsModel settings)
        {
            report.Fail("the settings could not be read, so Snippets could not be checked");
            return;
        }
        var (panel, model) = (app.Panel, app.Model);
        var before = settings.Settings.Snippets;
        app.ShowSettings();
        var window = app.SettingsWindowShown!;
        try
        {
            WindowStyle.BringToFront(Ui.Handle(window));
            await Task.Delay(Settle);
            settings.AddSnippet();
            await Until(() => window.KeyboardIn == "Name", TimeSpan.FromSeconds(3));
            Keyboard.Type(Name);
            Keyboard.Press(Key.Tab);
            Keyboard.Type("Checked on {isodate}");
            Keyboard.Press(Key.Enter);
            Keyboard.Type("by Ferrolight");
            Keyboard.Press(Key.Tab);
            Keyboard.Type("zq");
            await Until(() => window.SnippetTyped?.Keyword == "zq", TimeSpan.FromSeconds(5));
            Keyboard.Press(Key.Tab);
            Keyboard.Press(Key.Space);
            await Until(() => settings.RecordingHotKey == SettingKeys.Snippets, TimeSpan.FromSeconds(3));
            await PressWithControlAsync(Key.K, shift: true);
            await Until(() => !settings.IsRecordingHotKey, TimeSpan.FromSeconds(3));
            var typed = window.SnippetTyped;
            // Past Remove, to Save.
            Keyboard.Press(Key.Tab);
            Keyboard.Press(Key.Tab);
            Keyboard.Press(Key.Space);
            await Until(() => settings.SnippetEdit is null, TimeSpan.FromSeconds(3));
            await Task.Delay(Settle);
            var saved = settings.Settings.Snippets.FirstOrDefault(snippet => snippet.Name == Name);
            if (!report.Check(saved is { Text: "Checked on {isodate}\nby Ferrolight", Keyword: "zq" } && HotKeyKeys.Same(saved.Hotkey, Keys)
                    && !HotKey.IsFree(app.MessageHandle, Keys) && window.KeyboardIn == $"Edit {Name}",
                $"a Snippet typed with Tab between its fields and Enter within its text is saved, its hotkey registered, and its row has the keyboard ({typed}, {typed?.Text.Length} characters; {settings.Notice?.Text ?? "nothing refused"}; the keyboard is in {window.KeyboardIn})"))
            {
                return;
            }

            // Made while the panel is in front, so Windows lets it come in front of it, and Ferrolight bring it back later.
            await TypeQueryAsync(app, "zq");
            report.Check(model.Selected is { Kind: Kind.Snippet, Name: Name } && panel.KeyHintShown.StartsWith("Enter Paste", StringComparison.Ordinal),
                $"its Keyword selects it, and Enter pastes it ({model.Selected?.Name ?? "nothing"}, \"{panel.KeyHintShown}\")");
            using var target = new PasteTarget("Ferrolight self-check Snippet target");
            async Task InFrontAsync()
            {
                target.Clear();
                Keyboard.NudgePointer();
                ForegroundApp.BringToFront(target.Handle);
                if (!await Until(() => ForegroundApp.Window == target.Handle, TimeSpan.FromSeconds(2)))
                {
                    report.Note($"the rich edit window did not come in front before pasting ({TopWindows.Title(ForegroundApp.Window)} was)");
                }
            }
            string Held() => target.Text.ReplaceLineEndings("\n").Trim();
            bool IsPasted() => Held() == $"Checked on {DateTime.Now:yyyy-MM-dd}\nby Ferrolight";

            await InFrontAsync();
            // Shown again within a minute, it has the Query still.
            await ShowInFrontAsync(app, over: target.Handle);
            Keyboard.Press(Key.Enter);
            report.Check(await Until(IsPasted, TimeSpan.FromSeconds(3)) && !panel.IsShown,
                $"Enter hides the panel and pastes it into the window in front, its date filled in (\"{Held()}\", {app.LastPasteNotice?.Text ?? "no notification"})");
            var formats = ClipboardContent.FormatNames(panel.Handle);
            report.Check(new[] { ClipboardFormatNames.Own, ClipboardFormatNames.ExcludeFromMonitoring, ClipboardFormatNames.CanIncludeInHistory, ClipboardFormatNames.CanUploadToCloud }.All(formats.Contains),
                $"on the clipboard it is marked for clipboard histories to leave alone ({string.Join(", ", formats)})");

            await InFrontAsync();
            Keyboard.Hold(Key.Control);
            Keyboard.Hold(Key.Shift);
            Keyboard.Press(Key.K);
            await Task.Delay(150);
            Keyboard.Release(Key.Shift);
            Keyboard.Release(Key.Control);
            report.Check(await Until(IsPasted, TimeSpan.FromSeconds(3)) && !panel.IsShown,
                $"its hotkey pastes it without the panel (\"{Held()}\", {app.LastPasteNotice?.Text ?? "no notification"})");

            WindowStyle.BringToFront(Ui.Handle(window));
            await Task.Delay(Settle);
            Keyboard.Press(Key.Tab);
            Keyboard.Press(Key.Space);
            await Until(() => settings.RemovedSnippet is not null, TimeSpan.FromSeconds(3));
            await Task.Delay(Settle);
            report.Check(settings.Settings.Snippets.SequenceEqual(before) && HotKey.IsFree(app.MessageHandle, Keys) && window.SnippetRowsShown.Any(row => row is { Name: Name, IsRemoved: true }),
                "Tab and Space on Remove take it away, its keys are let go, and its row says so");
            report.Check(window.KeyboardIn == $"Removed \u201C{Name}\u201D, Undo", $"Undo has the keyboard (it is in {window.KeyboardIn})");
            Keyboard.Press(Key.Space);
            await Until(() => settings.RemovedSnippet is null, TimeSpan.FromSeconds(3));
            await Task.Delay(Settle);
            report.Check(settings.Settings.Snippets.Contains(saved!) && !HotKey.IsFree(app.MessageHandle, Keys), "Space on it puts the Snippet back, its hotkey too");
        }
        finally
        {
            settings.CancelSnippet();
            if (settings.Settings.Snippets.Any(snippet => snippet.Name == Name))
            {
                settings.RemoveSnippet(Name);
            }
            window.Close();
            if (panel.IsShown)
            {
                panel.HidePanel();
            }
        }
    }
}
