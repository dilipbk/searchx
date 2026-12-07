namespace Ferrolight.Shell;

/// <summary>The size an app's icon is drawn at in a row.</summary>
public static class IconSize
{
    /// <summary>The icon's size in points (DIPs), inside the row's 28-point icon box.</summary>
    public const int Points = 24;

    /// <summary>The icon's size in physical pixels at <paramref name="scale"/> (1.0 at 96 DPI), never below its size at 100%.</summary>
    public static int For(double scale) => (int)Math.Round(Points * Math.Max(scale, 1.0));
}
