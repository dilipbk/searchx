using Ferrolight.Boundary;
using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>The keys of piece 7, read from Windows' virtual-key codes and the modifiers held.</summary>
public sealed class ActionKeysTests
{
    private const int Enter = 0x0D, K = 0x4B, C = 0x43, P = 0x50, Digit1 = 0x31, Digit9 = 0x39, Digit0 = 0x30, NumPad3 = 0x63, F1 = 0x70;

    [Fact]
    public void Alt_and_the_arrows_scroll_the_preview_and_the_arrows_alone_do_not()
    {
        Assert.True(ActionKeys.ScrollsPreview(0x28, Modifiers.Alt));
        Assert.False(ActionKeys.ScrollsPreview(0x26, Modifiers.Alt));
        Assert.Null(ActionKeys.ScrollsPreview(0x28, Modifiers.None));
        Assert.Null(ActionKeys.ScrollsPreview(0x28, Modifiers.Alt | Modifiers.Control));
    }

    [Fact]
    public void Ctrl_and_a_digit_on_the_top_row_or_the_keypad_is_that_row()
    {
        Assert.Equal(1, ActionKeys.RowNumber(Digit1, Modifiers.Control));
        Assert.Equal(9, ActionKeys.RowNumber(Digit9, Modifiers.Control));
        Assert.Equal(3, ActionKeys.RowNumber(NumPad3, Modifiers.Control));
    }

    [Fact]
    public void Anything_else_is_no_row()
    {
        Assert.Null(ActionKeys.RowNumber(Digit0, Modifiers.Control));
        Assert.Null(ActionKeys.RowNumber(Digit1, Modifiers.None));
        Assert.Null(ActionKeys.RowNumber(Digit1, Modifiers.Control | Modifiers.Shift));
        Assert.Null(ActionKeys.RowNumber(Digit1, Modifiers.Control | Modifiers.Alt));
        Assert.Null(ActionKeys.RowNumber(F1, Modifiers.Control));
    }

    [Fact]
    public void Alt_p_alone_shows_or_hides_the_preview_as_file_explorer_s_preview_pane()
    {
        Assert.True(ActionKeys.TogglesPreview(0x50, Modifiers.Alt));
        Assert.False(ActionKeys.TogglesPreview(0x50, Modifiers.Control));
        Assert.False(ActionKeys.TogglesPreview(0x50, Modifiers.Alt | Modifiers.Shift));
        Assert.False(ActionKeys.TogglesPreview(0x50, Modifiers.None));
        Assert.False(ActionKeys.TogglesPreview(0x59, Modifiers.Control));
    }

    [Fact]
    public void Ctrl_k_alone_opens_the_list()
    {
        Assert.True(ActionKeys.OpensList(K, Modifiers.Control));
        Assert.False(ActionKeys.OpensList(K, Modifiers.Control | Modifiers.Shift));
        Assert.False(ActionKeys.OpensList(K, Modifiers.None));
    }

    [Fact]
    public void The_action_keys_are_ctrl_enter_ctrl_shift_c_and_ctrl_shift_enter()
    {
        Assert.Equal(ResultAction.RevealInExplorer, ActionKeys.ActionFor(Enter, Modifiers.Control));
        Assert.Equal(ResultAction.CopyPath, ActionKeys.ActionFor(C, Modifiers.Control | Modifiers.Shift));
        Assert.Equal(ResultAction.CloseWindow, ActionKeys.ActionFor(0x57, Modifiers.Control));
        Assert.Null(ActionKeys.ActionFor(0x57, Modifiers.Control | Modifiers.Shift));
        Assert.Equal(ResultAction.RunAsAdministrator, ActionKeys.ActionFor(Enter, Modifiers.Control | Modifiers.Shift));
        Assert.Null(ActionKeys.ActionFor(Enter, Modifiers.None));
        Assert.Null(ActionKeys.ActionFor(Enter, Modifiers.Alt));
        Assert.Null(ActionKeys.ActionFor(C, Modifiers.Control));
        Assert.Null(ActionKeys.ActionFor(Enter, Modifiers.Control | Modifiers.Alt));
        Assert.Null(ActionKeys.ActionFor(P, Modifiers.Control));
    }

    [Theory]
    [InlineData(Modifiers.Control, true)]
    [InlineData(Modifiers.None, false)]
    [InlineData(Modifiers.Control | Modifiers.Shift, false)]
    [InlineData(Modifiers.Control | Modifiers.Alt, false)]
    [InlineData(Modifiers.Control | Modifiers.Windows, false)]
    public void The_numbers_show_while_ctrl_alone_is_held(Modifiers held, bool shows)
    {
        Assert.Equal(shows, ActionKeys.ShowsRowShortcuts(held));
    }
}

/// <summary>What the asking row and the list Ctrl+K opens say, and what Narrator reads for them.</summary>
public sealed class ActionResultTextTests
{
    private static readonly Result Restart = new("Restart", "restart", Kind.Command, Tier.ExactName);

    [Fact]
    public void A_command_asking_shows_its_question_and_what_enter_and_esc_do()
    {
        Assert.Equal(new CommandConfirmation("Restart now?", "Press Enter again to restart, Esc to cancel"), ResultText.Asking(Restart, Restart));
        Assert.Null(ResultText.Asking(Restart, null));
        Assert.Null(ResultText.Asking(Restart, new Result("Shut down", "shut-down", Kind.Command, Tier.ExactName)));
        Assert.Equal("Restart now?, Press Enter again to restart, Esc to cancel", ResultText.SpokenAsking(ResultText.Asking(Restart, Restart)!));
    }

    [Fact]
    public void Each_action_is_read_with_its_keys_and_where_it_is()
    {
        var file = new Result("notes.txt", @"C:\Users\me\notes.txt", Kind.File, Tier.ExactName);
        Assert.Equal("Reveal in File Explorer, Ctrl+Enter, 2 of 5", ResultText.SpokenAction(ResultAction.RevealInExplorer, file, 1, 5));
        Assert.Equal("Copy name, 4 of 5", ResultText.SpokenAction(ResultAction.CopyName, file, 3, 5));
        Assert.Equal("Hide Preview, Alt+P, 6 of 6", ResultText.SpokenAction(ResultAction.TogglePreview, file, 5, 6, showsPreview: true));
        Assert.Equal("Notepad, default, 1 of 2", ResultText.SpokenApp(new OpenWithApp("Notepad", "n", true), 0, 2));
        Assert.Equal("WordPad, 2 of 2", ResultText.SpokenApp(new OpenWithApp("WordPad", "w", false), 1, 2));
    }
}
