using Ferrolight.Boundary;
using static Ferrolight.Shell.FlickDrawing;

namespace Ferrolight.Shell;

/// <summary>Flick's pose: its face, its right arm, and the sign it holds up, if any.</summary>
public readonly record struct FlickPose(Face Face, Arm Arm, Sign? Sign);

/// <summary>How a Tip is drawn: with Flick and its glow or as text alone, and whether anything moves.</summary>
public readonly record struct TipLook(bool ShowsFlick, bool Moves);

/// <summary>
/// How the Preview draws a Tip (ADR 0013): Flick's pose for the Tip's sign,
/// where its pupils look, what a contrast theme and animations turned off leave
/// out, and what Narrator reads. The Tip itself, and its words, are the core's.
/// </summary>
public static class TipPicture
{
    /// <summary>Between Flick's eyes, in its 200 × 200 drawing: where its pupils look from.</summary>
    public static readonly (double X, double Y) EyesCentre = (
        (PupilsRest[0].X + PupilsRest[1].X) / 2, (PupilsRest[0].Y + PupilsRest[1].Y) / 2);

    /// <summary>How far the pointer is from the eyes, in Flick's drawing, when the pupils have turned the whole way.</summary>
    public const double GazeReach = 40;

    /// <summary>Flick's pose for <paramref name="sign"/>: asleep for the Commands Tip, beaming for the star, else awake; each sign held up in its raised right hand.</summary>
    public static FlickPose Pose(TipSign sign) => sign switch
    {
        TipSign.None => new(Face.Asleep, Arm.Rest, null),
        TipSign.Slash => Holding(Sign.Slash),
        TipSign.EqualsSign => Holding(Sign.Equals),
        TipSign.Percent => Holding(Sign.Percent),
        TipSign.Coin => Holding(Sign.Coin),
        TipSign.Clock => Holding(Sign.Clock),
        TipSign.Initials => Holding(Sign.Initials),
        TipSign.Menu => Holding(Sign.Menu),
        TipSign.Number => Holding(Sign.Number),
        TipSign.Clipboard => Holding(Sign.Clipboard),
        TipSign.Star => new(Face.Beaming, Arm.Raised, Sign.Star),
        TipSign.Tab => Holding(Sign.Tab),
        TipSign.Eye => Holding(Sign.Eye),
        TipSign.Keyword => Holding(Sign.Keyword),
        TipSign.Hotkey => Holding(Sign.Hotkey),
        TipSign.Snippet => Holding(Sign.Snippet),
        TipSign.Window => Holding(Sign.Window),
        _ => throw new ArgumentOutOfRangeException(nameof(sign)),
    };

    private static FlickPose Holding(Sign sign) => new(Face.Awake, Arm.Raised, sign);

    /// <summary>
    /// When a Tip changes in motion, the seconds until Flick has its old sign
    /// down and starts to raise the new one, and the new words start to show:
    /// at once from a pose with no sign (ADR 0013).
    /// </summary>
    public static double SwapTime(FlickPose old) => old.Sign is null ? 0 : Motion.SignLower;

    /// <summary>
    /// How a Tip is drawn: in a contrast theme, text alone in the theme's colours,
    /// with no Flick and no glow; with Windows' animations off, Flick still.
    /// </summary>
    public static TipLook Look(bool contrast, bool animationsOn) => new(!contrast, !contrast && animationsOn);

    /// <summary>
    /// How far Flick's pupils turn from rest towards the pointer at
    /// <paramref name="pointer"/>, in Flick's drawing: along the line to it, up to
    /// <see cref="PupilTravel"/>, less when it is close. Ahead while the pointer is
    /// not over the panel (null).
    /// </summary>
    public static (double X, double Y) Gaze((double X, double Y)? pointer)
    {
        if (pointer is not { } at)
        {
            return (0, 0);
        }
        var (dx, dy) = (at.X - EyesCentre.X, at.Y - EyesCentre.Y);
        var distance = Math.Sqrt(dx * dx + dy * dy);
        if (distance < 1e-9)
        {
            return (0, 0);
        }
        var travel = PupilTravel * Math.Min(1, distance / GazeReach);
        return (dx / distance * travel, dy / distance * travel);
    }

    /// <summary>The text of <paramref name="tip"/> as it is drawn: Windows would end a line after the "/" of "/ql", so a word joiner holds them together.</summary>
    public static string Drawn(Tip tip) => tip.Text.Replace("/", "/\u2060", StringComparison.Ordinal);

    /// <summary>What Narrator reads of the Preview while it shows <paramref name="tip"/>: one element, "Tip:", the title and the text.</summary>
    public static string Spoken(Tip tip) => $"Tip: {tip.Title}. {tip.Text}";
}
