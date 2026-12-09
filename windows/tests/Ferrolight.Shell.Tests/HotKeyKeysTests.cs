using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// The hotkey as settings.toml writes it ("Win+Alt+Space"), read into what
/// RegisterHotKey takes, and keys pressed while recording one written for the
/// core, which decides whether they can be used.
/// </summary>
public class HotKeyKeysTests
{
    private const uint Alt = 0x1, Control = 0x2, Shift = 0x4, Win = 0x8, NoRepeat = 0x4000;

    [Theory]
    [InlineData("Alt+Space", Alt, 0x20)]
    [InlineData("Win+Alt+Space", Win | Alt, 0x20)]
    [InlineData("Alt+Shift+Space", Alt | Shift, 0x20)]
    [InlineData("Win+Ctrl+Alt+Shift+K", Win | Control | Alt | Shift, 0x4B)]
    [InlineData("ctrl + 7", Control, 0x37)]
    [InlineData("F13", 0u, 0x7C)]
    [InlineData("Shift+F1", Shift, 0x70)]
    [InlineData("Super+Space", Win, 0x20)]
    public void The_text_is_read_into_modifiers_and_a_key_never_repeating(string text, uint modifiers, uint key)
    {
        var keys = HotKeyKeys.Parse(text);
        Assert.NotNull(keys);
        Assert.Equal(modifiers | NoRepeat, keys.Value.Modifiers);
        Assert.Equal(key, keys.Value.VirtualKey);
    }

    [Theory]
    [InlineData("")]
    [InlineData("Alt+")]
    [InlineData("Alt+Enter")]
    [InlineData("Hyper+Space")]
    [InlineData("Alt+F21")]
    public void Text_the_core_would_never_write_is_not_read(string text) => Assert.Null(HotKeyKeys.Parse(text));

    [Theory]
    [InlineData(0x20, Modifiers.Alt | Modifiers.Windows, "Win+Alt+Space")]
    [InlineData(0x4B, Modifiers.Control | Modifiers.Shift, "Ctrl+Shift+K")]
    [InlineData(0x33, Modifiers.Alt, "Alt+3")]
    [InlineData(0x63, Modifiers.Alt, "Alt+3")]
    [InlineData(0x7C, Modifiers.None, "F13")]
    [InlineData(0x0D, Modifiers.Alt, "Alt+Enter")]
    [InlineData(0x09, Modifiers.Control, "Ctrl+Tab")]
    [InlineData(0xBA, Modifiers.Control, "Ctrl+Key186")]
    [InlineData(0x4B, Modifiers.None, "K")]
    public void Keys_pressed_are_written_for_the_core_in_windows_order(int key, Modifiers held, string text)
    {
        Assert.Equal(text, HotKeyKeys.FromPress(key, held));
    }

    [Theory]
    [InlineData(0x11)]
    [InlineData(0x10)]
    [InlineData(0x12)]
    [InlineData(0x5B)]
    [InlineData(0xA2)]
    public void A_modifier_key_alone_is_still_being_pressed(int key) => Assert.Null(HotKeyKeys.FromPress(key, Modifiers.Control));

    [Fact]
    public void Esc_alone_cancels_recording_and_with_a_modifier_is_a_key_like_any()
    {
        Assert.True(HotKeyKeys.Cancels(0x1B, Modifiers.None));
        Assert.False(HotKeyKeys.Cancels(0x1B, Modifiers.Alt));
        Assert.False(HotKeyKeys.Cancels(0x20, Modifiers.None));
    }
}

/// <summary>Setup's keys to offer when the hotkey is taken (ADR 0008).</summary>
public class HotKeyChoiceTests
{
    [Fact]
    public void Alt_space_taken_offers_win_alt_space_first_then_alt_shift_space()
    {
        Assert.Equal("Win+Alt+Space", HotKeyChoice.FirstFreeInstead("Alt+Space", _ => true));
        Assert.Equal("Alt+Shift+Space", HotKeyChoice.FirstFreeInstead("Alt+Space", keys => keys != "Win+Alt+Space"));
        Assert.Null(HotKeyChoice.FirstFreeInstead("Alt+Space", _ => false));
    }

    [Fact]
    public void Ctrl_space_is_never_offered_nor_the_keys_that_are_taken()
    {
        Assert.DoesNotContain("Ctrl+Space", HotKeyChoice.Offered);
        Assert.Equal(["Alt+Space", "Win+Alt+Space", "Alt+Shift+Space"], HotKeyChoice.Offered);
        Assert.Equal("Alt+Space", HotKeyChoice.FirstFreeInstead("Win+Alt+Space", _ => true));
    }

    [Fact]
    public void Taken_alt_space_names_the_apps_that_usually_hold_it()
    {
        Assert.Equal("Alt+Space is used by another app, often Copilot or PowerToys Run.", HotKeyChoice.TakenMessage("Alt+Space"));
        Assert.Equal("Win+Alt+Space is used by another app.", HotKeyChoice.TakenMessage("Win+Alt+Space"));
    }
}

/// <summary>Start at login through the per-user Run key (ADR 0007): the value written, and what to do with the one there.</summary>
public class StartAtLoginTests
{
    private const string Exe = @"C:\Users\me\Ferrolight\Ferrolight.exe";

    [Fact]
    public void The_value_is_the_programs_path_quoted() => Assert.Equal("\"" + Exe + "\"", StartAtLogin.Command(Exe));

    [Theory]
    [InlineData(true, null, StartAtLoginStep.Write)]
    [InlineData(true, "\"C:\\Users\\me\\Old\\Ferrolight.exe\"", StartAtLoginStep.Write)]
    [InlineData(true, "\"c:\\users\\me\\ferrolight\\ferrolight.exe\"", StartAtLoginStep.None)]
    [InlineData(false, null, StartAtLoginStep.None)]
    [InlineData(false, "\"C:\\Users\\me\\Old\\Ferrolight.exe\"", StartAtLoginStep.Remove)]
    public void What_is_done_with_the_run_value(bool wanted, string? current, StartAtLoginStep step)
    {
        Assert.Equal(step, StartAtLogin.Step(wanted, current, Exe));
    }
}

/// <summary>What the "Check for updates" window says, as the Mac's UpdateCheckView.</summary>
public class UpdateCheckTextTests
{
    private static Boundary.ReleaseOutcome Outcome(Boundary.ReleaseOutcomeKind kind, string version = "", string page = "", string reason = "") =>
        new(kind, version, page, reason);

    [Fact]
    public void Checking_says_nothing_about_you_is_sent()
    {
        var screen = UpdateCheckText.Checking;
        Assert.Equal("Checking for updates…", screen.Title);
        Assert.Equal("Asking GitHub for the newest release of Ferrolight. Nothing about you is sent.", screen.Detail);
        Assert.Equal(("Cancel", UpdateAction.Close), (screen.Primary, screen.PrimaryAction));
        Assert.Null(screen.Secondary);
    }

    [Fact]
    public void Up_to_date_names_the_newest_release_when_it_differs()
    {
        Assert.Equal("You have version 0.2.0, and no newer version has been released.",
            UpdateCheckText.For(Outcome(Boundary.ReleaseOutcomeKind.UpToDate, "0.2.0"), "0.2.0").Detail);
        var screen = UpdateCheckText.For(Outcome(Boundary.ReleaseOutcomeKind.UpToDate, "0.1.0"), "0.2.0");
        Assert.Equal("Ferrolight is up to date", screen.Title);
        Assert.Equal("You have version 0.2.0. The newest release is 0.1.0.", screen.Detail);
        Assert.Equal("You have version 0.2.0, and no newer version has been released.",
            UpdateCheckText.For(Outcome(Boundary.ReleaseOutcomeKind.UpToDate), "0.2.0").Detail);
    }

    [Fact]
    public void A_newer_version_is_offered_as_its_release_page_and_nothing_is_downloaded()
    {
        var screen = UpdateCheckText.For(Outcome(Boundary.ReleaseOutcomeKind.Newer, "0.3.0", "https://github.com/dilipbk/searchx/releases/tag/v0.3.0"), "0.2.0");
        Assert.Equal("Ferrolight 0.3.0 is available", screen.Title);
        Assert.Equal("You have version 0.2.0. Download the new version from its release page; Ferrolight doesn't download or install updates itself.", screen.Detail);
        Assert.Equal("Later", screen.Secondary);
        Assert.Equal(("Open release page", UpdateAction.OpenPage), (screen.Primary, screen.PrimaryAction));
        Assert.Equal("https://github.com/dilipbk/searchx/releases/tag/v0.3.0", screen.Page);
    }

    [Fact]
    public void A_page_that_is_not_https_is_never_opened()
    {
        var screen = UpdateCheckText.For(Outcome(Boundary.ReleaseOutcomeKind.Newer, "0.3.0", "http://example.com/"), "0.2.0");
        Assert.Null(screen.Page);
        Assert.Equal(UpdateAction.Close, screen.PrimaryAction);
    }

    [Fact]
    public void No_release_yet()
    {
        var screen = UpdateCheckText.For(Outcome(Boundary.ReleaseOutcomeKind.NoReleaseYet), "0.0.0");
        Assert.Equal("No release yet", screen.Title);
        Assert.Equal("Ferrolight hasn't published a release on GitHub yet, so there's nothing newer than the version you have (0.0.0).", screen.Detail);
        Assert.Equal("OK", screen.Primary);
    }

    [Theory]
    [InlineData(Boundary.ReleaseOutcomeKind.Unreachable)]
    [InlineData(Boundary.ReleaseOutcomeKind.RateLimited)]
    [InlineData(Boundary.ReleaseOutcomeKind.Refused)]
    [InlineData(Boundary.ReleaseOutcomeKind.Unreadable)]
    public void A_check_that_could_not_be_made_gives_the_cores_reason_and_can_be_tried_again(Boundary.ReleaseOutcomeKind kind)
    {
        var screen = UpdateCheckText.For(Outcome(kind, reason: "Why, from the core."), "0.2.0");
        Assert.Equal("Couldn't check for updates", screen.Title);
        Assert.Equal("Why, from the core.", screen.Detail);
        Assert.Equal("Close", screen.Secondary);
        Assert.Equal(("Try again", UpdateAction.TryAgain), (screen.Primary, screen.PrimaryAction));
    }
}

/// <summary>Keys compared by what they press, however they are written.</summary>
public class SameKeysTests
{
    [Fact]
    public void Keys_written_either_way_are_the_same()
    {
        Assert.True(HotKeyKeys.Same("Win+Alt+Space", "Alt+Super+Space"));
        Assert.True(HotKeyKeys.Same("alt + space", "Alt+Space"));
        Assert.False(HotKeyKeys.Same("Alt+Space", "Alt+Shift+Space"));
        Assert.Equal("Alt+Shift+Space", HotKeyChoice.FirstFreeInstead("Alt+Super+Space", keys => keys != "Alt+Space"));
    }
}
