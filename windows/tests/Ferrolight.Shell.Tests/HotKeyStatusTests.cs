using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>What the notification-area menu says about the hotkey (ADR 0008: registered, never hooked).</summary>
public class HotKeyStatusTests
{
    [Fact]
    public void Registered() => Assert.Equal("Hotkey: Alt+Space", HotKeyStatus.Registered.MenuText);

    [Fact]
    public void Taken_by_another_app_is_error_1409()
    {
        var status = HotKeyStatus.FromError(1409);
        Assert.Equal(HotKeyState.TakenByAnotherApp, status.State);
        Assert.Equal("Alt+Space is used by another app", status.MenuText);
    }

    [Fact]
    public void Any_other_failure_says_its_error()
    {
        var status = HotKeyStatus.FromError(5);
        Assert.Equal(HotKeyState.Failed, status.State);
        Assert.Equal("Alt+Space could not be set up (error 5)", status.MenuText);
    }
}
