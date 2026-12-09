using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>The Commands the Windows app hands the core, as the Mac's SystemCommand.</summary>
public sealed class SystemCommandTests
{
    [Fact]
    public void There_are_six_commands_named_as_windows_words_them()
    {
        Assert.Equal(
            ["Lock", "Sleep", "Restart", "Shut down", "Empty Recycle Bin", "Toggle dark mode"],
            SystemCommands.Items.Select(item => item.Name));
        Assert.Equal(
            ["lock", "sleep", "restart", "shut-down", "empty-recycle-bin", "toggle-dark-mode"],
            SystemCommands.Items.Select(item => item.Locator));
    }

    [Fact]
    public void A_command_result_names_its_command_by_its_locator()
    {
        Assert.Equal(SystemCommand.ShutDown, SystemCommands.From(new Result("Shut down", "shut-down", Kind.Command, Tier.ExactName)));
        Assert.Equal(SystemCommand.EmptyRecycleBin, SystemCommands.From(new Result("Empty Recycle Bin", "empty-recycle-bin", Kind.Command, Tier.ExactName)));
    }

    [Fact]
    public void Anything_but_a_command_this_app_knows_is_no_command()
    {
        Assert.Null(SystemCommands.From(new Result("Lock", "lock", Kind.App, Tier.ExactName)));
        Assert.Null(SystemCommands.From(new Result("Lock Screen", "lock-screen", Kind.Command, Tier.ExactName)));
    }

    [Fact]
    public void Restart_shut_down_and_empty_recycle_bin_ask_first_and_the_others_do_not()
    {
        Assert.Equal(new CommandConfirmation("Restart now?", "Press Enter again to restart, Esc to cancel"),
            SystemCommand.Restart.Confirmation());
        Assert.Equal(new CommandConfirmation("Shut down now?", "Press Enter again to shut down, Esc to cancel"),
            SystemCommand.ShutDown.Confirmation());
        Assert.Equal(new CommandConfirmation("Empty the Recycle Bin?", "Press Enter again to empty it, Esc to cancel"),
            SystemCommand.EmptyRecycleBin.Confirmation());
        Assert.Null(SystemCommand.Lock.Confirmation());
        Assert.Null(SystemCommand.Sleep.Confirmation());
        Assert.Null(SystemCommand.ToggleDarkMode.Confirmation());
    }

    [Fact]
    public void Handed_to_the_core_they_are_found_and_lock_comes_before_the_lock_screen_page()
    {
        using var core = new Boundary.Core();
        core.ReplaceItems(Kind.Settings, SettingsPages.Items);
        Assert.True(core.ReplaceItems(Kind.Command, SystemCommands.Items));

        var found = core.Search("lock", 10);

        Assert.Equal(("Lock", Kind.Command), (found[0].Name, found[0].Kind));
        Assert.Contains(found, result => result is { Name: "Lock screen", Kind: Kind.Settings });
    }
}

/// <summary>Toggle dark mode: what the apps' and Windows' light-theme values become.</summary>
public sealed class DarkModeTests
{
    [Theory]
    [InlineData(true, false)]
    [InlineData(false, true)]
    public void Both_follow_the_opposite_of_what_apps_use_now(bool appsLight, bool next)
    {
        Assert.Equal(next, DarkMode.NextLight(appsLight));
    }
}
