using Xunit;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// When the drop behind the Selected Result slides and when it jumps (ADR 0010):
/// it slides only from one row to another of the same list, with Windows'
/// animations on; Results listed anew, as while a Query is typed, never move.
/// </summary>
public class SelectionDropTests
{
    [Fact]
    public void Moving_from_one_row_to_another_slides()
    {
        Assert.Equal(DropMotion.Slide, SelectionDrop.Motion(from: 0, to: 1, sameList: true, animationsOn: true));
        Assert.Equal(DropMotion.Slide, SelectionDrop.Motion(from: 8, to: 2, sameList: true, animationsOn: true));
    }

    [Fact]
    public void With_animations_off_in_windows_it_jumps()
    {
        Assert.Equal(DropMotion.Jump, SelectionDrop.Motion(from: 0, to: 1, sameList: true, animationsOn: false));
    }

    [Fact]
    public void Results_listed_anew_while_typing_never_animate()
    {
        Assert.Equal(DropMotion.Jump, SelectionDrop.Motion(from: 0, to: 0, sameList: false, animationsOn: true));
        Assert.Equal(DropMotion.Jump, SelectionDrop.Motion(from: 2, to: 0, sameList: false, animationsOn: true));
    }

    [Fact]
    public void Coming_from_no_selection_it_appears_in_place()
    {
        // With nothing typed nothing is selected (#184): the down arrow puts the drop on the first row, without sliding from nowhere.
        Assert.Equal(DropMotion.Jump, SelectionDrop.Motion(from: null, to: 0, sameList: true, animationsOn: true));
    }

    [Fact]
    public void With_nothing_selected_there_is_no_drop()
    {
        Assert.Equal(DropMotion.Hidden, SelectionDrop.Motion(from: 1, to: null, sameList: true, animationsOn: true));
        Assert.Equal(DropMotion.Hidden, SelectionDrop.Motion(from: null, to: null, sameList: false, animationsOn: false));
    }

    [Fact]
    public void Staying_on_the_same_row_does_not_move_it()
    {
        Assert.Equal(DropMotion.Jump, SelectionDrop.Motion(from: 3, to: 3, sameList: true, animationsOn: true));
    }

    [Fact]
    public void Its_spring_is_the_macs_and_it_stretches_only_slightly()
    {
        Assert.Equal(TimeSpan.FromSeconds(0.3), SelectionDrop.Period);
        Assert.Equal(0.78f, SelectionDrop.DampingRatio);
        // A 44-pixel row grows by at most 6 pixels as the drop passes between rows.
        Assert.Equal(50f / 44f, SelectionDrop.StretchAt(rowHeight: 44), 4);
        Assert.Equal(1f, SelectionDrop.StretchAt(rowHeight: 0));
    }
}
