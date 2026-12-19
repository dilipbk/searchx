using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>
/// An Instant Answer drawn in the search field after the Query instead of as a
/// row, in grey, as on the Mac: "120 + 15%  = 138", with its note small at the
/// field's right when there is room. The core marks which answer may be drawn
/// there (ADR 0004); only whether it fits, and where, is worked out here. It is
/// still the first Result, selected first, and Down moves from it into the rows.
/// </summary>
public static class InlineAnswer
{
    /// <summary>
    /// The space between the Query and the answer: as wide as this text in the
    /// field's font. Laid out as a margin before the answer, so it is not part of
    /// the text that can be clicked.
    /// </summary>
    public const string QueryGap = "  ";

    /// <summary>Kept clear after the answer, before the field's right edge, in pixels as the panel lays out.</summary>
    public const double EndPadding = Tokens.Panel.AnswerEnd;

    /// <summary>Kept clear between the answer and its note.</summary>
    public const double NoteGap = Tokens.Panel.NoteGap;

    /// <summary>
    /// The first of <paramref name="results"/> when it may be drawn in the field
    /// after <paramref name="query"/>, once it is measured to fit: one the core
    /// marks <see cref="Result.MayShowInField"/>. Null when the core keeps the
    /// first Result as a row, or when nothing is typed.
    /// </summary>
    public static Result? Candidate(IReadOnlyList<Result> results, string query) =>
        query.Length > 0 && results.Count > 0 && results[0].MayShowInField ? results[0] : null;

    /// <summary>What is drawn for <paramref name="answer"/>, <see cref="QueryGap"/> after the Query: "= 138".</summary>
    public static string Shown(Result answer) => "= " + answer.Name;

    /// <summary>
    /// Whether an answer taking <paramref name="answerWidth"/> after the Query,
    /// which ends at <paramref name="queryEnd"/>, fits with room to spare before
    /// the right edge of a field <paramref name="fieldWidth"/> wide.
    /// </summary>
    public static bool Fits(double queryEnd, double answerWidth, double fieldWidth) =>
        queryEnd + answerWidth + EndPadding <= fieldWidth;

    /// <summary>Whether a note <paramref name="noteWidth"/> wide fits at the field's right, clear of an answer ending at <paramref name="answerEnd"/>.</summary>
    public static bool NoteFits(double answerEnd, double noteWidth, double fieldWidth) =>
        answerEnd + NoteGap + noteWidth <= fieldWidth;

    /// <summary>How many of <paramref name="results"/> Results are rows: all but the first when it is drawn in the field.</summary>
    public static int Rows(int results, bool inField) => inField ? Math.Max(results - 1, 0) : results;
}
