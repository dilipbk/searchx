using Ferrolight.Boundary;
using Xunit;
using static Ferrolight.Shell.FlickDrawing;

namespace Ferrolight.Shell.Tests;

/// <summary>
/// How the Preview draws a Tip (ADR 0013): Flick's pose for its sign, where
/// Flick's pupils look, what moves, what a contrast theme leaves out, and what
/// Narrator reads. The core gives the Tip; this decides only how it looks.
/// </summary>
public sealed class TipPictureTests
{
    [Fact]
    public void Flick_holds_up_each_sign_in_its_raised_right_hand()
    {
        var pose = TipPicture.Pose(TipSign.Slash);

        Assert.Equal(new FlickPose(Face.Awake, Arm.Raised, Sign.Slash), pose);
        Assert.Equal(Sign.Equals, TipPicture.Pose(TipSign.EqualsSign).Sign);
        Assert.Equal(Sign.Clock, TipPicture.Pose(TipSign.Clock).Sign);
        Assert.Equal(Sign.Eye, TipPicture.Pose(TipSign.Eye).Sign);
        Assert.Equal(Sign.Keyword, TipPicture.Pose(TipSign.Keyword).Sign);
        Assert.Equal(Sign.Hotkey, TipPicture.Pose(TipSign.Hotkey).Sign);
        Assert.Equal(Sign.Snippet, TipPicture.Pose(TipSign.Snippet).Sign);
        Assert.Equal(Sign.Window, TipPicture.Pose(TipSign.Window).Sign);
    }

    [Fact]
    public void For_the_commands_tip_flick_sleeps_holding_nothing()
    {
        Assert.Equal(new FlickPose(Face.Asleep, Arm.Rest, null), TipPicture.Pose(TipSign.None));
    }

    [Fact]
    public void For_the_star_flick_beams()
    {
        Assert.Equal(new FlickPose(Face.Beaming, Arm.Raised, Sign.Star), TipPicture.Pose(TipSign.Star));
    }

    [Fact]
    public void A_change_of_tip_swaps_once_the_old_sign_is_down_and_at_once_from_sleep()
    {
        Assert.Equal(0.24, TipPicture.SwapTime(TipPicture.Pose(TipSign.Slash)));
        Assert.Equal(0, TipPicture.SwapTime(TipPicture.Pose(TipSign.None)));
        Assert.Equal(99, Motion.SignLowerDegrees);
        Assert.Equal(0.38, Motion.SignRaise);
        Assert.Equal(0.16, Motion.WordsFade);
    }

    [Fact]
    public void Every_sign_the_core_gives_has_a_pose()
    {
        foreach (var sign in Enum.GetValues<TipSign>())
        {
            var pose = TipPicture.Pose(sign);
            Assert.NotEmpty(FlickDrawing.Parts(pose.Face, pose.Arm, pose.Sign));
        }
    }

    [Fact]
    public void Narrator_reads_tip_then_the_title_and_the_text()
    {
        var tip = new Tip("Narrow with /", "Type / to see every Scope.", TipSign.Slash);

        Assert.Equal("Tip: Narrow with /. Type / to see every Scope.", TipPicture.Spoken(tip));
    }

    [Fact]
    public void A_line_of_the_tip_never_ends_between_the_slash_and_the_word_after_it()
    {
        var tip = new Tip("Search a site", "Type /ql for every Quicklink.", TipSign.Keyword);

        Assert.Equal("Type /\u2060ql for every Quicklink.", TipPicture.Drawn(tip));
        Assert.DoesNotContain('\u2060', TipPicture.Spoken(tip));
    }

    [Fact]
    public void In_a_contrast_theme_the_tip_is_text_alone_and_still()
    {
        var look = TipPicture.Look(contrast: true, animationsOn: true);

        Assert.False(look.ShowsFlick);
        Assert.False(look.Moves);
    }

    [Fact]
    public void With_animations_off_flick_shows_still()
    {
        var look = TipPicture.Look(contrast: false, animationsOn: false);

        Assert.True(look.ShowsFlick);
        Assert.False(look.Moves);
        Assert.Equal(new TipLook(true, true), TipPicture.Look(contrast: false, animationsOn: true));
    }

    [Fact]
    public void The_pupils_look_ahead_while_the_pointer_is_elsewhere()
    {
        Assert.Equal((0.0, 0.0), TipPicture.Gaze(null));
    }

    [Fact]
    public void The_pupils_turn_up_to_four_points_towards_the_pointer()
    {
        // Far to the right of the eyes: the whole way.
        var (x, y) = TipPicture.Gaze((900, TipPicture.EyesCentre.Y));
        Assert.Equal(PupilTravel, x, 6);
        Assert.Equal(0, y, 6);

        // Far up and to the left: along that line, never further than four.
        (x, y) = TipPicture.Gaze((TipPicture.EyesCentre.X - 300, TipPicture.EyesCentre.Y - 400));
        Assert.Equal(PupilTravel, Math.Sqrt(x * x + y * y), 6);
        Assert.True(x < 0 && y < 0);
        Assert.Equal(3.0 / 4.0, x / y, 6);
    }

    [Fact]
    public void A_pointer_close_to_the_eyes_turns_them_less()
    {
        var (x, y) = TipPicture.Gaze((TipPicture.EyesCentre.X + 10, TipPicture.EyesCentre.Y));

        Assert.InRange(x, 0.1, PupilTravel - 0.1);
        Assert.Equal(0, y, 6);
        Assert.Equal((0.0, 0.0), TipPicture.Gaze(TipPicture.EyesCentre));
    }
}
