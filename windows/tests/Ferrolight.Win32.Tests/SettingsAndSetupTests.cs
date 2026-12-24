using Ferrolight.Shell;
using Xunit;

namespace Ferrolight.Win32.Tests;

/// <summary>
/// The Windows side of the settings window and first-run setup (#57): the
/// hotkey from settings.toml registered, keys another window holds found taken,
/// start at login written to and taken from a Run key (a test key of its own,
/// never the real one), and Windows' folder picker made ready.
/// </summary>
// It makes the message window, which a process has one of at a time.
[Collection(ClipboardCollection.Name)]
public sealed class SettingsAndSetupTests : IDisposable
{
    private readonly string _testKey = $@"Software\Ferrolight Tests\Run {Guid.NewGuid():N}";

    public void Dispose()
    {
        if (OperatingSystem.IsWindows())
        {
            RunAtLogin.DeleteKey(_testKey);
        }
    }

    private static void OnWindows() => Assert.SkipUnless(OperatingSystem.IsWindows(), "Needs Windows.");

    [Fact]
    public void Start_at_login_writes_the_programs_path_and_takes_it_away()
    {
        OnWindows();
        const string Exe = @"C:\Users\me\Ferrolight\Ferrolight.exe";
        Assert.Null(RunAtLogin.Read(_testKey));

        Assert.True(RunAtLogin.Apply(true, Exe, _testKey));
        Assert.Equal("\"" + Exe + "\"", RunAtLogin.Read(_testKey));
        Assert.True(RunAtLogin.Apply(true, Exe, _testKey));

        Assert.True(RunAtLogin.Apply(true, @"D:\Moved\Ferrolight.exe", _testKey));
        Assert.Equal("\"D:\\Moved\\Ferrolight.exe\"", RunAtLogin.Read(_testKey));

        Assert.True(RunAtLogin.Apply(false, Exe, _testKey));
        Assert.Null(RunAtLogin.Read(_testKey));
        Assert.True(RunAtLogin.Apply(false, Exe, _testKey));
    }

    [Fact]
    public void The_hotkey_named_in_settings_is_registered_and_keys_another_window_holds_are_not_free()
    {
        OnWindows();
        Wait.OnSta(() =>
        {
            // Another holder, as another app would be: this thread itself, with no window, since a process makes one message window.
            const nint holder = 0;
            using var asker = new MessageWindow((_, _, _) => false);
            // Keys no app on a runner or a person's PC is likely to hold.
            const string Keys = "Win+Ctrl+Alt+Shift+F19";
            Assert.True(HotKey.IsFree(asker.Handle, Keys));

            var status = HotKey.Register(holder, Keys);
            try
            {
                Assert.Equal(HotKeyStatus.RegisteredAs(Keys), status);
                Assert.False(HotKey.IsFree(asker.Handle, Keys));
                var taken = HotKey.Register(asker.Handle, Keys);
                Assert.Equal(HotKeyState.TakenByAnotherApp, taken.State);
                // The clipboard history's hotkey is held beside the hotkey, and let go without it.
                const string ClipboardKeys = "Win+Ctrl+Alt+Shift+F18";
                Assert.Equal(HotKeyStatus.RegisteredAs(ClipboardKeys), HotKey.Register(holder, ClipboardKeys, HotKey.ClipboardId));
                HotKey.Unregister(holder, HotKey.ClipboardId);
                Assert.True(HotKey.IsFree(asker.Handle, ClipboardKeys));
                Assert.False(HotKey.IsFree(asker.Handle, Keys));
            }
            finally
            {
                HotKey.Unregister(holder);
            }
            Assert.True(HotKey.IsFree(asker.Handle, Keys));
            Assert.Equal(HotKeyStatus.Unreadable("Alt+Enter"), HotKey.Register(asker.Handle, "Alt+Enter"));
        });
    }

    [Fact]
    public void Windows_folder_picker_can_be_made_starting_in_a_folder()
    {
        OnWindows();
        Assert.True(Wait.OnSta(() => FolderPicker.CanMake("Choose a folder to index", Path.GetTempPath())));
    }
}
