namespace Ferrolight.Shell;

/// <summary>
/// Text as it is measured to place what is drawn after it. WinUI measures a line
/// without the spaces at its end, no-break ones included, but the field draws
/// them, and the caret after them: an answer placed by such a measure after
/// "120 + 15 " would cover the caret, and the gap before an answer would be
/// nothing. So the text is measured with a mark after it, which keeps its spaces
/// inside the line, and the mark's own width is taken off.
/// </summary>
public static class MeasuredText
{
    /// <summary>Put after the text measured, so none of its spaces end the line.</summary>
    private const string End = "|";

    /// <summary>How wide <paramref name="text"/> is drawn, its spaces at the end counted, by <paramref name="measure"/>, which may drop them.</summary>
    public static double Width(string text, Func<string, double> measure) =>
        text.Length == 0 ? 0 : measure(text + End) - measure(End);
}
