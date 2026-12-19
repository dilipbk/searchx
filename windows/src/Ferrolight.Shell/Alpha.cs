namespace Ferrolight.Shell;

/// <summary>A design token's opacity as a colour's alpha byte, for the brushes made from Heat.</summary>
public static class Alpha
{
    /// <summary><paramref name="opacity"/>, 0 to 1, as 0 to 255, halves rounded up.</summary>
    public static byte Of(double opacity) =>
        (byte)Math.Round(Math.Clamp(opacity, 0, 1) * 255, MidpointRounding.AwayFromZero);
}
