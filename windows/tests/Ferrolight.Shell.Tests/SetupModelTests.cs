using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>First-run setup, over a real core, as the Mac's SetupModelTests, with Windows' hotkey clash (ADR 0008) and its files line.</summary>
public sealed class SetupModelTests : IDisposable
{
    private const string Home = @"C:\Users\me";
    private readonly TempFolder _data = new("setup-model");
    private readonly Boundary.Core _core = new();
    private readonly SettingsModel _settings;
    private readonly HashSet<string> _taken = [];
    private readonly SetupModel _setup;

    public SetupModelTests()
    {
        Assert.True(_core.SetDataDirectory(_data.Path));
        _settings = SettingsModel.Over(_core, Home)!;
        _setup = new SetupModel(_settings, Home, new SetupSenses
        {
            IsFree = keys => !_taken.Contains(keys),
            Finish = _core.FinishSetup,
        });
        // As the app does: each hotkey saved is registered, and what came of it is told to setup.
        _settings.OnChange = () => _setup.HotKeyApplied(Register(_settings.Settings.Hotkey));
    }

    public void Dispose()
    {
        _core.Dispose();
        _data.Dispose();
    }

    private HotKeyStatus Register(string keys) =>
        _taken.Contains(keys) ? HotKeyStatus.FromError(HotKeyStatus.AlreadyRegistered, keys) : HotKeyStatus.RegisteredAs(keys);

    private void GoTo(SetupPage page)
    {
        while (_setup.Page != page)
        {
            var before = _setup.Page;
            _setup.GoForward();
            Assert.NotEqual(before, _setup.Page);
        }
    }

    [Fact]
    public void It_starts_at_the_welcome_page_and_its_pages_follow_in_order()
    {
        Assert.Equal(SetupPage.Welcome, _setup.Page);
        Assert.Equal([SetupPage.Welcome, SetupPage.Hotkey, SetupPage.Files, SetupPage.Clipboard, SetupPage.StartAtLogin, SetupPage.Done], _setup.Pages);
        Assert.Equal("Alt+Space", _setup.HotKey);
        Assert.False(_setup.CanGoBack);
        Assert.True(_setup.CanContinue);
    }

    [Fact]
    public void Keys_taken_as_setup_opens_are_said_on_the_hotkey_page_and_do_not_hold_the_welcome_back()
    {
        _taken.UnionWith(HotKeyChoice.Offered);
        _setup.HotKeyApplied(Register("Alt+Space"));
        Assert.True(_setup.CanContinue);

        _setup.GoForward();

        Assert.Equal(SetupPage.Hotkey, _setup.Page);
        Assert.Equal("Alt+Space is used by another app, often Copilot or PowerToys Run. Choose other keys.", _setup.HotKeyProblem);
        Assert.False(_setup.CanContinue);
    }

    [Fact]
    public void Alt_space_taken_says_by_whom_and_chooses_the_first_free_keys_instead()
    {
        _taken.Add("Alt+Space");
        GoTo(SetupPage.Hotkey);

        _setup.HotKeyApplied(Register("Alt+Space"));

        Assert.Equal(CoreWrites.Keys("Win+Alt+Space"), _setup.HotKey);
        Assert.Equal(CoreWrites.Keys("Win+Alt+Space"), _settings.Settings.Hotkey);
        Assert.Equal($"Alt+Space is used by another app, often Copilot or PowerToys Run. {CoreWrites.Keys("Win+Alt+Space")} is free, so it is chosen instead.", _setup.HotKeyProblem);
        Assert.True(_setup.CanContinue);
    }

    [Fact]
    public void With_win_alt_space_taken_too_alt_shift_space_is_chosen()
    {
        _taken.UnionWith(["Alt+Space", "Win+Alt+Space"]);
        GoTo(SetupPage.Hotkey);

        _setup.HotKeyApplied(Register("Alt+Space"));

        Assert.Equal("Alt+Shift+Space", _setup.HotKey);
        Assert.True(_setup.CanContinue);
    }

    [Fact]
    public void With_every_offered_key_taken_setup_waits_for_keys_pressed()
    {
        _taken.UnionWith(HotKeyChoice.Offered);
        GoTo(SetupPage.Hotkey);

        _setup.HotKeyApplied(Register("Alt+Space"));

        Assert.Equal("Alt+Space is used by another app, often Copilot or PowerToys Run. Choose other keys.", _setup.HotKeyProblem);
        Assert.False(_setup.CanContinue);

        _setup.StartRecordingHotKey();
        Assert.False(_setup.CanContinue);
        _settings.RecordHotKey(0x4B, Modifiers.Control | Modifiers.Alt);

        Assert.Equal(CoreWrites.Keys("Ctrl+Alt+K"), _setup.HotKey);
        Assert.Null(_setup.HotKeyProblem);
        Assert.True(_setup.CanContinue);
    }

    [Fact]
    public void A_registration_failure_is_explained_and_holds_setup_back()
    {
        GoTo(SetupPage.Hotkey);
        _setup.HotKeyApplied(HotKeyStatus.FromError(5, "Alt+Space"));

        Assert.Equal("Alt+Space could not be set up (error 5). Choose other keys.", _setup.HotKeyProblem);
        Assert.False(_setup.CanContinue);
    }

    [Fact]
    public void Choosing_one_of_the_offered_keys_saves_it()
    {
        GoTo(SetupPage.Hotkey);
        _setup.ChooseHotKey("Alt+Shift+Space");
        Assert.Equal("Alt+Shift+Space", _settings.Settings.Hotkey);
        Assert.True(_setup.CanContinue);
    }

    [Fact]
    public void The_files_page_says_in_one_line_what_is_indexed_and_another_folder_can_be_chosen()
    {
        GoTo(SetupPage.Files);
        Assert.Equal(@"Ferrolight finds the files and folders in C:\Users\me and elsewhere on this PC's built-in drives by their names.", _setup.FilesLine);

        _setup.ChooseFolder(@"D:\Work");

        Assert.Equal([@"D:\Work"], _settings.Settings.IndexedFolders);
        Assert.Equal(@"Ferrolight finds the files and folders in D:\Work by their names.", _setup.FilesLine);

        _setup.ChooseFolder(@"C:\Users\me\");
        Assert.Equal(["~"], _settings.Settings.IndexedFolders);
    }

    [Fact]
    public void Several_folders_chosen_in_settings_are_all_named()
    {
        _settings.AddFolder(@"D:\Work", SettingKeys.IndexedFolders);
        Assert.Equal(@"Ferrolight finds the files and folders in C:\Users\me, D:\Work and elsewhere on this PC's built-in drives by their names.", _setup.FilesLine);

        _settings.SetBuiltInDrives(false);
        Assert.Equal(@"Ferrolight finds the files and folders in C:\Users\me and D:\Work by their names.", _setup.FilesLine);
    }

    [Fact]
    public void The_clipboard_page_offers_a_hotkey_that_need_not_be_chosen()
    {
        GoTo(SetupPage.Clipboard);
        _setup.SetKeepClipboardHistory(true);
        Assert.True(_setup.CanContinue);

        _settings.StartRecordingHotKey(SettingKeys.ClipboardHotkey);
        Assert.False(_setup.CanContinue);
        _settings.RecordHotKey(0x56, Modifiers.Control | Modifiers.Alt);
        Assert.Equal("Ctrl+Alt+V", _settings.Settings.ClipboardHotkey);
        Assert.True(_setup.CanContinue);

        // Leaving the page, or keeping no history, stops recording.
        _settings.StartRecordingHotKey(SettingKeys.ClipboardHotkey);
        _setup.GoBack();
        Assert.False(_settings.IsRecordingHotKey);
        _setup.GoForward();
        _settings.StartRecordingHotKey(SettingKeys.ClipboardHotkey);
        _setup.SetKeepClipboardHistory(false);
        Assert.False(_settings.IsRecordingHotKey);
    }

    [Fact]
    public void The_clipboard_question_must_be_answered_and_how_long_is_saved()
    {
        GoTo(SetupPage.Clipboard);
        Assert.False(_setup.CanContinue);
        _setup.GoForward();
        Assert.Equal(SetupPage.Clipboard, _setup.Page);

        _setup.SetKeepClipboardHistory(true);
        _setup.SetClipboardKeepDays(7);

        Assert.True(_setup.CanContinue);
        Assert.True(_settings.Settings.KeepClipboardHistory);
        Assert.Equal(7u, _settings.Settings.ClipboardKeepDays);
    }

    [Fact]
    public void Start_at_login_is_saved()
    {
        _setup.SetStartAtLogin(true);
        Assert.True(_settings.Settings.StartAtLogin);
    }

    [Fact]
    public void Back_and_continue_move_through_the_pages()
    {
        _setup.GoForward();
        Assert.Equal(SetupPage.Hotkey, _setup.Page);
        Assert.Equal(1, _setup.PageIndex);
        Assert.True(_setup.CanGoBack);
        _setup.GoBack();
        Assert.Equal(SetupPage.Welcome, _setup.Page);
        Assert.Equal(0, _setup.PageIndex);
    }

    [Fact]
    public void The_last_page_says_how_to_try_it_and_finishes_setup()
    {
        _setup.SetKeepClipboardHistory(false);
        Assert.True(_core.SetupDue);

        GoTo(SetupPage.Done);

        Assert.True(_setup.IsFinished);
        Assert.False(_core.SetupDue);
        Assert.Equal("Press Alt+Space to try it.", _setup.TryItText);
    }

    [Fact]
    public void Closing_setup_midway_leaves_it_due_with_the_answers_kept_for_next_time()
    {
        _setup.SetKeepClipboardHistory(true);
        _setup.ChooseHotKey("Win+Alt+Space");

        Assert.True(_core.SetupDue);
        var again = new SetupModel(SettingsModel.Over(_core, Home)!, Home, new SetupSenses { Finish = _core.FinishSetup });
        Assert.Equal(CoreWrites.Keys("Win+Alt+Space"), again.HotKey);
        again.Open(SetupPage.Clipboard);
        Assert.True(again.CanContinue);
    }

    [Fact]
    public void Open_goes_straight_to_a_page_as_the_pictures_do()
    {
        _setup.Open(SetupPage.StartAtLogin);
        Assert.Equal(SetupPage.StartAtLogin, _setup.Page);
    }
}
