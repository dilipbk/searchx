using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>What the settings window shows and changes, over a real core, as the Mac's SettingsModelTests.</summary>
public sealed class SettingsModelTests : IDisposable
{
    private const string Home = @"C:\Users\me";
    private readonly TempFolder _data = new("settings-model");
    private readonly Boundary.Core _core = new();
    private readonly SettingsModel _model;
    private int _changes;
    private readonly List<bool> _recording = [];

    public SettingsModelTests()
    {
        Assert.True(_core.SetDataDirectory(_data.Path));
        _model = SettingsModel.Over(_core, Home)!;
        _model.OnChange = () => _changes++;
        _model.OnRecordingHotKey = _recording.Add;
    }

    public void Dispose()
    {
        _core.Dispose();
        _data.Dispose();
    }

    private string SettingsFile => Path.Combine(_data.Path, "settings.toml");

    [Fact]
    public void There_is_no_model_without_a_data_folder()
    {
        using var bare = new Boundary.Core();
        Assert.Null(SettingsModel.Over(bare, Home));
    }

    [Fact]
    public void Cancelling_recording_takes_away_why_keys_pressed_were_refused()
    {
        _model.StartRecordingHotKey();
        Assert.True(_model.RecordHotKey(0x4B, Modifiers.None));
        Assert.Equal(SettingKeys.Hotkey, _model.Notice?.Key);

        _model.CancelRecordingHotKey();

        Assert.Null(_model.Notice);
        Assert.False(_model.IsRecordingHotKey);
    }

    [Fact]
    public void Cancelling_recording_keeps_a_notice_about_another_setting()
    {
        _model.SetSearchEngine("altavista");
        Assert.Equal(SettingKeys.SearchEngine, _model.Notice?.Key);
        _model.CancelRecordingHotKey();
        Assert.Equal(SettingKeys.SearchEngine, _model.Notice?.Key);
    }

    [Fact]
    public void Folders_are_shown_as_paths_on_this_PC()
    {
        Assert.Equal(Home, _model.FolderShown("~"));
        Assert.Equal(@"C:\Users\me\Documents\Work", _model.FolderShown(@"~\Documents\Work"));
        Assert.Equal(@"D:\Projects", _model.FolderShown(@"D:\Projects"));
    }

    [Fact]
    public void It_shows_what_the_core_read()
    {
        var settings = _model.Settings;
        Assert.Equal("Alt+Space", settings.Hotkey);
        Assert.Equal("system", settings.Theme);
        Assert.False(settings.StartAtLogin);
        Assert.Equal(["~"], settings.IndexedFolders);
        Assert.True(settings.BuiltInDrives);
        Assert.Empty(settings.ExcludedFolders);
        Assert.Null(settings.KeepClipboardHistory);
        Assert.Equal(30u, settings.ClipboardKeepDays);
        Assert.Equal("", settings.ClipboardHotkey);
        Assert.Equal("google", settings.SearchEngine);
        Assert.True(settings.DownloadExchangeRates);
        Assert.Equal(SettingsFile, settings.FilePath);
        Assert.Empty(settings.Problems);
        Assert.False(settings.Damaged);
    }

    private static readonly Quicklink Docs = new("Docs", "docs", "https://docs.example/?q={query}");
    private const string Google = "https://www.google.com/search?q={query}";

    [Fact]
    public void A_quicklink_is_added_as_typed_and_found_once_saved()
    {
        Assert.Equal(6, _model.Settings.Quicklinks.Count);

        _model.AddQuicklink();
        Assert.Equal(new QuicklinkEdit(null, new Quicklink("", "", "")), _model.QuicklinkEdit);
        Assert.Equal(0, _changes);
        _model.SaveQuicklink(Docs);

        Assert.Null(_model.QuicklinkEdit);
        Assert.Equal(Docs, _model.Settings.Quicklinks[^1]);
        Assert.Equal(7, _model.Settings.Quicklinks.Count);
        Assert.Equal(1, _changes);
        Assert.Equal("https://docs.example/?q=hooks", _core.Search("docs hooks", 5)[0].Locator);
    }

    [Fact]
    public void A_quicklink_is_changed_where_it_is_in_the_list()
    {
        _model.EditQuicklink(Google);
        Assert.Equal(new QuicklinkEdit(Google, new Quicklink("Google", "g", Google)), _model.QuicklinkEdit);

        _model.SaveQuicklink(Docs);

        Assert.Null(_model.QuicklinkEdit);
        Assert.Equal(Docs, _model.Settings.Quicklinks[0]);
        Assert.Equal(6, _model.Settings.Quicklinks.Count);
        Assert.Equal(1, _changes);
    }

    [Fact]
    public void A_quicklink_changed_in_the_window_keeps_its_hotkey()
    {
        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeQuicklink(null, Docs with { Hotkey = "F9" }));
        _model.Refresh();

        _model.EditQuicklink(Docs.Address);
        _model.SaveQuicklink(Docs with { Name = "Handbook" });

        Assert.Equal(Docs with { Name = "Handbook", Hotkey = "F9" }, _model.Settings.Quicklinks[^1]);
    }

    private static readonly ItemKeys Notepad = new(Kind.App, "Notepad", "Microsoft.Notepad!App", "", "");

    [Fact]
    public void An_item_is_given_a_keyword_and_a_hotkey_which_are_changed_and_removed()
    {
        var before = _model.Settings;
        _model.EditItem(Notepad);
        _model.StartRecordingHotKey(SettingKeys.Items);
        Assert.True(_model.RecordHotKey(0x4E, Modifiers.Control | Modifiers.Alt));
        Assert.Equal("Ctrl+Alt+N", _model.HotKeyOf(SettingKeys.Items));
        Assert.False(_model.IsRecordingHotKey);
        Assert.Empty(_model.Settings.Items);
        Assert.Equal(0, _changes);
        _model.SaveItem("np");

        var saved = Notepad with { Keyword = "np", Hotkey = "Ctrl+Alt+N" };
        Assert.Null(_model.ItemEdit);
        Assert.Equal([saved], _model.Settings.Items.Select(item => item with { Gone = false }));
        Assert.Equal(["Ctrl+Alt+N"], _model.Settings.ItemHotkeys);
        Assert.Equal(AppliedSettings.ItemHotkeys, AppSettings.Changes(before, _model.Settings));
        Assert.Equal([true, false], _recording);

        _model.EditItem(Notepad);
        Assert.Equal(saved, _model.ItemEdit! with { Gone = false });
        _model.RemoveHotKey(SettingKeys.Items);
        _model.SaveItem("np");
        Assert.Equal([saved with { Hotkey = "" }], _model.Settings.Items.Select(item => item with { Gone = false }));

        _model.RemoveItem(saved);
        Assert.Empty(_model.Settings.Items);
        Assert.Equal(3, _changes);
    }

    [Theory]
    [InlineData("g", 0, "the keyword g is already used by Google")]
    [InlineData("", 0x20, "Alt+Space already shows Ferrolight")]
    public void An_item_refused_stays_as_it_was_typed_with_the_reason(string keyword, int key, string reason)
    {
        _model.EditItem(Notepad);
        if (key != 0)
        {
            _model.StartRecordingHotKey(SettingKeys.Items);
            _model.RecordHotKey(key, Modifiers.Alt);
        }
        _model.SaveItem(keyword);

        Assert.Equal(keyword, _model.ItemEdit?.Keyword);
        Assert.Equal(key == 0 ? "" : "Alt+Space", _model.FormHotKey);
        Assert.Equal(SettingKeys.Items, _model.Notice?.Key);
        Assert.StartsWith(reason, _model.Notice!.Text);

        _model.StartRecordingHotKey(SettingKeys.Items);
        _model.CancelItem();
        Assert.Null(_model.ItemEdit);
        Assert.Null(_model.Notice);
        Assert.False(_model.IsRecordingHotKey);
        Assert.Empty(_model.Settings.Items);
        Assert.Equal(0, _changes);
    }

    [Fact]
    public void One_form_is_open_at_a_time()
    {
        _model.EditQuicklink(Google);
        _model.EditItem(Notepad);
        Assert.Null(_model.QuicklinkEdit);
        _model.EditQuicklink(Google);
        Assert.Null(_model.ItemEdit);
    }

    [Fact]
    public void A_quicklinks_hotkey_is_recorded_on_its_form_and_removed()
    {
        _model.EditQuicklink(Google);
        var typed = _model.QuicklinkEdit;
        _model.StartRecordingHotKey(SettingKeys.Quicklinks);
        _model.RecordHotKey(0x47, Modifiers.Control | Modifiers.Alt);
        Assert.Same(typed, _model.QuicklinkEdit);
        _model.SaveQuicklink(typed!.Link);
        Assert.Equal("Ctrl+Alt+G", _model.Settings.Quicklinks[0].Hotkey);

        _model.EditQuicklink(Google);
        Assert.Equal("Ctrl+Alt+G", _model.FormHotKey);
        _model.RemoveHotKey(SettingKeys.Quicklinks);
        _model.SaveQuicklink(typed.Link);
        Assert.Equal("", _model.Settings.Quicklinks[0].Hotkey);
    }

    [Fact]
    public void Keys_that_type_a_character_are_named_on_the_form()
    {
        _model.TypedBy = keys => keys == "Ctrl+Alt+Q" ? "@" : null;
        _model.EditItem(Notepad);
        Assert.Null(_model.FormHotKeyWarning);

        foreach (var (key, warning) in new[] { (0x51, "Ctrl+Alt+Q types @ on this keyboard. As a hotkey, it stops typing that in every app."), (0x4E, null) })
        {
            _model.StartRecordingHotKey(SettingKeys.Items);
            _model.RecordHotKey(key, Modifiers.Control | Modifiers.Alt);
            Assert.Equal(warning, _model.FormHotKeyWarning);
        }
    }

    [Fact]
    public void An_items_hotkey_that_does_not_work_says_why_and_one_not_registered_yet_nothing()
    {
        _model.ItemHotKeysApplied(new Dictionary<string, HotKeyStatus>
        {
            ["Ctrl+Alt+N"] = HotKeyStatus.FromError(HotKeyStatus.AlreadyRegistered, "Ctrl+Alt+N"),
            ["Ctrl+Alt+M"] = HotKeyStatus.RegisteredAs("Ctrl+Alt+M"),
        });

        Assert.Equal("Ctrl+Alt+N is used by another app.", _model.ItemHotKeyProblem("Ctrl+Alt+N"));
        Assert.Null(_model.ItemHotKeyProblem("Ctrl+Alt+M"));
        Assert.Null(_model.ItemHotKeyProblem("Ctrl+Alt+O"));
        Assert.Null(_model.ItemHotKeyProblem(""));
    }

    [Fact]
    public void A_quicklink_the_core_refuses_stays_as_typed_with_its_reason_until_cancelled()
    {
        var before = _model.Settings.Quicklinks;
        _model.AddQuicklink();
        _model.SaveQuicklink(Docs with { Keyword = "g" });

        Assert.Equal(new QuicklinkEdit(null, Docs with { Keyword = "g" }), _model.QuicklinkEdit);
        Assert.Equal(SettingKeys.Quicklinks, _model.Notice?.Key);
        Assert.Contains("Google", _model.Notice!.Text);
        Assert.Equal(0, _changes);

        _model.CancelQuicklink();
        Assert.Null(_model.QuicklinkEdit);
        Assert.Null(_model.Notice);
        Assert.Equal(before, _model.Settings.Quicklinks);
    }

    [Fact]
    public void A_quicklink_is_removed_and_the_last_leaves_none()
    {
        foreach (var link in _model.Settings.Quicklinks)
        {
            _model.RemoveQuicklink(link.Address);
        }

        Assert.Empty(_model.Settings.Quicklinks);
        Assert.Equal(6, _changes);
    }

    [Fact]
    public void Changing_a_quicklink_stops_when_it_is_gone_from_the_file()
    {
        _model.EditQuicklink(Google);
        File.WriteAllText(SettingsFile, "[general]\ntheme = \"dark\"\n");
        Assert.True(_core.ReloadSettings());
        _model.Refresh();
        Assert.NotNull(_model.QuicklinkEdit);

        File.WriteAllText(SettingsFile, "[web]\nquicklinks = []\n");
        Assert.True(_core.ReloadSettings());
        _model.Refresh();
        Assert.Null(_model.QuicklinkEdit);
        _model.EditQuicklink(Google);
        Assert.Null(_model.QuicklinkEdit);
    }

    [Fact]
    public void No_quicklink_is_changed_while_the_file_is_damaged()
    {
        File.WriteAllText(SettingsFile, "not [toml\n");
        _core.ReloadSettings();
        _model.Refresh();

        _model.EditQuicklink(Google);

        Assert.Null(_model.QuicklinkEdit);
    }

    private static readonly Snippet Address = new("Address", "12 Example Street\nKathmandu", "addr");
    private static readonly Snippet Thanks = new("Thanks", "Thank you");

    private void HasSnippets(params Snippet[] snippets)
    {
        foreach (var snippet in snippets)
        {
            Assert.Equal(SetSettingOutcome.Saved, _core.ChangeSnippet(null, snippet));
        }
        _model.Refresh();
    }

    [Fact]
    public void A_snippet_is_added_as_typed_and_found_once_saved()
    {
        _model.AddSnippet();
        Assert.Equal(new SnippetEdit(null, new Snippet("", "")), _model.SnippetEdit);
        _model.StartRecordingHotKey(SettingKeys.Snippets);
        Assert.True(_model.RecordHotKey(0x78, Modifiers.None));
        Assert.Equal(0, _changes);
        // A text box ends its lines with a carriage return alone.
        _model.SaveSnippet(Address with { Text = "12 Example Street\rKathmandu" });

        Assert.Null(_model.SnippetEdit);
        Assert.Equal([Address with { Hotkey = "F9" }], _model.Settings.Snippets);
        Assert.Equal(["F9"], _model.Settings.ItemHotkeys);
        Assert.Equal(1, _changes);
        Assert.Equal("Address", _core.Search("addr", 5)[0].Name);
    }

    [Fact]
    public void A_form_being_filled_in_is_kept_when_the_panel_asks_for_another()
    {
        _model.EditQuicklink(Google);
        _model.AddSnippet("copied");

        Assert.Equal(new SettingsNotice(SettingKeys.Quicklinks, "save or cancel this one first"), _model.Notice);
        Assert.Null(_model.SnippetEdit);
        _model.CancelQuicklink();

        _model.AddSnippet("copied");
        var open = _model.SnippetEdit;
        _model.AddSnippet("another");
        _model.EditQuicklink(Google);
        _model.EditItem(new ItemKeys(Kind.App, "Notes", "/Notes.app", "", ""));

        Assert.Equal(new SettingsNotice(SettingKeys.Snippets, "save or cancel this one first"), _model.Notice);
        Assert.Same(open, _model.SnippetEdit);
        Assert.Null(_model.QuicklinkEdit);
        Assert.Null(_model.ItemEdit);
    }

    [Fact]
    public void A_snippet_made_from_a_copied_text_starts_with_it()
    {
        _model.AddSnippet("copied");

        Assert.Equal(new SnippetEdit(null, new Snippet("", "copied")), _model.SnippetEdit);
        _model.CancelSnippet();
        Assert.False(_model.HasForm);
        Assert.Empty(_model.Settings.Snippets);
    }

    [Fact]
    public void A_snippet_is_changed_and_one_the_core_refuses_stays_as_typed_with_its_reason()
    {
        HasSnippets(Address, Thanks);

        _model.EditSnippet("Thanks", atKeyword: true);
        Assert.Equal(new SnippetEdit("Thanks", Thanks, true), _model.SnippetEdit);
        _model.SaveSnippet(Thanks with { Keyword = "addr" });

        Assert.Equal(Thanks with { Keyword = "addr" }, _model.SnippetEdit?.Snippet);
        Assert.Equal(SettingKeys.Snippets, _model.Notice?.Key);
        Assert.Contains("Address", _model.Notice!.Text, StringComparison.Ordinal);
        Assert.Equal(0, _changes);

        _model.SaveSnippet(Thanks with { Name = "Cheers" });
        Assert.Equal(["Address", "Cheers"], _model.Settings.Snippets.Select(snippet => snippet.Name));
        Assert.Null(_model.Notice);
    }

    [Fact]
    public void A_snippet_removed_can_be_put_back_where_it_was_until_the_list_changes()
    {
        var address = Address with { Hotkey = "F9" };
        HasSnippets(address, Thanks);

        _model.RemoveSnippet("Address");
        Assert.Equal([Thanks], _model.Settings.Snippets);
        Assert.Equal(new RemovedSnippet(address, 0), _model.RemovedSnippet);
        _model.UndoRemoveSnippet();
        Assert.Equal([address, Thanks], _model.Settings.Snippets);
        Assert.Null(_model.RemovedSnippet);
        Assert.Equal(2, _changes);

        _model.RemoveSnippet("Address");
        _model.RemoveSnippet("Thanks");
        Assert.Equal(new RemovedSnippet(Thanks, 0), _model.RemovedSnippet);

        _model.AddSnippet();
        Assert.NotNull(_model.RemovedSnippet);
        _model.SaveSnippet(Address);
        Assert.Null(_model.RemovedSnippet);

        _model.RemoveSnippet("Address");
        _model.ForgetRemovedSnippet();
        Assert.Null(_model.RemovedSnippet);

        // Changed in a text editor.
        HasSnippets(Address);
        _model.RemoveSnippet("Address");
        HasSnippets(Thanks);
        Assert.Null(_model.RemovedSnippet);
    }

    [Fact]
    public void A_snippet_whose_keyword_was_taken_since_it_was_removed_is_not_put_back_and_says_why()
    {
        HasSnippets(Address);
        _model.RemoveSnippet("Address");
        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeQuicklink(null, Docs with { Keyword = "addr" }));

        _model.UndoRemoveSnippet();

        Assert.Equal(SettingKeys.Snippets, _model.Notice?.Key);
        Assert.Empty(_model.Settings.Snippets);
        Assert.NotNull(_model.RemovedSnippet);
    }

    [Fact]
    public void Changing_a_snippet_stops_when_it_is_gone_from_the_file_and_none_is_changed_while_that_is_damaged()
    {
        HasSnippets(Address);
        _model.EditSnippet("Address");
        Assert.Equal(SetSettingOutcome.Saved, _core.ChangeSnippet("Address", null));
        _model.Refresh();
        Assert.Null(_model.SnippetEdit);

        File.WriteAllText(SettingsFile, "[[snippets\n");
        Assert.True(_core.ReloadSettings());
        _model.Refresh();
        _model.AddSnippet("copied");
        Assert.Null(_model.SnippetEdit);
    }

    [Fact]
    public void A_change_is_saved_read_back_and_applied_once()
    {
        _model.SetTheme("dark");
        _model.SetStartAtLogin(true);
        _model.SetKeepClipboardHistory(true);
        _model.SetClipboardKeepDays(7);
        _model.SetSearchEngine("duckduckgo");
        _model.SetDownloadExchangeRates(false);

        Assert.Equal(6, _changes);
        Assert.Equal("dark", _model.Settings.Theme);
        Assert.True(_model.Settings.StartAtLogin);
        Assert.True(_model.Settings.KeepClipboardHistory);
        Assert.Equal(7u, _model.Settings.ClipboardKeepDays);
        Assert.Equal("duckduckgo", _model.Settings.SearchEngine);
        Assert.False(_model.Settings.DownloadExchangeRates);
        Assert.Contains("theme = \"dark\"", File.ReadAllText(SettingsFile));
        Assert.Null(_model.Notice);
    }

    [Fact]
    public void Folders_in_the_user_folder_are_written_from_the_tilde_and_others_in_full()
    {
        Assert.Equal("~", SettingsModel.FolderText(@"C:\Users\me", Home));
        Assert.Equal("~", SettingsModel.FolderText(@"c:\users\ME\", Home));
        Assert.Equal(@"~\Documents\Work", SettingsModel.FolderText(@"C:\Users\me\Documents\Work", Home));
        Assert.Equal(@"D:\Projects", SettingsModel.FolderText(@"D:\Projects", Home));
        Assert.Equal(@"C:\Users\meg", SettingsModel.FolderText(@"C:\Users\meg", Home));
    }

    [Fact]
    public void Folders_are_added_and_removed()
    {
        _model.AddFolder(@"D:\Projects", SettingKeys.IndexedFolders);
        _model.AddFolder(@"C:\Users\me\Documents\Old", SettingKeys.ExcludedFolders);

        Assert.Equal(["~", @"D:\Projects"], _model.Settings.IndexedFolders);
        Assert.Equal([@"~\Documents\Old"], _model.Settings.ExcludedFolders);

        _model.RemoveFolder(0, SettingKeys.IndexedFolders);
        _model.RemoveFolder(5, SettingKeys.IndexedFolders);
        Assert.Equal([@"D:\Projects"], _model.Settings.IndexedFolders);
    }

    [Fact]
    public void A_hotkey_is_recorded_from_the_keys_pressed_and_recording_stops_before_it_is_applied()
    {
        _model.StartRecordingHotKey();
        Assert.True(_model.IsRecordingHotKey);

        Assert.True(_model.RecordHotKey(0x20, Modifiers.Alt | Modifiers.Windows));

        Assert.False(_model.IsRecordingHotKey);
        Assert.Equal(CoreWrites.Keys("Win+Alt+Space"), _model.Settings.Hotkey);
        Assert.Equal([true, false], _recording);
        Assert.Equal(1, _changes);
    }

    [Fact]
    public void The_clipboard_hotkey_is_recorded_refused_as_the_hotkey_and_removed()
    {
        _model.StartRecordingHotKey(SettingKeys.ClipboardHotkey);
        Assert.True(_model.RecordHotKey(0x20, Modifiers.Alt));

        Assert.Equal(SettingKeys.ClipboardHotkey, _model.RecordingHotKey);
        Assert.Equal(new SettingsNotice(SettingKeys.ClipboardHotkey, "Alt+Space already shows Ferrolight; choose other keys"), _model.Notice);

        Assert.True(_model.RecordHotKey(0x56, Modifiers.Control | Modifiers.Alt));
        Assert.False(_model.IsRecordingHotKey);
        Assert.Equal("Ctrl+Alt+V", _model.Settings.ClipboardHotkey);
        Assert.Equal("Alt+Space", _model.Settings.Hotkey);
        Assert.Equal([true, false], _recording);
        Assert.Equal(1, _changes);

        _model.SetClipboardHotKey("");
        Assert.Equal("", _model.Settings.ClipboardHotkey);
    }

    [Fact]
    public void The_open_windows_are_left_out_of_search_and_have_a_hotkey_of_their_own()
    {
        var before = _model.Settings;
        Assert.True(before.ShowWindowsInSearch);
        Assert.Equal("", before.WindowsHotkey);

        _model.SetShowWindowsInSearch(false);
        Assert.False(_model.Settings.ShowWindowsInSearch);
        Assert.Equal(AppliedSettings.None, AppSettings.Changes(before, _model.Settings));

        _model.SetClipboardHotKey("Ctrl+Alt+V");
        before = _model.Settings;
        _model.StartRecordingHotKey(SettingKeys.WindowsHotkey);
        Assert.True(_model.RecordHotKey(0x56, Modifiers.Control | Modifiers.Alt));
        Assert.Equal(SettingKeys.WindowsHotkey, _model.Notice?.Key);
        Assert.True(_model.RecordHotKey(0x57, Modifiers.Control | Modifiers.Alt));
        Assert.Equal("Ctrl+Alt+W", _model.HotKeyOf(SettingKeys.WindowsHotkey));
        Assert.Equal(AppliedSettings.WindowsHotkey, AppSettings.Changes(before, _model.Settings));

        _model.WindowsHotKeyApplied(HotKeyStatus.FromError(HotKeyStatus.AlreadyRegistered, "Ctrl+Alt+W"));
        Assert.Equal("Ctrl+Alt+W is used by another app.", _model.WindowsHotKeyProblem);
        Assert.Null(_model.ClipboardHotKeyProblem);

        _model.RemoveHotKey(SettingKeys.WindowsHotkey);
        Assert.Equal("", _model.Settings.WindowsHotkey);
        Assert.Equal("Ctrl+Alt+V", _model.Settings.ClipboardHotkey);
    }

    [Fact]
    public void Recording_the_other_hotkey_instead_goes_on_recording()
    {
        _model.StartRecordingHotKey();
        _model.StartRecordingHotKey(SettingKeys.ClipboardHotkey);

        Assert.Equal(SettingKeys.ClipboardHotkey, _model.RecordingHotKey);
        Assert.Equal([true], _recording);
    }

    [Fact]
    public void The_clipboard_hotkeys_problem_is_its_own_and_goes_with_it()
    {
        _model.ClipboardHotKeyApplied(HotKeyStatus.FromError(HotKeyStatus.AlreadyRegistered, "Ctrl+Alt+V"));
        Assert.Equal("Ctrl+Alt+V is used by another app.", _model.ClipboardHotKeyProblem);
        Assert.Null(_model.HotKeyProblem);

        _model.ClipboardHotKeyApplied(null);
        Assert.Null(_model.ClipboardHotKeyProblem);
    }

    [Fact]
    public void Keys_the_core_refuses_are_explained_and_recording_goes_on()
    {
        _model.StartRecordingHotKey();

        Assert.True(_model.RecordHotKey(0x4B, Modifiers.None));

        Assert.True(_model.IsRecordingHotKey);
        Assert.Equal(SettingKeys.Hotkey, _model.Notice?.Key);
        Assert.Contains("modifier", _model.Notice?.Text);
        Assert.Equal("Alt+Space", _model.Settings.Hotkey);
        Assert.Equal(0, _changes);

        _model.RecordHotKey(0x0D, Modifiers.Alt);
        Assert.Contains("Enter", _model.Notice?.Text);
    }

    [Fact]
    public void Modifier_keys_alone_wait_for_the_key_and_esc_alone_stops_recording()
    {
        _model.StartRecordingHotKey();
        Assert.True(_model.RecordHotKey(0x11, Modifiers.Control));
        Assert.True(_model.IsRecordingHotKey);
        Assert.Null(_model.Notice);

        Assert.True(_model.RecordHotKey(0x1B, Modifiers.None));

        Assert.False(_model.IsRecordingHotKey);
        Assert.Equal("Alt+Space", _model.Settings.Hotkey);
        Assert.Equal([true, false], _recording);
    }

    [Fact]
    public void Keys_pressed_while_not_recording_are_left_alone()
    {
        Assert.False(_model.RecordHotKey(0x20, Modifiers.Alt));
        Assert.Empty(_recording);
    }

    [Fact]
    public void Keys_another_app_holds_are_said_under_the_hotkey_until_they_are_registered()
    {
        _model.HotKeyApplied(HotKeyStatus.FromError(HotKeyStatus.AlreadyRegistered, "Alt+Space"));
        Assert.Equal("Alt+Space is used by another app, often Copilot or PowerToys Run.", _model.HotKeyProblem);

        _model.HotKeyApplied(HotKeyStatus.RegisteredAs("Win+Alt+Space"));
        Assert.Null(_model.HotKeyProblem);
    }

    [Fact]
    public void The_next_saved_change_clears_the_notice()
    {
        _model.SetSearchEngine("altavista");
        Assert.Equal(SettingKeys.SearchEngine, _model.Notice?.Key);

        _model.SetSearchEngine("bing");
        Assert.Null(_model.Notice);
    }

    [Fact]
    public void An_edit_made_in_a_text_editor_is_shown_once_read_again()
    {
        File.WriteAllText(SettingsFile, File.ReadAllText(SettingsFile).Replace("theme = \"system\"", "theme = \"light\"", StringComparison.Ordinal));
        Assert.True(_core.ReloadSettings());

        _model.Refresh();

        Assert.Equal("light", _model.Settings.Theme);
    }

    [Fact]
    public void Problems_in_the_file_name_their_line_and_setting()
    {
        File.WriteAllText(SettingsFile, "[general]\ntheme = \"purple\"\n");
        _core.ReloadSettings();
        _model.Refresh();

        var problem = Assert.Single(_model.Settings.Problems);
        Assert.Equal("Line 2, general.theme: " + problem.Message, SettingsModel.Describe(problem));
    }

    [Fact]
    public void A_damaged_file_blocks_changes_until_it_is_reset_which_keeps_the_old_file()
    {
        File.WriteAllText(SettingsFile, "not [toml\n");
        _core.ReloadSettings();
        _model.Refresh();
        Assert.True(_model.Settings.Damaged);

        _model.SetTheme("dark");
        Assert.Equal(SettingKeys.Theme, _model.Notice?.Key);

        _model.Reset();

        Assert.False(_model.Settings.Damaged);
        Assert.Null(_model.Notice);
        Assert.True(File.Exists(SettingsFile + ".old"));
        Assert.Equal(1, _changes);
    }

    [Fact]
    public void A_reason_is_shown_as_a_sentence()
    {
        Assert.Equal("Needs a modifier key.", SettingsModel.Sentence("needs a modifier key"));
        Assert.Equal("Already one.", SettingsModel.Sentence("Already one."));
        Assert.Equal("", SettingsModel.Sentence(""));
    }

    [Fact]
    public void What_the_app_applies_itself_is_named_when_it_changes()
    {
        var before = _model.Settings;
        Assert.Equal(AppliedSettings.Hotkey | AppliedSettings.Theme | AppliedSettings.StartAtLogin | AppliedSettings.ClipboardHistory | AppliedSettings.ClipboardHotkey | AppliedSettings.WindowsHotkey | AppliedSettings.ItemHotkeys,
            AppSettings.Changes(null, before));
        Assert.Equal(AppliedSettings.None, AppSettings.Changes(before, before));

        _model.SetTheme("dark");
        _model.SetSearchEngine("bing");
        Assert.Equal(AppliedSettings.Theme, AppSettings.Changes(before, _model.Settings));

        var themed = _model.Settings;
        _model.SetKeepClipboardHistory(true);
        _model.SetStartAtLogin(true);
        Assert.Equal(AppliedSettings.StartAtLogin | AppliedSettings.ClipboardHistory, AppSettings.Changes(themed, _model.Settings));
    }
}
