namespace Ferrolight.Shell;

/// <summary>
/// The Completion drawn in grey right after the text in the search field, which
/// Tab types. The core decides what it is (ADR 0004); only whether it is drawn,
/// and where, is worked out here. It finishes what was typed, so it is drawn only
/// after the caret: with the caret after the last letter, nothing selected and
/// no input method composing, as CONTEXT.md describes it.
/// </summary>
public static class InlineCompletion
{
    /// <summary>
    /// Whether <paramref name="completion"/> is drawn in a field of
    /// <paramref name="textLength"/> characters whose caret is at
    /// <paramref name="caret"/> with <paramref name="selected"/> characters
    /// selected: there is one, no answer is drawn in the field, the caret ends
    /// the text with nothing selected, and no input method is composing.
    /// </summary>
    public static bool Wanted(string completion, bool answerInField, int caret, int selected, int textLength, bool composing) =>
        completion.Length > 0 && !answerInField && !composing && selected == 0 && caret == textLength;

    /// <summary>
    /// Whether a Completion <paramref name="completionWidth"/> wide, drawn right
    /// after text ending at <paramref name="textEnd"/>, fits with room to spare
    /// before <paramref name="roomEnd"/>, as an answer must.
    /// </summary>
    public static bool Fits(double textEnd, double completionWidth, double roomEnd) =>
        textEnd + completionWidth + InlineAnswer.EndPadding <= roomEnd;
}
