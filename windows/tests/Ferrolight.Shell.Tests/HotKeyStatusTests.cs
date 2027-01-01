using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>What the notification-area menu says about the hotkey (ADR 0008: registered, never hooked).</summary>
public class HotKeyStatusTests
{
    [Fact]
    public void Registered() => Assert.Equal("Hotkey: Alt+Space", HotKeyStatus.RegisteredAs("Alt+Space").MenuText);

    [Fact]
    public void It_names_the_keys_registered()
    {
        Assert.Equal("Hotkey: Win+Alt+Space", HotKeyStatus.RegisteredAs("Win+Alt+Space").MenuText);
        Assert.Equal("Win+Alt+Space", HotKeyStatus.RegisteredAs("Win+Alt+Space").Keys);
    }

    [Fact]
    public void The_clipboard_historys_hotkey_has_a_line_of_its_own()
    {
        Assert.Equal("Clipboard hotkey: Ctrl+Alt+V", HotKeyStatus.RegisteredAs("Ctrl+Alt+V").ClipboardMenuText);
        Assert.Equal("Open windows hotkey: Ctrl+Alt+W", HotKeyStatus.RegisteredAs("Ctrl+Alt+W").WindowsMenuText);
        Assert.Equal("Ctrl+Alt+V is used by another app", HotKeyStatus.FromError(1409, "Ctrl+Alt+V").ClipboardMenuText);
    }

    [Fact]
    public void Taken_by_another_app_is_error_1409()
    {
        var status = HotKeyStatus.FromError(1409, "Alt+Space");
        Assert.Equal(HotKeyState.TakenByAnotherApp, status.State);
        Assert.Equal("Alt+Space is used by another app", status.MenuText);
    }

    [Fact]
    public void Any_other_failure_says_its_error()
    {
        var status = HotKeyStatus.FromError(5, "Alt+Shift+Space");
        Assert.Equal(HotKeyState.Failed, status.State);
        Assert.Equal("Alt+Shift+Space could not be set up (error 5)", status.MenuText);
    }

    [Fact]
    public void Keys_that_cannot_be_read_are_said_so()
    {
        var status = HotKeyStatus.Unreadable("Alt+Enter");
        Assert.Equal(HotKeyState.Failed, status.State);
        Assert.Equal("Alt+Enter cannot be used as the hotkey", status.MenuText);
    }
}
