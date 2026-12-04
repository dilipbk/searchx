namespace Ferrolight.Shell;

/// <summary>A rectangle in physical pixels, as Windows places windows.</summary>
public readonly record struct PixelRect(int X, int Y, int Width, int Height);

/// <summary>
/// The panel's size and place: the Mac's sizes, in device-independent pixels,
/// centred on the monitor the pointer is on with its top a fifth of the way down.
/// </summary>
public static class PanelLayout
{
    public const double Width = 680;
    public const double FieldHeight = 56;
    public const double RowHeight = 44;
    public const int VisibleRows = 8;
    public const double ListPadding = 6;
    public const double SeparatorHeight = 1;
    public const double CornerRadius = 14;

    /// <summary>How far down the monitor's work area the panel's top is.</summary>
    public const double TopFraction = 0.2;

    /// <summary>The panel's height for <paramref name="resultCount"/> Results: the field, and up to eight rows below it.</summary>
    public static double Height(int resultCount) =>
        resultCount > 0
            ? FieldHeight + SeparatorHeight + Math.Min(resultCount, VisibleRows) * RowHeight + 2 * ListPadding
            : FieldHeight;

    /// <summary>
    /// Where the panel goes on a monitor whose work area (the screen less the
    /// taskbar) is <paramref name="workArea"/> and whose scale is <paramref name="scale"/>
    /// (1.0 at 96 DPI), when it lists <paramref name="resultCount"/> Results.
    /// </summary>
    public static PixelRect Place(PixelRect workArea, double scale, int resultCount)
    {
        var width = Math.Min((int)Math.Round(Width * scale), workArea.Width);
        var height = (int)Math.Round(Height(resultCount) * scale);
        var x = workArea.X + (workArea.Width - width) / 2;
        var y = workArea.Y + (int)Math.Round(workArea.Height * TopFraction);
        return new PixelRect(x, y, width, height);
    }
}
