using System.Globalization;

namespace Ferrolight.Shell;

/// <summary>
/// A line too long for its room, cut in its middle with an ellipsis, as the Mac
/// cuts an answer's row: its start and its end stay in sight, so an answer keeps
/// its unit or ISO code ("1,234,5…890.12 EUR"), which WinUI's text cannot do
/// on its own. Characters are counted as a person sees them, so one drawn from
/// two code units, such as an emoji, is never split.
/// </summary>
public static class MiddleCut
{
    public const string Ellipsis = "…";

    /// <summary>
    /// <paramref name="text"/> whole when it is no wider than <paramref name="width"/>
    /// as <paramref name="measure"/> measures it; otherwise the most of its start
    /// and end that fit with <see cref="Ellipsis"/> between them, the end taking
    /// the odd character, or the ellipsis alone when nothing more fits.
    /// </summary>
    public static string Cut(string text, double width, Func<string, double> measure)
    {
        if (measure(text) <= width)
        {
            return text;
        }
        // The most characters kept that fit: wider for each one more.
        var (fits, tooWide) = (0, new StringInfo(text).LengthInTextElements);
        while (tooWide - fits > 1)
        {
            var kept = (fits + tooWide) / 2;
            if (measure(Keeping(text, kept)) <= width)
            {
                fits = kept;
            }
            else
            {
                tooWide = kept;
            }
        }
        return Keeping(text, fits);
    }

    /// <summary>
    /// <paramref name="text"/> cut to <paramref name="count"/> of its characters,
    /// half from its start and the rest from its end, with <see cref="Ellipsis"/>
    /// between them and no space beside it; whole when it has no more than that.
    /// </summary>
    public static string Keeping(string text, int count)
    {
        var info = new StringInfo(text);
        var length = info.LengthInTextElements;
        if (count >= length)
        {
            return text;
        }
        var head = count / 2;
        var tail = count - head;
        return info.SubstringByTextElements(0, head).TrimEnd()
            + Ellipsis
            + (tail > 0 ? info.SubstringByTextElements(length - tail, tail).TrimStart() : "");
    }
}
