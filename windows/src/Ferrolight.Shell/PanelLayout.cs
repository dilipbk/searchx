namespace Ferrolight.Shell;

/// <summary>A rectangle in physical pixels, as Windows places windows.</summary>
public readonly record struct PixelRect(int X, int Y, int Width, int Height)
{
    /// <summary>The first row of pixels below the rectangle.</summary>
    public int Bottom => Y + Height;
}

/// <summary>
/// The panel's size and place: the Mac's sizes, in device-independent pixels,
/// centred on the monitor the pointer is on with its top a fifth of the way down.
/// The field and the rows grow with Windows' Text size setting, and on a monitor
/// too short for every row the panel lists fewer, so it ends inside the monitor.
/// </summary>
public static class PanelLayout
{
    public const double Width = 680;
    public const double FieldHeight = 56;
    public const double RowHeight = 44;
    public const int VisibleRows = 8;
    public const double ListPadding = 6;
    public const double SeparatorHeight = 1;

    /// <summary>The height of the line naming a Correction above the rows, as on the Mac.</summary>
    public const double CorrectionHeight = 30;

    /// <summary>The Correction line's height when text is <paramref name="textScale"/> times its usual size.</summary>
    public static double CorrectionHeightAt(double textScale) => CorrectionHeight * Math.Max(textScale, 1);

    /// <summary>How far down the monitor's work area the panel's top is.</summary>
    public const double TopFraction = 0.2;

    /// <summary>The field's height when text is <paramref name="textScale"/> times its usual size (Settings, Accessibility, Text size).</summary>
    public static double FieldHeightAt(double textScale) => FieldHeight * Math.Max(textScale, 1);

    /// <summary>A row's height when text is <paramref name="textScale"/> times its usual size.</summary>
    public static double RowHeightAt(double textScale) => RowHeight * Math.Max(textScale, 1);

    /// <summary>The panel's height for <paramref name="resultCount"/> Results: the field, and up to eight rows below it.</summary>
    public static double Height(int resultCount, double textScale = 1.0) =>
        HeightWithRows(Math.Min(resultCount, VisibleRows), textScale);

    /// <summary>
    /// Where the panel goes on a monitor whose work area (the screen less the
    /// taskbar) is <paramref name="workArea"/> and whose scale is <paramref name="scale"/>
    /// (1.0 at 96 DPI), when it lists <paramref name="resultCount"/> Results with
    /// text at <paramref name="textScale"/> times its usual size, under the line
    /// naming a Correction when <paramref name="correcting"/>. Rows that would
    /// run past the work area's bottom are left to scroll, keeping at least one.
    /// </summary>
    public static PixelRect Place(PixelRect workArea, double scale, int resultCount, double textScale = 1.0, bool correcting = false)
    {
        var line = correcting && resultCount > 0 ? CorrectionHeightAt(textScale) : 0;
        var width = Math.Min((int)Math.Round(Width * scale), workArea.Width);
        var x = workArea.X + (workArea.Width - width) / 2;
        var y = workArea.Y + (int)Math.Round(workArea.Height * TopFraction);
        var rows = Math.Min(resultCount, VisibleRows);
        while (rows > 1 && y + Pixels(HeightWithRows(rows, textScale) + line, scale) > workArea.Bottom)
        {
            rows--;
        }
        return new PixelRect(x, y, width, Pixels(HeightWithRows(rows, textScale) + line, scale));
    }

    /// <summary>
    /// Where the room for an answer drawn after the Query ends, from the field's
    /// left: before the button that empties the field, <paramref name="clearButtonWidth"/>
    /// wide at the right of a field whose text area ends at <paramref name="fieldRight"/>,
    /// or before where that button is drawn (<paramref name="clearButtonLeft"/>) if
    /// further left. The field shows the button only while it has the keyboard, so
    /// its room is kept whether or not it shows: the answer is placed the same
    /// before and after the field takes the keyboard, and never under the button.
    /// </summary>
    public static double AnswerRoomEnd(double fieldRight, double clearButtonWidth, double? clearButtonLeft)
    {
        var reserved = double.IsFinite(clearButtonWidth) && clearButtonWidth > 0 ? fieldRight - clearButtonWidth : fieldRight;
        return clearButtonLeft is double left ? Math.Min(left, reserved) : reserved;
    }

    private static double HeightWithRows(int rows, double textScale) =>
        rows > 0
            ? FieldHeightAt(textScale) + SeparatorHeight + rows * RowHeightAt(textScale) + 2 * ListPadding
            : FieldHeightAt(textScale);

    private static int Pixels(double height, double scale) => (int)Math.Round(height * scale);
}
