namespace Ferrolight.Shell;

/// <summary>What the drop behind the Selected Result does when the selection changes.</summary>
public enum DropMotion
{
    /// <summary>Nothing is selected: there is no drop.</summary>
    Hidden,

    /// <summary>It is put behind the Selected Result at once.</summary>
    Jump,

    /// <summary>It slides there with a spring, stretching slightly on the way.</summary>
    Slide,
}

/// <summary>
/// The liquid-metal drop behind the Selected Result (ADR 0010): when it slides
/// and when it jumps, and the numbers of its spring, which are the Mac's. The
/// drop is the only thing in the Panel that moves; Result rows never animate.
/// </summary>
public static class SelectionDrop
{
    /// <summary>
    /// What the drop does as the selection goes from row <paramref name="from"/>
    /// to row <paramref name="to"/> (null for none). It slides only from one row
    /// to another of the same list (<paramref name="sameList"/>), with Windows'
    /// animations on (<paramref name="animationsOn"/>); Results listed anew, as
    /// while a Query is typed, put it in place at once, and so does a selection
    /// coming from none, as the down arrow makes in a Panel opened only to look.
    /// </summary>
    public static DropMotion Motion(int? from, int? to, bool sameList, bool animationsOn) => to switch
    {
        null => DropMotion.Hidden,
        _ when sameList && animationsOn && from is int previous && previous != to => DropMotion.Slide,
        _ => DropMotion.Jump,
    };
}

/// <summary>
/// How the drop moves to the next Selected Result, as the Mac's DropSpring: a
/// damped spring worked out in closed form, so where the drop is, and how fast it
/// moves, is known when a key sends it on to another row before it rests. Windows'
/// own spring animation says neither.
/// </summary>
/// <param name="From">How far from its row the drop sets off, in pixels, downwards positive.</param>
/// <param name="Velocity">Its speed as it sets off, in pixels a second: none, or what it had on the way to another row.</param>
public readonly record struct DropSpring(double From, double Velocity = 0)
{
    // How long one swing would take without damping; and a damping ratio below 1, so the drop passes its row by a pixel or so and settles back.
    private static readonly double Stiffness = 2 * Math.PI / Tokens.Motion.Drop.Response.TotalSeconds;
    private static readonly double Decay = Tokens.Motion.Drop.DampingRatio * Stiffness;
    private static readonly double Swing = Stiffness * Math.Sqrt(1 - Tokens.Motion.Drop.DampingRatio * Tokens.Motion.Drop.DampingRatio);

    /// <summary>The time between the points the drop is drawn through: a frame of a 60 Hz screen.</summary>
    private const double Step = 1.0 / 60;

    /// <summary>How far the drop is from its row <paramref name="t"/> seconds after it set off.</summary>
    public double OffsetAt(double t) =>
        Math.Exp(-Decay * t) * (From * Math.Cos(Swing * t) + (Velocity + Decay * From) / Swing * Math.Sin(Swing * t));

    /// <summary>How fast it moves then, in pixels a second.</summary>
    public double VelocityAt(double t) =>
        Math.Exp(-Decay * t) * (Velocity * Math.Cos(Swing * t) - (Decay * Velocity + Stiffness * Stiffness * From) / Swing * Math.Sin(Swing * t));

    /// <summary>How much taller than at rest it is then, in pixels.</summary>
    public double StretchAt(double t) => Math.Min(Tokens.Motion.Drop.MaxStretch, Math.Abs(VelocityAt(t)) * Tokens.Motion.Drop.StretchPerSpeed);

    /// <summary>Whether it rests by then: within a quarter of a pixel of its row and nearly still, or after a second anyway.</summary>
    public bool IsSettledAt(double t) => t >= 1 || (Math.Abs(OffsetAt(t)) < 0.25 && Math.Abs(VelocityAt(t)) < 10);

    /// <summary>The moments, in seconds, to draw it through, from when it sets off until it rests.</summary>
    public IReadOnlyList<double> Moments()
    {
        var moments = new List<double> { 0 };
        while (!IsSettledAt(moments[^1]))
        {
            moments.Add(moments.Count * Step);
        }
        return moments;
    }
}
