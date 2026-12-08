namespace Ferrolight.Shell;

/// <summary>
/// Text as it is measured to place what is drawn after it. WinUI measures a line
/// without the spaces at its end, but the field draws them, and the caret after
/// them: an answer placed by such a measure after "120 + 15 " would cover the
/// caret. Those spaces are measured as no-break spaces, as wide but never dropped.
/// </summary>
public static class MeasuredText
{
    private const char NoBreakSpace = ' ';

    /// <summary><paramref name="text"/> with the spaces at its end made no-break spaces, so they are measured.</summary>
    public static string KeepingTrailingSpaces(string text)
    {
        var kept = text.TrimEnd(' ');
        return kept.Length == text.Length ? text : kept + new string(NoBreakSpace, text.Length - kept.Length);
    }
}
