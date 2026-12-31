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
        Assert.Equal(AppliedSettings.Hotkey | AppliedSettings.Theme | AppliedSettings.StartAtLogin | AppliedSettings.ClipboardHistory | AppliedSettings.ClipboardHotkey,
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
