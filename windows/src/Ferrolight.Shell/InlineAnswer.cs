using Ferrolight.Boundary;

namespace Ferrolight.Shell;

/// <summary>
/// An Instant Answer drawn in the search field after the Query instead of as a
/// row, in grey, as on the Mac: "120 + 15%  = 138", with its note small at the
/// field's right when there is room. Only how the core's first Result is drawn
/// is decided here (ADR 0004): it is still the first Result, selected first,
/// and Down moves from it into the rows.
/// </summary>
public static class InlineAnswer
{
    /// <summary>Written between the Query and the answer: a gap, then the equals sign.</summary>
    public const string Gap = "  ";
    public const string Separator = Gap + "= ";

    /// <summary>The words a note uses to warn that an exchange rate is old. Such an answer stays a row, where its note is read in full.</summary>
    public const string OldRateWarning = "older than the others";

    /// <summary>Kept clear after the answer, before the field's right edge, in pixels as the panel lays out.</summary>
    public const double EndPadding = 12;

    /// <summary>Kept clear between the answer and its note.</summary>
    public const double NoteGap = 20;

    /// <summary>
    /// The first of <paramref name="results"/> when it may be drawn in the field
    /// after <paramref name="query"/>, once it is measured to fit: an Instant
    /// Answer. Null when the first Result is anything else, a recalled
    /// calculation (with its Query before it, one of the list <c>=</c> shows), a
    /// notice that cannot be chosen, an answer whose note warns that an
    /// exchange rate is old, or when nothing is typed.
    /// </summary>
    public static Result? Candidate(IReadOnlyList<Result> results, string query) =>
        query.Length > 0
        && results.Count > 0
        && results[0] is { Kind: Kind.Answer, Lead.Length: 0, IsChoosable: true } first
        && !first.Note.Contains(OldRateWarning, StringComparison.Ordinal)
            ? first
            : null;

    /// <summary>What is drawn after the Query for <paramref name="answer"/>: "  = 138".</summary>
    public static string Shown(Result answer) => Separator + answer.Name;

    /// <summary>
    /// Whether the answer, <paramref name="answerWidth"/> wide as <see cref="Shown"/>
    /// draws it, fits after the Query, which ends at <paramref name="queryEnd"/>,
    /// with room to spare before the right edge of a field <paramref name="fieldWidth"/> wide.
    /// </summary>
    public static bool Fits(double queryEnd, double answerWidth, double fieldWidth) =>
        queryEnd + answerWidth + EndPadding <= fieldWidth;

    /// <summary>Whether a note <paramref name="noteWidth"/> wide fits at the field's right, clear of an answer ending at <paramref name="answerEnd"/>.</summary>
    public static bool NoteFits(double answerEnd, double noteWidth, double fieldWidth) =>
        answerEnd + NoteGap + noteWidth <= fieldWidth;

    /// <summary>How many of <paramref name="results"/> Results are rows: all but the first when it is drawn in the field.</summary>
    public static int Rows(int results, bool inField) => inField ? Math.Max(results - 1, 0) : results;
}
