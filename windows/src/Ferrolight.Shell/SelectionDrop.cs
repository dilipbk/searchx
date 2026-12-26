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
    /// <summary>How long one swing of the spring would take without damping, as on the Mac.</summary>
    public static readonly TimeSpan Period = Tokens.Motion.Drop.Response;

    /// <summary>Below 1, so the drop passes its row by a pixel or so and settles back, as on the Mac.</summary>
    public const float DampingRatio = (float)Tokens.Motion.Drop.DampingRatio;

    /// <summary>The most the drop grows in height on its way between rows, in pixels, as on the Mac.</summary>
    public const float MaxStretch = (float)Tokens.Motion.Drop.MaxStretch;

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

    /// <summary>How much taller than a row of <paramref name="rowHeight"/> the drop is at its most stretched, as a scale.</summary>
    public static float StretchAt(double rowHeight) => rowHeight > 0 ? (float)((rowHeight + MaxStretch) / rowHeight) : 1f;
}
