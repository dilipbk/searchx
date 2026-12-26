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
    public void It_sets_off_still_from_the_row_it_was_on_and_rests_within_half_a_second()
    {
        var spring = new DropSpring(From: -44);
        Assert.Equal(-44, spring.OffsetAt(0), 3);
        Assert.Equal(0, spring.VelocityAt(0), 3);
        Assert.False(spring.IsSettledAt(0.05));
        Assert.True(spring.IsSettledAt(0.5));
        Assert.Equal(0, spring.Moments()[0]);
        Assert.InRange(spring.Moments()[^1], 0.2, 0.5);
    }

    [Fact]
    public void It_passes_its_row_by_a_pixel_or_so_and_stretches_only_slightly()
    {
        var spring = new DropSpring(From: -44);
        Assert.InRange(spring.Moments().Max(spring.OffsetAt), 0.1, 2);
        Assert.InRange(spring.Moments().Max(spring.StretchAt), 2, 6);
        Assert.Equal(6, new DropSpring(From: -7 * 44).Moments().Max(new DropSpring(From: -7 * 44).StretchAt));
    }

    [Fact]
    public void Sent_on_before_it_rests_it_keeps_its_place_and_its_speed()
    {
        var first = new DropSpring(From: -44);
        var second = new DropSpring(first.OffsetAt(0.033) - 44, first.VelocityAt(0.033));
        Assert.Equal(first.OffsetAt(0.033) - 44, second.OffsetAt(0), 3);
        Assert.Equal(first.VelocityAt(0.033), second.VelocityAt(0), 3);
        Assert.True(second.VelocityAt(0) > 100);
        Assert.True(second.IsSettledAt(0.6));
    }

    [Fact]
    public void One_that_never_set_off_rests() => Assert.True(default(DropSpring).IsSettledAt(0));
}
